//! A labeled solid: a manifold mesh plus the table that names each of its triangles' faces.

use crate::error::KernelError;
use crate::facts::SolidFacts;
use crate::labels::{FaceRole, LabelTable};
use cincel_scene::{FaceGroup, Material, Part, TriangleMesh};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error as ManifoldStatus, MeshGLP};
use std::collections::HashMap;
use std::sync::Arc;

/// Manifold's "no normal channel" marker on export.
const NO_NORMALS: i32 = -1;
const POSITION_CHANNELS: u32 = 3;

#[derive(Clone)]
pub struct Solid {
    manifold: Manifold,
    labels: Arc<LabelTable>,
}

impl std::fmt::Debug for Solid {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Solid").field("triangles", &self.manifold.num_tri()).finish()
    }
}

impl Solid {
    pub fn empty() -> Self {
        Self { manifold: Manifold::empty(), labels: Arc::default() }
    }

    /// Imports raw triangles whose `face_ids` index into `roles`, all owned by one named source.
    pub(crate) fn from_faces(
        operation: &'static str,
        source: &str,
        positions: &[[f64; 3]],
        triangles: &[[u32; 3]],
        face_ids: Vec<u32>,
        roles: &[FaceRole],
    ) -> Result<Self, KernelError> {
        // Reserving the id ourselves (one run covering every triangle) is what lets exported runs
        // point back to this primitive after any number of booleans.
        let original_id = Manifold::reserve_ids(1);
        let tri_verts: Vec<u32> = triangles.iter().flatten().copied().collect();
        let mesh = MeshGLP::<f64, u32> {
            num_prop: POSITION_CHANNELS,
            vert_properties: positions.iter().flatten().copied().collect(),
            run_index: vec![0, tri_verts.len() as u32],
            run_original_id: vec![original_id],
            tri_verts,
            face_id: face_ids,
            ..Default::default()
        };
        let manifold = Manifold::from_mesh_glp(&mesh);
        require_ok(operation, &manifold)?;
        Ok(Self { manifold, labels: Arc::new(LabelTable::for_source(original_id, source, roles)) })
    }

    pub(crate) fn manifold(&self) -> &Manifold {
        &self.manifold
    }

    pub(crate) fn labels(&self) -> &Arc<LabelTable> {
        &self.labels
    }

    /// Reassembles a solid after a transform or boolean; provenance travels inside the mesh itself.
    pub(crate) fn from_parts(manifold: Manifold, labels: Arc<LabelTable>) -> Self {
        Self { manifold, labels }
    }

    pub fn is_empty(&self) -> bool {
        self.manifold.is_empty()
    }

    /// Axis-aligned bounds without measuring anything else; `None` when empty.
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        if self.manifold.is_empty() {
            return None;
        }
        let bounds = self.manifold.bounding_box();
        Some(([bounds.min.x, bounds.min.y, bounds.min.z], [bounds.max.x, bounds.max.y, bounds.max.z]))
    }

    /// Volume alone, cheaper than `facts` (no decomposition into bodies).
    pub fn volume(&self) -> f64 {
        self.manifold.volume()
    }

    pub fn facts(&self) -> SolidFacts {
        SolidFacts::of(&self.manifold)
    }

    /// Converts to the scene format, grouping triangles by their `source.role` face label.
    pub fn to_part(&self, name: &str, material: Material) -> Part {
        let mesh = self.manifold.get_mesh_glp::<f64, u32>(NO_NORMALS);
        let stride = mesh.num_prop as usize;
        let vertex_count = mesh.vert_properties.len() / stride;
        let mut canonical: Vec<u32> = (0..vertex_count as u32).collect();
        for (&from, &to) in mesh.merge_from_vert.iter().zip(&mesh.merge_to_vert) {
            canonical[from as usize] = to;
        }
        let positions = (0..vertex_count)
            .map(|vertex| [0, 1, 2].map(|axis| mesh.vert_properties[vertex * stride + axis]))
            .collect();
        let triangles = mesh
            .tri_verts
            .as_chunks::<3>()
            .0
            .iter()
            .map(|corners| corners.map(|corner| canonical[corner as usize]))
            .collect();
        let (faces, triangle_faces) = self.face_groups(&mesh);
        Part { name: name.to_string(), mesh: TriangleMesh { positions, triangles, triangle_faces }, faces, material }
    }

    fn face_groups(&self, mesh: &MeshGLP<f64, u32>) -> (Vec<FaceGroup>, Vec<u32>) {
        let triangle_count = mesh.tri_verts.len() / 3;
        let mut groups: Vec<FaceGroup> = Vec::new();
        let mut group_of_label: HashMap<String, u32> = HashMap::new();
        let mut triangle_faces = Vec::with_capacity(triangle_count);
        for run in 0..mesh.run_original_id.len() {
            let original_id = mesh.run_original_id[run];
            let first = mesh.run_index[run] as usize / 3;
            let end = mesh.run_index[run + 1] as usize / 3;
            for triangle in first..end {
                let face_id = mesh.face_id.get(triangle).copied().unwrap_or(u32::MAX);
                let (label, smooth) = self.labels.label_of(original_id, face_id);
                let group = *group_of_label.entry(label.clone()).or_insert_with(|| {
                    groups.push(FaceGroup { label, smooth });
                    (groups.len() - 1) as u32
                });
                triangle_faces.push(group);
            }
        }
        (groups, triangle_faces)
    }
}

pub(crate) fn require_ok(operation: &'static str, manifold: &Manifold) -> Result<(), KernelError> {
    match manifold.status() {
        ManifoldStatus::NoError => Ok(()),
        status => Err(KernelError::KernelFailure { operation, status: format!("{status:?}") }),
    }
}
