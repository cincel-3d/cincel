//! Independent mesh validator: judges any tool's output without trusting that tool's own checks.
//! A mesh is a valid solid only if it is closed, edge-manifold and consistently oriented. A model
//! of several touching parts in one file is closed but not edge-manifold where the parts meet.

use crate::mesh::TriMesh;
use std::collections::HashMap;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct MeshReport {
    pub triangles: usize,
    /// Directed edges with no opposite partner: holes in the surface.
    pub open_edges: usize,
    /// Edges used a different number of times in each direction: flipped triangles or tears.
    pub bad_edges: usize,
    /// Edges where several closed surfaces meet, evenly in both directions: parts that touch.
    pub touching_edges: usize,
    pub volume: f64,
    /// Connected pieces (by shared vertices).
    pub bodies: usize,
    /// Through-holes of the whole mesh, from its Euler characteristic; meaningful only when valid.
    /// (Touching parts are one body here, so for those it is not.)
    pub genus: i64,
}

impl MeshReport {
    pub fn is_valid_solid(&self) -> bool {
        self.is_closed() && self.touching_edges == 0
    }

    /// Closed and consistently oriented, allowing parts that touch: a sound multi-part model.
    pub fn is_closed(&self) -> bool {
        self.triangles > 0 && self.open_edges == 0 && self.bad_edges == 0 && self.volume > 0.0
    }
}

pub fn inspect(mesh: &TriMesh) -> MeshReport {
    let mut uses: HashMap<(u32, u32), u32> = HashMap::new();
    for triangle in &mesh.triangles {
        for corner in 0..3 {
            *uses.entry((triangle[corner], triangle[(corner + 1) % 3])).or_default() += 1;
        }
    }
    let mut report = MeshReport { triangles: mesh.triangles.len(), ..MeshReport::default() };
    for (&(from, to), &count) in &uses {
        let reverse = uses.get(&(to, from)).copied().unwrap_or(0);
        if reverse == 0 {
            report.open_edges += 1;
        } else if count != reverse {
            report.bad_edges += 1;
        } else if count > 1 {
            report.touching_edges += 1;
        }
    }
    report.volume = (0..mesh.triangles.len())
        .map(|triangle| {
            let [a, b, c] = mesh.corners(triangle);
            dot(a, cross(b, c)) / 6.0
        })
        .sum();
    report.bodies = components(mesh).len();
    let used_vertices = {
        let mut used = vec![false; mesh.positions.len()];
        mesh.triangles.iter().flatten().for_each(|&index| used[index as usize] = true);
        used.iter().filter(|&&is_used| is_used).count() as i64
    };
    let edges = (uses.len() / 2) as i64;
    let euler = used_vertices - edges + mesh.triangles.len() as i64;
    // Each closed body contributes 2 - 2·genus to the Euler characteristic.
    report.genus = (2 * report.bodies as i64 - euler) / 2;
    report
}

/// The mesh split into its connected pieces (by shared vertices), each with its own vertex list.
pub fn components(mesh: &TriMesh) -> Vec<TriMesh> {
    let labels = body_labels(mesh);
    let mut pieces: Vec<TriMesh> = Vec::new();
    let mut piece_of_label: HashMap<u32, usize> = HashMap::new();
    let mut local_index: HashMap<u32, u32> = HashMap::new();
    for (triangle, &label) in mesh.triangles.iter().zip(&labels) {
        let piece = *piece_of_label.entry(label).or_insert_with(|| {
            pieces.push(TriMesh::default());
            pieces.len() - 1
        });
        let corners = triangle.map(|vertex| {
            *local_index.entry(vertex).or_insert_with(|| {
                pieces[piece].positions.push(mesh.positions[vertex as usize]);
                (pieces[piece].positions.len() - 1) as u32
            })
        });
        pieces[piece].triangles.push(corners);
    }
    pieces
}

/// For each triangle, a label shared by every triangle of its connected piece.
fn body_labels(mesh: &TriMesh) -> Vec<u32> {
    let mut parent: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    fn root(parent: &mut [u32], mut node: u32) -> u32 {
        while parent[node as usize] != node {
            parent[node as usize] = parent[parent[node as usize] as usize];
            node = parent[node as usize];
        }
        node
    }
    for triangle in &mesh.triangles {
        let first = root(&mut parent, triangle[0]);
        for &other in &triangle[1..] {
            let other_root = root(&mut parent, other);
            parent[other_root as usize] = first;
        }
    }
    mesh.triangles.iter().map(|triangle| root(&mut parent, triangle[0])).collect()
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
