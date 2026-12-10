//! Exact (B-rep) evaluation of the nodes that need it — fillets, chamfers, shells, sweeps, lofts —
//! and of their inputs, with its own cache. The mesh evaluator calls in here for those nodes and
//! tessellates the result, so everything else stays on the faster mesh kernel.

use crate::evaluate::{EvaluationError, Evaluator};
use crate::graph::{Graph, NodeId};
use crate::node::{AxisKey, Node, Primitive};
use crate::number::values;
use cincel_brep::{BrepError, BrepShape, CylinderAxis, LabeledMesh, Workshop};
use cincel_kernel::{FaceRole, ImportedFace, KernelError, Solid};

impl Evaluator {
    pub fn workshop(&self) -> &Workshop {
        &self.workshop
    }

    /// The node's exact shape; fails at the first node of its inputs that has no exact form.
    pub fn exact(&mut self, graph: &Graph, id: NodeId) -> Result<BrepShape, EvaluationError> {
        if let Some(shape) = self.exact_shapes.get(&id) {
            return Ok(shape.clone());
        }
        let shape = self.build_exact(graph, id)?;
        self.exact_shapes.insert(id, shape.clone());
        Ok(shape)
    }

    /// The exact shape as a labeled mesh solid, within the resolution's chord error.
    pub(crate) fn tessellated(&mut self, graph: &Graph, id: NodeId) -> Result<Solid, EvaluationError> {
        let shape = self.exact(graph, id)?;
        let chord = self.resolution.max_chord_error;
        let mesh = self.workshop.tessellate(&shape, chord).map_err(|error| refused(id, error))?;
        to_solid(&mesh).map_err(|error| EvaluationError { node: id, error })
    }

    fn build_exact(&mut self, graph: &Graph, id: NodeId) -> Result<BrepShape, EvaluationError> {
        let node = graph.node(id).clone();
        let result = match node {
            Node::Primitive { shape, name } => self.exact_primitive(&shape, &name),
            Node::Translate { input, offset } => {
                let shape = self.exact(graph, input)?;
                self.workshop.translated(&shape, values(offset))
            }
            Node::Rotate { input, degrees, pivot } => {
                let shape = self.exact(graph, input)?;
                self.workshop.rotated(&shape, values(degrees), values(pivot))
            }
            Node::Scale { input, factors } => {
                let shape = self.exact(graph, input)?;
                self.workshop.scaled(&shape, values(factors))
            }
            Node::Mirror { input, normal } => {
                let shape = self.exact(graph, input)?;
                self.workshop.mirrored(&shape, values(normal))
            }
            Node::Cut { target, tools } => {
                let target = self.exact(graph, target)?;
                let tools = self.exact_all(graph, &tools)?;
                self.workshop.cut(&target, &tools)
            }
            Node::Fuse { inputs } | Node::Group { inputs } => {
                let shapes = self.exact_all(graph, &inputs)?;
                self.workshop.fuse(&shapes)
            }
            Node::Intersect { first, second } => {
                let first = self.exact(graph, first)?;
                let second = self.exact(graph, second)?;
                self.workshop.intersect(&first, &second)
            }
            Node::Field { name, .. } => Err(BrepError::Unsupported {
                operation: "exact shape",
                reason: format!(
                    "field `{name}` is an implicit surface with no exact (B-rep) form; build it from shapes, or export a mesh"
                ),
            }),
            Node::Smooth { .. } => Err(BrepError::Unsupported {
                operation: "exact shape",
                reason:
                    "smooth (subdivision) makes a mesh surface with no exact (B-rep) form; use fillet for exact rounds"
                        .into(),
            }),
            Node::Fillet { input, edges, radius } => {
                let shape = self.exact(graph, input)?;
                self.workshop.filleted(&shape, &edges, radius.0)
            }
            Node::Chamfer { input, edges, distance } => {
                let shape = self.exact(graph, input)?;
                self.workshop.chamfered(&shape, &edges, distance.0)
            }
            Node::Shell { input, openings, thickness, outward } => {
                let shape = self.exact(graph, input)?;
                self.workshop.shelled(&shape, openings.as_deref(), thickness.0, outward)
            }
        };
        result.map_err(|error| refused(id, error))
    }

    fn exact_all(&mut self, graph: &Graph, ids: &[NodeId]) -> Result<Vec<BrepShape>, EvaluationError> {
        ids.iter().map(|id| self.exact(graph, *id)).collect()
    }

    fn exact_primitive(&mut self, shape: &Primitive, name: &str) -> Result<BrepShape, BrepError> {
        let points = |list: &[[crate::Number; 2]]| list.iter().map(|point| values(*point)).collect::<Vec<_>>();
        match shape {
            Primitive::Box { size } => self.workshop.cuboid(name, values(*size)),
            Primitive::Cylinder { radius_bottom, radius_top, height, axis } => {
                let axis = match axis {
                    AxisKey::X => CylinderAxis::X,
                    AxisKey::Y => CylinderAxis::Y,
                    AxisKey::Z => CylinderAxis::Z,
                };
                self.workshop.cylinder(name, radius_bottom.0, radius_top.0, height.0, axis)
            }
            Primitive::Sphere { radius } => self.workshop.sphere(name, radius.0),
            Primitive::Extrude { outline, holes, height } => {
                let holes: Vec<Vec<[f64; 2]>> = holes.iter().map(|hole| points(hole)).collect();
                self.workshop.extrusion(name, &points(outline), &holes, height.0)
            }
            Primitive::Revolve { profile, degrees } => self.workshop.revolution(name, &points(profile), degrees.0),
            Primitive::Sweep { outline, path } => self.workshop.swept(name, &outline.outline(), &path.path()),
            Primitive::Loft { sections, smooth } => {
                let sections: Vec<_> = sections.iter().map(|section| section.section()).collect();
                self.workshop.lofted(name, &sections, *smooth)
            }
        }
    }
}

fn refused(node: NodeId, error: BrepError) -> EvaluationError {
    let operation = match &error {
        BrepError::Kernel { operation, .. }
        | BrepError::Selection { operation, .. }
        | BrepError::Unsupported { operation, .. }
        | BrepError::InvalidParameter { operation, .. } => *operation,
    };
    EvaluationError { node, error: KernelError::Refused { operation, message: error.to_string() } }
}

fn to_solid(mesh: &LabeledMesh) -> Result<Solid, KernelError> {
    let faces: Vec<ImportedFace> = mesh
        .groups
        .iter()
        .map(|group| ImportedFace {
            source: group.source.clone(),
            role: FaceRole { role: group.role.clone(), smooth: group.smooth },
        })
        .collect();
    Solid::from_labeled_mesh("exact shape", &mesh.positions, &mesh.triangles, &mesh.triangle_groups, &faces)
}
