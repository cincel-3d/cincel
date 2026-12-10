//! Splits a part into collision shapes along its own modeling graph: a fuse is the sum of its
//! inputs, moves and turns carry each primitive's frame, boxes, spheres and cylinders stay exact,
//! and only nodes that are not unions (cuts, intersections, extrusions, revolutions) are hulled or,
//! when concave, decomposed.

use crate::convex::convex_pieces;
use crate::exact::exact_shape;
use cincel_graph::Affine;
use cincel_graph::{EvaluationError, Evaluator, Graph, Node, NodeId, values};
use cincel_scene::CollisionShape;

pub(crate) struct Walk<'a> {
    pub graph: &'a Graph,
    pub evaluator: &'a mut Evaluator,
    pub shapes: Vec<CollisionShape>,
}

impl Walk<'_> {
    /// Adds the shapes of `node`, whose output `placement` carries into the part's space.
    pub fn add(&mut self, node: NodeId, placement: &Affine) -> Result<(), EvaluationError> {
        match self.graph.node(node) {
            Node::Primitive { shape, .. } => match exact_shape(shape, placement) {
                Some(exact) => self.shapes.push(exact),
                None => self.add_convex(node, placement)?,
            },
            Node::Translate { input, offset } => {
                self.add(*input, &placement.after(&Affine::translation(values(*offset))))?
            }
            Node::Rotate { input, degrees, pivot } => {
                self.add(*input, &placement.after(&Affine::rotation(values(*degrees), values(*pivot))))?
            }
            Node::Scale { input, factors } => self.add(*input, &placement.after(&Affine::scaling(values(*factors))))?,
            Node::Mirror { input, normal } => {
                self.add(*input, &placement.after(&Affine::mirroring(values(*normal))))?
            }
            Node::Fuse { inputs } | Node::Group { inputs } => {
                for input in inputs {
                    self.add(*input, placement)?;
                }
            }
            Node::Cut { .. }
            | Node::Intersect { .. }
            | Node::Fillet { .. }
            | Node::Chamfer { .. }
            | Node::Shell { .. }
            | Node::Field { .. }
            | Node::Smooth { .. } => self.add_convex(node, placement)?,
        }
        Ok(())
    }

    /// Descends through transforms only; the exact shape of a lone placed primitive, if it is one.
    pub fn lone_exact(&self, node: NodeId, placement: &Affine) -> Option<CollisionShape> {
        match self.graph.node(node) {
            Node::Primitive { shape, .. } => exact_shape(shape, placement),
            Node::Translate { input, offset } => {
                self.lone_exact(*input, &placement.after(&Affine::translation(values(*offset))))
            }
            Node::Rotate { input, degrees, pivot } => {
                self.lone_exact(*input, &placement.after(&Affine::rotation(values(*degrees), values(*pivot))))
            }
            Node::Scale { input, factors } => {
                self.lone_exact(*input, &placement.after(&Affine::scaling(values(*factors))))
            }
            Node::Mirror { input, normal } => {
                self.lone_exact(*input, &placement.after(&Affine::mirroring(values(*normal))))
            }
            Node::Fuse { .. }
            | Node::Group { .. }
            | Node::Cut { .. }
            | Node::Intersect { .. }
            | Node::Fillet { .. }
            | Node::Chamfer { .. }
            | Node::Shell { .. }
            | Node::Field { .. }
            | Node::Smooth { .. } => None,
        }
    }

    fn add_convex(&mut self, node: NodeId, placement: &Affine) -> Result<(), EvaluationError> {
        let solid = self.evaluator.evaluate(self.graph, node)?;
        self.shapes.extend(convex_pieces(&solid, placement));
        Ok(())
    }
}
