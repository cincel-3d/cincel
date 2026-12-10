//! As-rigid-as-possible refinement (Liu et al. 2008): starting from the conformal map, alternates
//! fitting the closest rotation to each triangle and solving for the texture coordinates that best
//! follow those rotations. Conformal maps keep angles but can shrink far ends; this evens out areas.

use crate::distortion::{gradient_basis, jacobian};
use crate::least_squares::LeastSquares;
use crate::topology::LocalMesh;
use crate::vector::{Vec2, flattened};

pub(crate) fn as_rigid_as_possible(local: &LocalMesh, uvs: &mut [Vec2], iterations: usize) {
    let triangles: Vec<([usize; 3], [Vec2; 3], f64)> = local
        .triangles
        .iter()
        .filter_map(|triangle| {
            let (basis, area) = gradient_basis(flattened(triangle.map(|vertex| local.positions[vertex])))?;
            Some((*triangle, basis, area))
        })
        .collect();
    if local.positions.len() < 3 || triangles.is_empty() {
        return;
    }
    // Vertex 0 stays put, which fixes the free translation; u and v share one matrix, factored
    // once for every iteration.
    let mut system = LeastSquares::new(uvs.len() - 1);
    for (triangle, basis, area) in &triangles {
        let weight = area.sqrt();
        for direction in [0, 1] {
            let entries = (0..3)
                .filter(|corner| triangle[*corner] != 0)
                .map(|corner| (triangle[corner] - 1, basis[corner][direction] * weight))
                .collect();
            system.add_row(entries);
        }
    }
    let solver = system.prepare();
    for _ in 0..iterations {
        let rotations: Vec<[[f64; 2]; 2]> = triangles
            .iter()
            .map(|(triangle, basis, _)| closest_rotation(jacobian(basis, triangle.map(|vertex| uvs[vertex]))))
            .collect();
        for channel in 0..2 {
            let mut targets = Vec::with_capacity(triangles.len() * 2);
            for ((triangle, basis, area), rotation) in triangles.iter().zip(&rotations) {
                let weight = area.sqrt();
                for direction in 0..2 {
                    let pinned: f64 = (0..3)
                        .filter(|corner| triangle[*corner] == 0)
                        .map(|corner| basis[corner][direction] * weight * uvs[0][channel])
                        .sum();
                    targets.push(rotation[channel][direction] * weight - pinned);
                }
            }
            let current: Vec<f64> = uvs[1..].iter().map(|uv| uv[channel]).collect();
            for (vertex, value) in solver.solve(&targets, &current).into_iter().enumerate() {
                uvs[vertex + 1][channel] = value;
            }
        }
    }
}

/// The rotation nearest a 2×2 matrix in the Frobenius sense.
fn closest_rotation([[a, b], [c, d]]: [[f64; 2]; 2]) -> [[f64; 2]; 2] {
    let angle = (c - b).atan2(a + d);
    let (sine, cosine) = angle.sin_cos();
    [[cosine, -sine], [sine, cosine]]
}
