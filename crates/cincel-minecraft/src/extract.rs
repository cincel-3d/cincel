//! Reads a part's modeling graph as boxes, the only solid a Minecraft model holds. Moves, turns,
//! scales and mirrors are carried to each box; fuses add, and cuts or intersections of boxes that
//! stay square to each other become boxes again. Anything else is named with the node that made it,
//! so the agent sees the script line to change.

use crate::cuboid::{Cuboid, intersect, subtract};
use cincel_graph::{Affine, Graph, Node, NodeId, Primitive, values};

/// A box in its own frame and the map that places it in the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedBox {
    pub cuboid: Cuboid,
    pub placement: Affine,
    /// The box primitive, or the cut or intersection that made it.
    pub node: NodeId,
}

/// Why a node cannot become boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Misfit {
    Cylinder,
    Sphere,
    Extrusion,
    Revolution,
    Sweep,
    Loft,
    /// An implicit (field) solid.
    Field,
    Smooth,
    /// A fillet or chamfer: rounded or bevelled edges.
    Blend,
    Shell,
    /// A cut or intersection whose boxes are turned against each other.
    TurnedBoolean,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Extraction {
    pub boxes: Vec<PlacedBox>,
    pub misfits: Vec<(NodeId, Misfit)>,
}

/// The boxes of the part rooted at `node`, in the part's frame.
pub fn extract(graph: &Graph, node: NodeId) -> Extraction {
    let mut extraction = Extraction::default();
    walk(graph, node, &Affine::identity(), &mut extraction);
    extraction
}

fn walk(graph: &Graph, node: NodeId, placement: &Affine, found: &mut Extraction) {
    match graph.node(node) {
        Node::Primitive { shape, .. } => match shape {
            Primitive::Box { size } => {
                let half = values(*size).map(|length| length / 2.0);
                if let Some(cuboid) = Cuboid::new(half.map(|value| -value), half) {
                    found.boxes.push(PlacedBox { cuboid, placement: *placement, node });
                }
            }
            Primitive::Cylinder { .. } => found.misfits.push((node, Misfit::Cylinder)),
            Primitive::Sphere { .. } => found.misfits.push((node, Misfit::Sphere)),
            Primitive::Extrude { .. } => found.misfits.push((node, Misfit::Extrusion)),
            Primitive::Revolve { .. } => found.misfits.push((node, Misfit::Revolution)),
            Primitive::Sweep { .. } => found.misfits.push((node, Misfit::Sweep)),
            Primitive::Loft { .. } => found.misfits.push((node, Misfit::Loft)),
        },
        Node::Fillet { .. } | Node::Chamfer { .. } => found.misfits.push((node, Misfit::Blend)),
        Node::Shell { .. } => found.misfits.push((node, Misfit::Shell)),
        Node::Field { .. } => found.misfits.push((node, Misfit::Field)),
        Node::Smooth { .. } => found.misfits.push((node, Misfit::Smooth)),
        Node::Translate { input, offset } => {
            walk(graph, *input, &placement.after(&Affine::translation(values(*offset))), found)
        }
        Node::Rotate { input, degrees, pivot } => {
            walk(graph, *input, &placement.after(&Affine::rotation(values(*degrees), values(*pivot))), found)
        }
        Node::Scale { input, factors } => {
            walk(graph, *input, &placement.after(&Affine::scaling(values(*factors))), found)
        }
        Node::Mirror { input, normal } => {
            walk(graph, *input, &placement.after(&Affine::mirroring(values(*normal))), found)
        }
        Node::Fuse { inputs } | Node::Group { inputs } => {
            inputs.iter().for_each(|input| walk(graph, *input, placement, found))
        }
        Node::Cut { target, tools } => {
            let inputs: Vec<NodeId> = std::iter::once(*target).chain(tools.iter().copied()).collect();
            boolean(graph, node, &inputs, placement, found, |sets| subtract(sets[0].clone(), &sets[1..].concat()))
        }
        Node::Intersect { first, second } => {
            boolean(graph, node, &[*first, *second], placement, found, |sets| intersect(&sets[0], &sets[1]))
        }
    }
}

/// Runs a boolean in the node's own frame, where every input must be boxes square to the axes,
/// and places the resulting boxes with `placement`. Misfits inside the inputs are all reported.
fn boolean(
    graph: &Graph,
    node: NodeId,
    inputs: &[NodeId],
    placement: &Affine,
    found: &mut Extraction,
    operation: impl FnOnce(&[Vec<Cuboid>]) -> Vec<Cuboid>,
) {
    let mut sets = Vec::with_capacity(inputs.len());
    let mut misfits = Vec::new();
    let mut is_turned = false;
    for input in inputs {
        let inner = extract(graph, *input);
        if !inner.misfits.is_empty() {
            misfits.extend(inner.misfits);
            continue;
        }
        match inner.boxes.iter().map(aligned).collect::<Option<Vec<Cuboid>>>() {
            Some(set) => sets.push(set),
            None => is_turned = true,
        }
    }
    if is_turned {
        misfits.push((node, Misfit::TurnedBoolean));
    }
    if !misfits.is_empty() {
        found.misfits.extend(misfits);
        return;
    }
    found.boxes.extend(operation(&sets).into_iter().map(|cuboid| PlacedBox { cuboid, placement: *placement, node }));
}

/// The box as an axis-aligned box of its parent frame, when its placement only moves, scales or
/// flips it along the axes.
fn aligned(placed: &PlacedBox) -> Option<Cuboid> {
    let square = placed.placement.linear.iter().all(|row| row.iter().filter(|value| value.abs() > 1e-9).count() == 1);
    if !square {
        return None;
    }
    let corners = [placed.cuboid.low, placed.cuboid.high].map(|corner| placed.placement.apply(corner));
    Cuboid::new(
        [0, 1, 2].map(|axis| corners[0][axis].min(corners[1][axis])),
        [0, 1, 2].map(|axis| corners[0][axis].max(corners[1][axis])),
    )
}
