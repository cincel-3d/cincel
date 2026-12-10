//! Tessellation of a B-rep shape into a closed triangle mesh whose triangles keep their face names,
//! the bridge to the mesh kernel and to rendering.

use crate::error::BrepError;
use crate::workshop::{BrepShape, UNLIMITED, Workshop};
use std::collections::HashMap;

/// Triangles grouped by face name; planar and curved faces of one name are separate groups.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LabelGroup {
    pub source: String,
    pub role: String,
    pub smooth: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LabeledMesh {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// Index into `groups` for each triangle.
    pub triangle_groups: Vec<u32>,
    pub groups: Vec<LabelGroup>,
}

impl Workshop {
    /// Every point within `chord` of the exact surface; the mesh is closed by construction.
    pub fn tessellate(&self, shape: &BrepShape, chord: f64) -> Result<LabeledMesh, BrepError> {
        let mesh = arris::mesh::tessellate(&self.model, shape.body, chord, &UNLIMITED)
            .map_err(|error| BrepError::kernel("tessellate", error))?;
        let mut groups: Vec<LabelGroup> = Vec::new();
        let mut group_of: HashMap<LabelGroup, u32> = HashMap::new();
        let mut triangle_groups = vec![0; mesh.triangles().len()];
        for range in mesh.faces() {
            let group = match shape.labels.get(&range.face) {
                Some(label) => LabelGroup {
                    source: label.source.clone(),
                    role: label.role.clone(),
                    smooth: self.is_curved(range.face),
                },
                None => LabelGroup { source: "?".into(), role: "face".into(), smooth: self.is_curved(range.face) },
            };
            let index = *group_of.entry(group.clone()).or_insert_with(|| {
                groups.push(group);
                (groups.len() - 1) as u32
            });
            triangle_groups[range.triangles.clone()].fill(index);
        }
        Ok(LabeledMesh {
            positions: mesh.positions().to_vec(),
            triangles: mesh.triangles().to_vec(),
            triangle_groups,
            groups,
        })
    }
}
