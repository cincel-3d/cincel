//! Collision shapes for game engines, derived from a part's modeling graph rather than guessed from
//! its triangles: exact boxes, spheres and cylinders where the model has them, convex hulls for
//! convex leftovers, and V-HACD only for what is truly concave.

mod convex;
mod exact;
mod walk;

use cincel_graph::Affine;
use cincel_graph::{EvaluationError, Evaluator, Graph, NodeId};
use cincel_scene::{CollisionShape, PartCollider};
use convex::{MAX_HULLS, decomposed, hull_of};
use walk::Walk;

/// Past this many pieces a part is decomposed as a whole instead: engines slow down with huge
/// compound bodies, and a part made of many small fused bits rarely needs each one.
const MAX_SHAPES: usize = 32;

/// How closely a part's collider follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColliderKind {
    /// Exact primitives and convex pieces: follows the shape, works for moving bodies.
    Pieces,
    /// One convex hull (or the exact primitive when the part is one): cheapest.
    Hull,
    /// The part's own triangles: exact, static bodies only.
    Mesh,
}

/// The collider of the part built by `node`.
pub fn part_collider(
    graph: &Graph,
    evaluator: &mut Evaluator,
    node: NodeId,
    kind: ColliderKind,
) -> Result<PartCollider, EvaluationError> {
    let identity = Affine::identity();
    let mut walk = Walk { graph, evaluator, shapes: Vec::new() };
    let shapes = match kind {
        ColliderKind::Mesh => vec![CollisionShape::PartMesh],
        ColliderKind::Hull => match walk.lone_exact(node, &identity) {
            Some(exact) => vec![exact],
            None => vec![hull_of(&*walk.evaluator.evaluate(graph, node)?, &identity)],
        },
        ColliderKind::Pieces => {
            walk.add(node, &identity)?;
            if walk.shapes.len() <= MAX_SHAPES {
                walk.shapes
            } else {
                decomposed(&*walk.evaluator.evaluate(graph, node)?, &identity, MAX_HULLS)
            }
        }
    };
    Ok(PartCollider { shapes })
}
