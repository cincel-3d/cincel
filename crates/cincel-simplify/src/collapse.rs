//! Candidate edge collapses for one pass: which edges topology allows, in which direction each is
//! cheapest by the quadrics, and their order by error.

use crate::adjacency::Adjacency;
use crate::classify::{Kind, Loops, can_collapse, has_opposite};
use crate::fill::Quadrics;
use crate::quadric::Vector3;
use crate::weld::Weld;

/// Collapses are bucketed by the top 12 bits of their error's exponent and mantissa (the order
/// need not be exact); exponents of 32 and above share the last bin, as such errors are useless.
const SORT_BITS: u32 = 12;
const SORT_BINS: usize = 2048 + 512;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Collapse {
    pub from: u32,
    pub to: u32,
    /// Picked: the edge may collapse either way. Ranked: the cheaper way was chosen.
    pub is_two_way: bool,
    pub error: f32,
}

/// Upper bound on collapses per pass: edges on two-sided vertices are counted once.
pub(crate) fn bound(adjacency: &Adjacency, kinds: &[Kind], index_count: usize) -> usize {
    let two_sided: usize = (0..kinds.len())
        .filter(|&vertex| matches!(kinds[vertex], Kind::Manifold | Kind::Seam))
        .map(|vertex| adjacency.edge_count(vertex))
        .sum();
    // Three spare so the bound is checked once per triangle, not once per edge.
    index_count - two_sided / 2 + 3
}

pub(crate) fn pick(capacity: usize, indices: &[u32], weld: &Weld, kinds: &[Kind], loops: &Loops) -> Vec<Collapse> {
    let mut collapses = Vec::new();
    for triangle in indices.as_chunks::<3>().0 {
        if collapses.len() + 3 > capacity {
            break;
        }
        for corner in 0..3 {
            let (i0, i1) = (triangle[corner], triangle[(corner + 1) % 3]);
            if let Some(collapse) = candidate(i0, i1, weld, kinds, loops) {
                collapses.push(collapse);
            }
        }
    }
    collapses
}

fn candidate(i0: u32, i1: u32, weld: &Weld, kinds: &[Kind], loops: &Loops) -> Option<Collapse> {
    let (r0, r1) = (weld.remap[i0 as usize], weld.remap[i1 as usize]);
    // Zero-length edges are left alone: they may hold the mesh together.
    if r0 == r1 {
        return None;
    }
    let (k0, k1) = (kinds[i0 as usize], kinds[i1 as usize]);
    let (forward, backward) = (can_collapse(k0, k1), can_collapse(k1, k0));
    if !forward && !backward {
        return None;
    }
    // Two-sided edges appear twice; keep one copy.
    if has_opposite(k0, k1) && r1 > r0 {
        return None;
    }
    // Two loop vertices without an edge between them on the loop belong to different loops.
    let is_on_loop = |kind: Kind| kind == Kind::Border || kind == Kind::Seam;
    if is_on_loop(k0) && k1 != Kind::Manifold && loops.forward[i0 as usize] != i1 {
        return None;
    }
    if is_on_loop(k1) && k0 != Kind::Manifold && loops.backward[i1 as usize] != i0 {
        return None;
    }
    let is_two_way = forward && backward;
    let (from, to) = if is_two_way || forward { (i0, i1) } else { (i1, i0) };
    Some(Collapse { from, to, is_two_way, error: 0.0 })
}

/// Read-only inputs of ranking and collapsing.
pub(crate) struct Surface<'a> {
    pub positions: &'a [Vector3],
    pub attributes: &'a [f32],
    pub weld: &'a Weld,
    pub kinds: &'a [Kind],
}

pub(crate) fn rank(collapses: &mut [Collapse], surface: &Surface, quadrics: &Quadrics, loops: &Loops) {
    for collapse in collapses.iter_mut() {
        let (i0, i1) = (collapse.from, collapse.to);
        let mut forward = position_error(surface, quadrics, i0, i1);
        let mut backward = if collapse.is_two_way { position_error(surface, quadrics, i1, i0) } else { f32::MAX };
        if quadrics.attribute_count > 0 {
            forward += attribute_error(surface, quadrics, i0, i1);
            backward += if collapse.is_two_way { attribute_error(surface, quadrics, i1, i0) } else { 0.0 };
            // A seam's two sides have separate attribute quadrics; both sides move together.
            if surface.kinds[i0 as usize] == Kind::Seam {
                let (s0, s1) = seam_partner(i0, i1, surface.weld, loops);
                forward += attribute_error(surface, quadrics, s0, s1);
                backward += if collapse.is_two_way { attribute_error(surface, quadrics, s1, s0) } else { 0.0 };
            }
        }
        let is_reversed = collapse.is_two_way & (backward < forward);
        if is_reversed {
            (collapse.from, collapse.to) = (i1, i0);
        }
        collapse.error = if backward < forward { backward } else { forward };
    }
}

fn position_error(surface: &Surface, quadrics: &Quadrics, from: u32, to: u32) -> f32 {
    quadrics.position[surface.weld.remap[from as usize] as usize].error(surface.positions[to as usize])
}

fn attribute_error(surface: &Surface, quadrics: &Quadrics, from: u32, to: u32) -> f32 {
    let count = quadrics.attribute_count;
    let (from, to) = (from as usize, to as usize);
    quadrics.attribute[from].attribute_error(
        &quadrics.gradients[from * count..(from + 1) * count],
        surface.positions[to],
        &surface.attributes[to * count..(to + 1) * count],
    )
}

/// The other side of seam edge `i0`→`i1`: the wedge of `i0` and the matching wedge of `i1`, found
/// through the loops since a locked target may have more than two wedges.
pub(crate) fn seam_partner(i0: u32, i1: u32, weld: &Weld, loops: &Loops) -> (u32, u32) {
    let s0 = weld.wedge[i0 as usize];
    let s1 = if loops.forward[i0 as usize] == i1 { loops.backward[s0 as usize] } else { loops.forward[s0 as usize] };
    debug_assert!(
        s1 != crate::adjacency::NONE && weld.remap[s1 as usize] == weld.remap[i1 as usize],
        "broken seam pair at {i0}->{i1}"
    );
    // meshoptimizer's guard for a broken pair, which its assertions rule out.
    let s1 = if s1 != crate::adjacency::NONE { s1 } else { weld.wedge[i1 as usize] };
    (s0, s1)
}

/// Collapse indices ordered by error, by counting sort on the error's high bits.
pub(crate) fn sort(collapses: &[Collapse]) -> Vec<u32> {
    let key = |collapse: &Collapse| (((collapse.error.to_bits() << 1) >> (32 - SORT_BITS)) as usize).min(SORT_BINS - 1);
    let mut histogram = vec![0u32; SORT_BINS];
    for collapse in collapses {
        histogram[key(collapse)] += 1;
    }
    let mut sum = 0;
    for slot in histogram.iter_mut() {
        let count = *slot;
        *slot = sum;
        sum += count;
    }
    let mut order = vec![0u32; collapses.len()];
    for (index, collapse) in collapses.iter().enumerate() {
        let slot = &mut histogram[key(collapse)];
        order[*slot as usize] = index as u32;
        *slot += 1;
    }
    order
}
