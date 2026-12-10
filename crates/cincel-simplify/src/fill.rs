//! The starting quadrics: each triangle's plane on its welded corners, a faint pull toward each
//! vertex's own position, edge planes along borders and seams, and per-vertex attribute quadrics.

use crate::classify::{Kind, Loops};
use crate::quadric::{Quadric, QuadricGrad, Vector3};

/// Keeps flat regions well conditioned without changing shape or error (meshoptimizer's default).
const REGULARIZATION: f32 = 1e-7;
/// Seam edges get a light pull (applied twice, once per side); border edges a strong one.
const SEAM_EDGE_WEIGHT: f32 = 0.5;
const BORDER_EDGE_WEIGHT: f32 = 10.0;

/// Position quadrics live on the welded vertex; attribute quadrics on every vertex.
pub(crate) struct Quadrics {
    pub position: Vec<Quadric>,
    pub attribute: Vec<Quadric>,
    /// `attribute_count` gradients per vertex.
    pub gradients: Vec<QuadricGrad>,
    pub attribute_count: usize,
}

pub(crate) fn face_quadrics(quadrics: &mut [Quadric], indices: &[u32], positions: &[Vector3], remap: &[u32]) {
    for triangle in indices.as_chunks::<3>().0 {
        let [i0, i1, i2] = [triangle[0] as usize, triangle[1] as usize, triangle[2] as usize];
        let q = Quadric::from_triangle(positions[i0], positions[i1], positions[i2], 1.0);
        for corner in [i0, i1, i2] {
            quadrics[remap[corner] as usize].add(&q);
        }
    }
}

pub(crate) fn vertex_quadrics(quadrics: &mut [Quadric], positions: &[Vector3], remap: &[u32]) {
    for (vertex, position) in positions.iter().enumerate() {
        if remap[vertex] as usize != vertex {
            continue;
        }
        let q = Quadric::from_point(*position, quadrics[vertex].w * REGULARIZATION);
        quadrics[vertex].add(&q);
    }
}

pub(crate) fn edge_quadrics(
    quadrics: &mut [Quadric],
    indices: &[u32],
    positions: &[Vector3],
    remap: &[u32],
    kinds: &[Kind],
    loops: &Loops,
) {
    for triangle in indices.as_chunks::<3>().0 {
        for corner in 0..3 {
            let (i0, i1, i2) = (triangle[corner], triangle[(corner + 1) % 3], triangle[(corner + 2) % 3]);
            let (k0, k1) = (kinds[i0 as usize], kinds[i1 as usize]);
            if !is_loop_edge(i0, i1, k0, k1, loops) {
                continue;
            }
            let weight = if k0 == Kind::Seam || k1 == Kind::Seam { SEAM_EDGE_WEIGHT } else { BORDER_EDGE_WEIGHT };
            let (p0, p1, p2) = (positions[i0 as usize], positions[i1 as usize], positions[i2 as usize]);
            let mut q = Quadric::from_triangle_edge(p0, p1, p2, weight);
            // The triangle's plane too, at no extra weight, steadies collapses in both directions.
            let mut plane = Quadric::from_triangle(p0, p1, p2, weight);
            plane.w = 0.0;
            q.add(&plane);
            quadrics[remap[i0 as usize] as usize].add(&q);
            quadrics[remap[i1 as usize] as usize].add(&q);
        }
    }
}

/// An edge along a border or seam loop. Edges from a loop vertex to a locked one count too, so
/// the border edge next to a corner gets its error.
fn is_loop_edge(i0: u32, i1: u32, k0: Kind, k1: Kind, loops: &Loops) -> bool {
    let is_on_loop = |kind: Kind| kind == Kind::Border || kind == Kind::Seam;
    if k0 == Kind::Manifold || k1 == Kind::Manifold || !(is_on_loop(k0) || is_on_loop(k1)) {
        return false;
    }
    if is_on_loop(k0) && loops.forward[i0 as usize] != i1 {
        return false;
    }
    !(is_on_loop(k1) && loops.backward[i1 as usize] != i0)
}

pub(crate) fn attribute_quadrics(quadrics: &mut Quadrics, indices: &[u32], positions: &[Vector3], attributes: &[f32]) {
    let count = quadrics.attribute_count;
    let mut gradients = vec![QuadricGrad::default(); count];
    for triangle in indices.as_chunks::<3>().0 {
        let corners = [triangle[0] as usize, triangle[1] as usize, triangle[2] as usize];
        let values = corners.map(|vertex| &attributes[vertex * count..(vertex + 1) * count]);
        let q = Quadric::from_attributes(corners.map(|vertex| positions[vertex]), values, &mut gradients);
        for vertex in corners {
            quadrics.attribute[vertex].add(&q);
            for (sum, gradient) in quadrics.gradients[vertex * count..(vertex + 1) * count].iter_mut().zip(&gradients) {
                sum.add(gradient);
            }
        }
    }
}
