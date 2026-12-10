//! Merges mesh vertices whose coordinates are bit-for-bit identical. No tolerance: a gap of
//! any size between two faces' boundaries stays a gap, so the validator still sees it.

use crate::mesh_check::TriMesh;
use std::collections::HashMap;

pub fn weld_identical_positions(mesh: &TriMesh) -> TriMesh {
    let mut index_of: HashMap<[u64; 3], u32> = HashMap::with_capacity(mesh.positions.len());
    let mut positions = Vec::with_capacity(mesh.positions.len());
    let remap: Vec<u32> = mesh
        .positions
        .iter()
        .map(|position| {
            // -0.0 and 0.0 are the same point; normalise before taking the bits.
            let key = position.map(|coordinate| (coordinate + 0.0).to_bits());
            *index_of.entry(key).or_insert_with(|| {
                positions.push(*position);
                (positions.len() - 1) as u32
            })
        })
        .collect();
    let triangles = mesh.triangles.iter().map(|triangle| triangle.map(|index| remap[index as usize])).collect();
    TriMesh { positions, triangles }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicated_corner_is_merged_and_near_miss_is_kept() {
        let mesh = TriMesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0 + 1e-12, 0.0, 0.0]],
            triangles: vec![[0, 1, 2], [2, 3, 0]],
        };
        let welded = weld_identical_positions(&mesh);
        assert_eq!(welded.positions.len(), 3);
        assert_eq!(welded.triangles, vec![[0, 1, 0], [0, 2, 0]]);
    }
}
