//! What each vertex may collapse onto, from its open edges and its seams, and the open-edge loop
//! through each border and seam vertex.

use crate::adjacency::{Adjacency, NONE};
use crate::weld::Weld;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// Not on a seam or a border.
    Manifold,
    /// Not on a seam; exactly two open edges.
    Border,
    /// On an attribute seam with exactly two seam edges.
    Seam,
    /// None of the above (several open edges, or a position shared by more than two vertices).
    Locked,
}

const KIND_COUNT: usize = 4;

/// `CAN_COLLAPSE[from][to]`, meshoptimizer's table without the kinds of its permissive mode:
/// collapsing keeps the target's kind, so a border vertex only lands on its border, a seam
/// vertex on its seam.
const CAN_COLLAPSE: [[bool; KIND_COUNT]; KIND_COUNT] =
    [[true, true, true, true], [false, true, false, true], [false, false, true, true], [false; KIND_COUNT]];

/// Edges between these kinds appear twice (once from each side), so one copy is skipped.
const HAS_OPPOSITE: [[bool; KIND_COUNT]; KIND_COUNT] =
    [[true, true, true, true], [true, false, true, false], [true, true, true, true], [true, false, true, false]];

pub(crate) fn can_collapse(from: Kind, to: Kind) -> bool {
    CAN_COLLAPSE[from as usize][to as usize]
}

pub(crate) fn has_opposite(from: Kind, to: Kind) -> bool {
    HAS_OPPOSITE[from as usize][to as usize]
}

/// The single open edge leaving (`forward`) and entering (`backward`) each vertex; `NONE` when
/// there is none, the vertex itself when there are several.
pub(crate) struct Loops {
    pub forward: Vec<u32>,
    pub backward: Vec<u32>,
}

pub(crate) fn classify(adjacency: &Adjacency, weld: &Weld) -> (Vec<Kind>, Loops) {
    let loops = open_edges(adjacency, weld.remap.len());
    let mut kinds = vec![Kind::Locked; weld.remap.len()];
    for vertex in 0..kinds.len() {
        let first = weld.remap[vertex] as usize;
        kinds[vertex] = if first != vertex { kinds[first] } else { primary_kind(vertex as u32, weld, &loops) };
    }
    (kinds, loops)
}

fn open_edges(adjacency: &Adjacency, vertex_count: usize) -> Loops {
    let mut incoming = vec![NONE; vertex_count];
    let mut outgoing = vec![NONE; vertex_count];
    for vertex in 0..vertex_count as u32 {
        for edge in adjacency.edges_of(vertex) {
            let target = edge.next;
            if target == vertex {
                // A degenerate triangle's self edge would close another open edge; mark the vertex
                // as having several open edges so it becomes locked instead of falsely manifold.
                incoming[vertex as usize] = vertex;
                outgoing[vertex as usize] = vertex;
            } else if !adjacency.has_edge(target, vertex) {
                let slot = &mut incoming[target as usize];
                *slot = if *slot == NONE { vertex } else { target };
                let slot = &mut outgoing[vertex as usize];
                *slot = if *slot == NONE { target } else { vertex };
            }
        }
    }
    Loops { forward: outgoing, backward: incoming }
}

fn primary_kind(vertex: u32, weld: &Weld, loops: &Loops) -> Kind {
    let index = vertex as usize;
    let remap = |other: u32| weld.remap[other as usize];
    let (open_in, open_out) = (loops.backward[index], loops.forward[index]);
    let wedge = weld.wedge[index];
    if wedge == vertex {
        if open_in == NONE && open_out == NONE {
            return Kind::Manifold;
        }
        // A half-seam: one vertex touching both vertices of a seam is treated as on the seam.
        if open_in != NONE && open_out != NONE && remap(open_in) == remap(open_out) && open_in != vertex {
            return Kind::Seam;
        }
        return if open_in != vertex && open_out != vertex { Kind::Border } else { Kind::Locked };
    }
    if weld.wedge[wedge as usize] != vertex {
        // More than two vertices share the position.
        return Kind::Locked;
    }
    let (wedge_in, wedge_out) = (loops.backward[wedge as usize], loops.forward[wedge as usize]);
    let is_single = |open: u32, owner: u32| open != NONE && open != owner;
    let is_seam = is_single(open_in, vertex)
        && is_single(open_out, vertex)
        && is_single(wedge_in, wedge)
        && is_single(wedge_out, wedge)
        && remap(open_in) == remap(wedge_out)
        && remap(open_out) == remap(wedge_in)
        && remap(open_in) != remap(open_out);
    if is_seam { Kind::Seam } else { Kind::Locked }
}
