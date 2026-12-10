//! Rebuilds a polygon cage from a triangle mesh: two coplanar triangles of the same group that
//! form a convex quad become that quad, so a triangulated box subdivides like a box, not with the
//! diagonal ridges that triangles would leave.

use crate::mesh::{PolygonMesh, edge_key};
use std::collections::{HashMap, HashSet};

/// Normals closer than this count as the same plane.
const COPLANAR_COSINE: f64 = 1.0 - 1e-9;

pub fn from_triangles(
    positions: &[[f64; 3]],
    triangles: &[[u32; 3]],
    groups: &[u32],
    creases: HashSet<(u32, u32)>,
) -> PolygonMesh {
    let normals: Vec<[f64; 3]> = triangles.iter().map(|triangle| unit_normal(positions, triangle)).collect();
    let mut by_edge: HashMap<(u32, u32), usize> = HashMap::new();
    for (index, triangle) in triangles.iter().enumerate() {
        for corner in 0..3 {
            by_edge.insert((triangle[corner], triangle[(corner + 1) % 3]), index);
        }
    }
    let mut taken = vec![false; triangles.len()];
    let mut faces = Vec::with_capacity(triangles.len());
    let mut face_groups = Vec::with_capacity(triangles.len());
    for (index, triangle) in triangles.iter().enumerate() {
        if taken[index] {
            continue;
        }
        taken[index] = true;
        let partner = longest_edges_first(positions, triangle).into_iter().find_map(|corner| {
            let (from, to) = (triangle[corner], triangle[(corner + 1) % 3]);
            let other = *by_edge.get(&(to, from))?;
            let mergeable = !taken[other]
                && groups[other] == groups[index]
                && !creases.contains(&edge_key(from, to))
                && dot(normals[index], normals[other]) > COPLANAR_COSINE;
            let quad = mergeable.then(|| quad_from(triangle, corner, &triangles[other], from, to))?;
            is_convex(positions, &quad, normals[index]).then_some((other, quad))
        });
        match partner {
            Some((other, quad)) => {
                taken[other] = true;
                faces.push(quad);
            }
            None => faces.push(triangle.to_vec()),
        }
        face_groups.push(groups[index]);
    }
    PolygonMesh { positions: positions.to_vec(), faces, face_groups, creases }
}

/// The quad around the shared edge `from → to`, keeping the triangles' winding.
fn quad_from(triangle: &[u32; 3], corner: usize, other: &[u32; 3], from: u32, to: u32) -> Vec<u32> {
    let apex = triangle[(corner + 2) % 3];
    let far = *other.iter().find(|vertex| **vertex != from && **vertex != to).expect("a triangle has a third corner");
    vec![apex, from, far, to]
}

fn longest_edges_first(positions: &[[f64; 3]], triangle: &[u32; 3]) -> Vec<usize> {
    let length = |corner: usize| {
        let (p, q) = (positions[triangle[corner] as usize], positions[triangle[(corner + 1) % 3] as usize]);
        (0..3).map(|axis| (p[axis] - q[axis]).powi(2)).sum::<f64>()
    };
    let mut corners = vec![0, 1, 2];
    corners.sort_by(|a, b| length(*b).total_cmp(&length(*a)));
    corners
}

fn is_convex(positions: &[[f64; 3]], quad: &[u32], normal: [f64; 3]) -> bool {
    (0..4).all(|corner| {
        let [p, q, r] = [0, 1, 2].map(|step| positions[quad[(corner + step) % 4] as usize]);
        let turn = cross(sub(q, p), sub(r, q));
        dot(turn, normal) > 0.0
    })
}

fn unit_normal(positions: &[[f64; 3]], triangle: &[u32; 3]) -> [f64; 3] {
    let [p, q, r] = triangle.map(|vertex| positions[vertex as usize]);
    let normal = cross(sub(q, p), sub(r, p));
    let length = dot(normal, normal).sqrt().max(f64::MIN_POSITIVE);
    normal.map(|value| value / length)
}

fn sub(first: [f64; 3], second: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|axis| first[axis] - second[axis])
}

fn cross(u: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

fn dot(u: [f64; 3], v: [f64; 3]) -> f64 {
    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
}
