//! Evaluates nodes into solids with a cache that outlives a single run: because the graph is
//! hash-consed, an unchanged sub-expression keeps its id and is never rebuilt.

use crate::graph::{Graph, NodeId};
use crate::node::{Node, Primitive};
use crate::number::values;
use cincel_brep::{BrepShape, Workshop};
use cincel_kernel::{
    BoxSpec, Creases, CylinderSpec, ExtrudeSpec, KernelError, Resolution, RevolveSpec, Solid, SphereSpec, cut_many,
    fuse_many, intersect, mirror, rotate_about, scale, translate,
};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationError {
    /// The node whose kernel call failed, so the caller can point at the script line that made it.
    pub node: NodeId,
    pub error: KernelError,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub builds: u64,
}

#[derive(Default)]
pub struct Evaluator {
    pub(crate) resolution: Resolution,
    solids: HashMap<NodeId, Arc<Solid>>,
    stats: CacheStats,
    pub(crate) workshop: Workshop,
    pub(crate) exact_shapes: HashMap<NodeId, BrepShape>,
}

impl Evaluator {
    pub fn new(resolution: Resolution) -> Self {
        Self { resolution, ..Default::default() }
    }

    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    pub fn evaluate(&mut self, graph: &Graph, id: NodeId) -> Result<Arc<Solid>, EvaluationError> {
        if let Some(solid) = self.solids.get(&id) {
            self.stats.hits += 1;
            return Ok(solid.clone());
        }
        let solid = Arc::new(self.build(graph, id)?);
        self.stats.builds += 1;
        self.solids.insert(id, solid.clone());
        Ok(solid)
    }

    fn build(&mut self, graph: &Graph, id: NodeId) -> Result<Solid, EvaluationError> {
        let failed = |error| EvaluationError { node: id, error };
        if graph.node(id).is_exact_only() {
            return self.tessellated(graph, id);
        }
        match graph.node(id) {
            Node::Primitive { shape, name } => self.primitive(shape, name).map_err(failed),
            Node::Translate { input, offset } => {
                translate(&*self.evaluate(graph, *input)?, values(*offset)).map_err(failed)
            }
            Node::Rotate { input, degrees, pivot } => {
                rotate_about(&*self.evaluate(graph, *input)?, values(*degrees), values(*pivot)).map_err(failed)
            }
            Node::Scale { input, factors } => scale(&*self.evaluate(graph, *input)?, values(*factors)).map_err(failed),
            Node::Mirror { input, normal } => mirror(&*self.evaluate(graph, *input)?, values(*normal)).map_err(failed),
            Node::Cut { target, tools } => {
                let target = self.evaluate(graph, *target)?;
                let tools = self.evaluate_all(graph, tools)?;
                cut_many(&target, &tools).map_err(failed)
            }
            Node::Fuse { inputs } | Node::Group { inputs } => {
                fuse_many(&self.evaluate_all(graph, inputs)?).map_err(failed)
            }
            Node::Intersect { first, second } => {
                let first = self.evaluate(graph, *first)?;
                intersect(&first, &*self.evaluate(graph, *second)?).map_err(failed)
            }
            Node::Field { field, name, cell } => self.implicit(field, name, *cell).map_err(failed),
            Node::Smooth { input, sharp, angle } => {
                let creases = Creases { selector: sharp.as_deref(), angle_degrees: angle.map(|angle| angle.0) };
                let deviation = self.resolution.max_chord_error;
                self.evaluate(graph, *input)?.smoothed(creases, deviation).map_err(failed)
            }
            Node::Fillet { .. } | Node::Chamfer { .. } | Node::Shell { .. } => {
                unreachable!("exact-only nodes are tessellated above")
            }
        }
    }

    fn evaluate_all(&mut self, graph: &Graph, ids: &[NodeId]) -> Result<Vec<Solid>, EvaluationError> {
        ids.iter().map(|id| self.evaluate(graph, *id).map(|solid| (*solid).clone())).collect()
    }

    fn primitive(&self, shape: &Primitive, name: &str) -> Result<Solid, KernelError> {
        let points = |list: &[[crate::Number; 2]]| list.iter().map(|point| values(*point)).collect::<Vec<_>>();
        match shape {
            Primitive::Box { size } => BoxSpec { size: values(*size) }.build(name),
            Primitive::Cylinder { radius_bottom, radius_top, height, axis } => CylinderSpec {
                radius_bottom: radius_bottom.0,
                radius_top: radius_top.0,
                height: height.0,
                axis: (*axis).into(),
            }
            .build(name, &self.resolution),
            Primitive::Sphere { radius } => SphereSpec { radius: radius.0 }.build(name, &self.resolution),
            Primitive::Extrude { outline, holes, height } => ExtrudeSpec {
                outline: points(outline),
                holes: holes.iter().map(|hole| points(hole)).collect(),
                height: height.0,
            }
            .build(name),
            Primitive::Revolve { profile, degrees } => {
                RevolveSpec { profile: points(profile), degrees: degrees.0 }.build(name, &self.resolution)
            }
            Primitive::Sweep { .. } | Primitive::Loft { .. } => unreachable!("exact-only primitives are tessellated"),
        }
    }
}
