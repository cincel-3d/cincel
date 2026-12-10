//! One chart as a small mesh of its own: local vertex numbers, its edges and its boundary. The
//! unwrapping methods need a disk (one boundary, no handles); this is where that is checked.

use crate::vector::Vec3;
use cincel_scene::TriangleMesh;
use std::collections::HashMap;

pub(crate) struct LocalMesh {
    /// Source vertex of each local vertex.
    pub sources: Vec<u32>,
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[usize; 3]>,
}

impl LocalMesh {
    pub fn of(mesh: &TriangleMesh, triangles: &[usize]) -> Self {
        let mut local_of: HashMap<u32, usize> = HashMap::new();
        let mut local = LocalMesh { sources: Vec::new(), positions: Vec::new(), triangles: Vec::new() };
        for &triangle in triangles {
            let corners = mesh.triangles[triangle].map(|source| {
                *local_of.entry(source).or_insert_with(|| {
                    local.sources.push(source);
                    local.positions.push(mesh.positions[source as usize]);
                    local.sources.len() - 1
                })
            });
            local.triangles.push(corners);
        }
        local
    }

    /// Each undirected edge with how many of the chart's triangles use it.
    fn edge_uses(&self) -> HashMap<(usize, usize), u32> {
        let mut uses = HashMap::new();
        for triangle in &self.triangles {
            for corner in 0..3 {
                let (a, b) = (triangle[corner], triangle[(corner + 1) % 3]);
                *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        uses
    }

    /// Vertices on the boundary, in no particular order.
    pub fn boundary_vertices(&self) -> Vec<usize> {
        let mut on_boundary = vec![false; self.positions.len()];
        for ((a, b), uses) in self.edge_uses() {
            if uses == 1 {
                on_boundary[a] = true;
                on_boundary[b] = true;
            }
        }
        (0..on_boundary.len()).filter(|vertex| on_boundary[*vertex]).collect()
    }

    /// A disk has Euler characteristic 1 and exactly one boundary loop; anything else (a tube, a
    /// closed surface, a face with a hole) must be cut before it can lie flat without overlap.
    pub fn is_disk(&self) -> bool {
        let uses = self.edge_uses();
        if uses.values().any(|count| *count > 2) {
            return false;
        }
        let euler = self.positions.len() as i64 - uses.len() as i64 + self.triangles.len() as i64;
        euler == 1 && self.boundary_loops(&uses) == 1
    }

    fn boundary_loops(&self, uses: &HashMap<(usize, usize), u32>) -> usize {
        let mut next: HashMap<usize, Vec<usize>> = HashMap::new();
        for ((a, b), count) in uses {
            if *count == 1 {
                next.entry(*a).or_default().push(*b);
                next.entry(*b).or_default().push(*a);
            }
        }
        let mut seen = std::collections::HashSet::new();
        let mut loops = 0;
        for &start in next.keys() {
            if !seen.insert(start) {
                continue;
            }
            loops += 1;
            let mut stack = vec![start];
            while let Some(vertex) = stack.pop() {
                for &neighbour in &next[&vertex] {
                    if seen.insert(neighbour) {
                        stack.push(neighbour);
                    }
                }
            }
        }
        loops
    }
}
