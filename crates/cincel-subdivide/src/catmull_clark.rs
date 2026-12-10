//! One Catmull–Clark step. Every face becomes quads (one per corner); creased edges use the curve
//! rules, so a crease subdivides as a cubic B-spline and corners of three or more creases stay put.

use crate::mesh::{EdgeKey, PolygonMesh, edge_key};
use std::collections::HashMap;

struct Edge {
    faces: Vec<usize>,
    point: u32,
}

pub fn subdivide_once(mesh: &PolygonMesh) -> PolygonMesh {
    let vertex_count = mesh.positions.len();
    let face_points: Vec<[f64; 3]> = mesh.faces.iter().map(|face| centroid(mesh, face)).collect();
    let edges = edges_of(mesh, vertex_count as u32 + mesh.faces.len() as u32);
    let mut positions = vertex_points(mesh, &face_points, &edges);
    positions.extend_from_slice(&face_points);
    let mut ordered: Vec<(&EdgeKey, &Edge)> = edges.iter().collect();
    ordered.sort_by_key(|(_, edge)| edge.point);
    for (key, edge) in &ordered {
        positions.push(edge_point(mesh, key, edge, &face_points));
    }
    let mut faces = Vec::with_capacity(mesh.faces.len() * 4);
    let mut face_groups = Vec::with_capacity(mesh.faces.len() * 4);
    for (index, face) in mesh.faces.iter().enumerate() {
        let center = (vertex_count + index) as u32;
        for corner in 0..face.len() {
            let (previous, here, next) =
                (face[(corner + face.len() - 1) % face.len()], face[corner], face[(corner + 1) % face.len()]);
            let outgoing = edges[&edge_key(here, next)].point;
            let incoming = edges[&edge_key(previous, here)].point;
            faces.push(vec![here, outgoing, center, incoming]);
            face_groups.push(mesh.face_groups[index]);
        }
    }
    let creases = mesh
        .creases
        .iter()
        .filter_map(|key| edges.get(key).map(|edge| (key, edge.point)))
        .flat_map(|(&(first, second), middle)| [edge_key(first, middle), edge_key(middle, second)])
        .collect();
    PolygonMesh { positions, faces, face_groups, creases }
}

/// How far the next level bends away from `before`'s straight edges: its chord error. `after` must
/// be `subdivide_once(before)`, whose edge points follow the same numbering.
pub fn chord_error(before: &PolygonMesh, after: &PolygonMesh) -> f64 {
    let first_point = (before.positions.len() + before.faces.len()) as u32;
    edges_of(before, first_point)
        .iter()
        .map(|(key, edge)| {
            let [a, b, middle] = [key.0, key.1, edge.point].map(|vertex| after.positions[vertex as usize]);
            (0..3).map(|axis| (middle[axis] - (a[axis] + b[axis]) / 2.0).powi(2)).sum::<f64>().sqrt()
        })
        .fold(0.0, f64::max)
}

fn centroid(mesh: &PolygonMesh, face: &[u32]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for &vertex in face {
        add(&mut sum, mesh.positions[vertex as usize]);
    }
    scaled(sum, 1.0 / face.len() as f64)
}

/// Every edge with its faces, numbered in order of first appearance starting at `first_point`.
fn edges_of(mesh: &PolygonMesh, first_point: u32) -> HashMap<EdgeKey, Edge> {
    let mut edges: HashMap<EdgeKey, Edge> = HashMap::new();
    for (index, face) in mesh.faces.iter().enumerate() {
        for corner in 0..face.len() {
            let key = edge_key(face[corner], face[(corner + 1) % face.len()]);
            let next_point = first_point + edges.len() as u32;
            edges.entry(key).or_insert(Edge { faces: Vec::new(), point: next_point }).faces.push(index);
        }
    }
    edges
}

fn is_sharp(mesh: &PolygonMesh, key: &EdgeKey, edge: &Edge) -> bool {
    edge.faces.len() != 2 || mesh.creases.contains(key)
}

fn edge_point(mesh: &PolygonMesh, key: &EdgeKey, edge: &Edge, face_points: &[[f64; 3]]) -> [f64; 3] {
    let mut sum = mesh.positions[key.0 as usize];
    add(&mut sum, mesh.positions[key.1 as usize]);
    if is_sharp(mesh, key, edge) {
        return scaled(sum, 0.5);
    }
    edge.faces.iter().for_each(|face| add(&mut sum, face_points[*face]));
    scaled(sum, 0.25)
}

fn vertex_points(mesh: &PolygonMesh, face_points: &[[f64; 3]], edges: &HashMap<EdgeKey, Edge>) -> Vec<[f64; 3]> {
    let count = mesh.positions.len();
    let mut face_sum = vec![[0.0; 3]; count];
    let mut face_count = vec![0usize; count];
    for (index, face) in mesh.faces.iter().enumerate() {
        for &vertex in face {
            add(&mut face_sum[vertex as usize], face_points[index]);
            face_count[vertex as usize] += 1;
        }
    }
    let mut midpoint_sum = vec![[0.0; 3]; count];
    let mut valence = vec![0usize; count];
    let mut sharp_neighbours: Vec<Vec<u32>> = vec![Vec::new(); count];
    for (key, edge) in edges {
        let middle = scaled(sum2(mesh.positions[key.0 as usize], mesh.positions[key.1 as usize]), 0.5);
        for (end, other) in [(key.0, key.1), (key.1, key.0)] {
            add(&mut midpoint_sum[end as usize], middle);
            valence[end as usize] += 1;
            if is_sharp(mesh, key, edge) {
                sharp_neighbours[end as usize].push(other);
            }
        }
    }
    (0..count)
        .map(|vertex| {
            let here = mesh.positions[vertex];
            match sharp_neighbours[vertex].as_slice() {
                [first, second] => {
                    let mut sum = scaled(here, 6.0);
                    add(&mut sum, mesh.positions[*first as usize]);
                    add(&mut sum, mesh.positions[*second as usize]);
                    scaled(sum, 1.0 / 8.0)
                }
                sharp if sharp.len() > 2 || valence[vertex] == 0 => here,
                _ => {
                    let n = valence[vertex] as f64;
                    let faces = scaled(face_sum[vertex], 1.0 / face_count[vertex] as f64);
                    let midpoints = scaled(midpoint_sum[vertex], 2.0 / n);
                    let mut sum = scaled(here, n - 3.0);
                    add(&mut sum, faces);
                    add(&mut sum, midpoints);
                    scaled(sum, 1.0 / n)
                }
            }
        })
        .collect()
}

pub(crate) fn add(sum: &mut [f64; 3], point: [f64; 3]) {
    (0..3).for_each(|axis| sum[axis] += point[axis]);
}

fn sum2(first: [f64; 3], second: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|axis| first[axis] + second[axis])
}

pub(crate) fn scaled(point: [f64; 3], factor: f64) -> [f64; 3] {
    point.map(|value| value * factor)
}
