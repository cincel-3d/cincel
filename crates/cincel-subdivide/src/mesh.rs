//! A polygon mesh with a group per face (for naming) and a set of creased edges.

use std::collections::HashSet;

/// An undirected edge, its smaller vertex first.
pub type EdgeKey = (u32, u32);

pub fn edge_key(first: u32, second: u32) -> EdgeKey {
    (first.min(second), first.max(second))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PolygonMesh {
    pub positions: Vec<[f64; 3]>,
    /// Counter-clockwise seen from outside.
    pub faces: Vec<Vec<u32>>,
    /// One group per face; children keep their parent's.
    pub face_groups: Vec<u32>,
    pub creases: HashSet<EdgeKey>,
}

impl PolygonMesh {
    /// Triangles for a mesh kernel, each quad split along its shorter diagonal, with their groups.
    pub fn triangles(&self) -> (Vec<[u32; 3]>, Vec<u32>) {
        let mut triangles = Vec::with_capacity(self.faces.len() * 2);
        let mut groups = Vec::with_capacity(self.faces.len() * 2);
        for (face, group) in self.faces.iter().zip(&self.face_groups) {
            for triangle in self.split(face) {
                triangles.push(triangle);
                groups.push(*group);
            }
        }
        (triangles, groups)
    }

    fn split(&self, face: &[u32]) -> Vec<[u32; 3]> {
        if let [a, b, c, d] = *face {
            let distance = |p: u32, q: u32| {
                let (p, q) = (self.positions[p as usize], self.positions[q as usize]);
                (0..3).map(|axis| (p[axis] - q[axis]).powi(2)).sum::<f64>()
            };
            return if distance(a, c) <= distance(b, d) {
                vec![[a, b, c], [a, c, d]]
            } else {
                vec![[a, b, d], [b, c, d]]
            };
        }
        (1..face.len() - 1).map(|index| [face[0], face[index], face[index + 1]]).collect()
    }
}
