//! One pass of collapses, cheapest first, then folding their effects back into the quadrics, the
//! edge loops and the index buffer.

use crate::adjacency::{Adjacency, NONE};
use crate::classify::{Kind, Loops};
use crate::collapse::{Collapse, Surface, seam_partner};
use crate::fill::Quadrics;
use crate::quadric::Vector3;

/// A pass stops once errors pass this multiple of the error expected at its goal: many collapses
/// get blocked by neighbours that already moved, so the goal is padded.
const ERROR_GOAL_FACTOR: f32 = 1.5;
/// cos ~75°: a triangle whose normal turns further than this counts as flipped (a pure 90° check
/// lets a series of near-90° collapses flip a triangle in steps).
const FLIP_COSINE: f32 = 0.25;
/// Each collapse blocks about six others; a pass only gives up early past this share of its goal.
const BLOCKED_SHARE: usize = 6;

/// Outcome of a pass: `remap[v]` is where vertex `v` moved (itself if it stayed).
pub(crate) struct Pass {
    pub remap: Vec<u32>,
    pub collapses: usize,
}

pub(crate) struct Goals {
    pub triangles: usize,
    pub error_limit: f32,
}

pub(crate) fn perform(
    collapses: &[Collapse],
    order: &[u32],
    surface: &Surface,
    loops: &Loops,
    adjacency: &Adjacency,
    goals: &Goals,
    result_error: &mut f32,
) -> Pass {
    let vertex_count = surface.kinds.len();
    let mut remap: Vec<u32> = (0..vertex_count as u32).collect();
    let mut is_locked = vec![false; vertex_count];
    let (mut done, mut triangles) = (0, 0);
    let mut edge_goal = goals.triangles / 2;
    for &index in order {
        let collapse = &collapses[index as usize];
        if collapse.error > goals.error_limit || triangles >= goals.triangles {
            break;
        }
        let error_goal = if edge_goal < collapses.len() {
            ERROR_GOAL_FACTOR * collapses[order[edge_goal] as usize].error
        } else {
            f32::MAX
        };
        if collapse.error > error_goal && collapse.error > *result_error && triangles > goals.triangles / BLOCKED_SHARE
        {
            break;
        }
        let (i0, i1) = (collapse.from, collapse.to);
        let (r0, r1) = (surface.weld.remap[i0 as usize], surface.weld.remap[i1 as usize]);
        // A vertex moves at most once per pass, and nothing moves onto a vertex that moved,
        // because the collapses are not re-ranked within a pass.
        if is_locked[r0 as usize] || is_locked[r1 as usize] {
            continue;
        }
        if flips_triangles(adjacency, surface.positions, &remap, r0, r1) {
            // An invalid collapse should not count toward the error goal.
            edge_goal += 1;
            continue;
        }
        let kind = surface.kinds[i0 as usize];
        remap[i0 as usize] = i1;
        if kind == Kind::Seam {
            let (s0, s1) = seam_partner(i0, i1, surface.weld, loops);
            remap[s0 as usize] = s1;
        }
        is_locked[r0 as usize] = true;
        is_locked[r1 as usize] = true;
        // A border edge removes one triangle, other edges two.
        triangles += if kind == Kind::Border { 1 } else { 2 };
        done += 1;
        *result_error = if *result_error < collapse.error { collapse.error } else { *result_error };
    }
    Pass { remap, collapses: done }
}

/// Would moving welded vertex `i0` onto `i1` flip any of `i0`'s triangles that survive?
fn flips_triangles(adjacency: &Adjacency, positions: &[Vector3], remap: &[u32], i0: u32, i1: u32) -> bool {
    let (v0, v1) = (positions[i0 as usize], positions[i1 as usize]);
    adjacency.edges_of(i0).iter().any(|edge| {
        let (a, b) = (remap[edge.next as usize], remap[edge.prev as usize]);
        // Triangles this collapse removes, or an earlier one already removed.
        if a == i1 || b == i1 || a == b {
            return false;
        }
        flips(positions[a as usize], positions[b as usize], v0, v1)
    })
}

/// Does triangle a-b-c flip when c moves to d?
fn flips(a: Vector3, b: Vector3, c: Vector3, d: Vector3) -> bool {
    let eb = b.minus(a);
    let (before, after) = (eb.cross(c.minus(a)), eb.cross(d.minus(a)));
    let alignment = before.dot(after);
    let (area_before, area_after) = (before.dot(before), after.dot(after));
    alignment <= FLIP_COSINE * (area_before * area_after).sqrt()
}

/// Moved vertices hand their quadrics to their targets (a welded quadric once, from its primary).
pub(crate) fn merge_quadrics(quadrics: &mut Quadrics, moved: &[u32], welded: &[u32]) {
    let count = quadrics.attribute_count;
    for (i0, &i1) in moved.iter().enumerate() {
        let i1 = i1 as usize;
        if i1 == i0 {
            continue;
        }
        let (r0, r1) = (welded[i0] as usize, welded[i1] as usize);
        if i0 == r0 {
            let source = quadrics.position[r0];
            quadrics.position[r1].add(&source);
        }
        if count > 0 {
            let source = quadrics.attribute[i0];
            quadrics.attribute[i1].add(&source);
            for k in 0..count {
                let gradient = quadrics.gradients[i0 * count + k];
                quadrics.gradients[i1 * count + k].add(&gradient);
            }
        }
    }
}

/// Points each loop past moved vertices. When a seam edge collapsed against the loop's direction
/// the loop skips to the moved vertex's own successor.
pub(crate) fn remap_loop(around: &mut [u32], moved: &[u32]) {
    for vertex in 0..around.len() {
        let next = around[vertex];
        if next == NONE {
            continue;
        }
        let target = moved[next as usize];
        around[vertex] = if target as usize == vertex {
            let after = around[next as usize];
            if after != NONE { moved[after as usize] } else { NONE }
        } else {
            target
        };
    }
}

/// Rewrites triangles through `moved` and drops those that lost area: two corners at one position.
pub(crate) fn remap_indices(indices: &mut Vec<u32>, moved: &[u32], welded: &[u32]) {
    let mut write = 0;
    for read in (0..indices.len()).step_by(3) {
        let corners = [indices[read], indices[read + 1], indices[read + 2]].map(|vertex| moved[vertex as usize]);
        let [r0, r1, r2] = corners.map(|vertex| welded[vertex as usize]);
        if r0 != r1 && r0 != r2 && r1 != r2 {
            indices[write..write + 3].copy_from_slice(&corners);
            write += 3;
        }
    }
    indices.truncate(write);
}
