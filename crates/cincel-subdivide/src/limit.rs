//! Moves the vertices of an all-quad mesh onto the Catmull–Clark limit surface, so the result
//! sits where infinite subdivision would put it instead of one level short.

use crate::catmull_clark::{add, scaled};
use crate::mesh::{PolygonMesh, edge_key};
use std::collections::{HashMap, HashSet};

/// Expects every face to be a quad, which holds after one subdivision step.
pub fn to_limit_surface(mesh: &PolygonMesh) -> PolygonMesh {
    let count = mesh.positions.len();
    let mut neighbours: Vec<HashSet<u32>> = vec![HashSet::new(); count];
    let mut diagonal_sum = vec![[0.0; 3]; count];
    let mut edge_faces: HashMap<(u32, u32), usize> = HashMap::new();
    for face in &mesh.faces {
        for corner in 0..face.len() {
            let (here, next) = (face[corner], face[(corner + 1) % face.len()]);
            neighbours[here as usize].insert(next);
            neighbours[next as usize].insert(here);
            *edge_faces.entry(edge_key(here, next)).or_default() += 1;
            add(&mut diagonal_sum[here as usize], mesh.positions[face[(corner + 2) % face.len()] as usize]);
        }
    }
    let is_sharp = |first: u32, second: u32| {
        let key = edge_key(first, second);
        mesh.creases.contains(&key) || edge_faces.get(&key) != Some(&2)
    };
    let positions = (0..count)
        .map(|vertex| {
            let here = mesh.positions[vertex];
            let sharp: Vec<u32> =
                neighbours[vertex].iter().copied().filter(|other| is_sharp(vertex as u32, *other)).collect();
            match sharp.as_slice() {
                [first, second] => {
                    let mut sum = scaled(here, 4.0);
                    add(&mut sum, mesh.positions[*first as usize]);
                    add(&mut sum, mesh.positions[*second as usize]);
                    scaled(sum, 1.0 / 6.0)
                }
                sharp if sharp.len() > 2 || neighbours[vertex].is_empty() => here,
                _ => {
                    let n = neighbours[vertex].len() as f64;
                    let mut sum = scaled(here, n * n);
                    for other in &neighbours[vertex] {
                        add(&mut sum, scaled(mesh.positions[*other as usize], 4.0));
                    }
                    add(&mut sum, diagonal_sum[vertex]);
                    scaled(sum, 1.0 / (n * (n + 5.0)))
                }
            }
        })
        .collect();
    PolygonMesh { positions, ..mesh.clone() }
}
