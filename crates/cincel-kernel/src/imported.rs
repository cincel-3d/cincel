//! Solids from triangles made elsewhere (exact B-rep tessellations, implicit surfaces), with each
//! triangle's face name carried in, so booleans and reports treat them like native primitives.

use crate::error::KernelError;
use crate::labels::{FaceRole, LabelTable};
use crate::solid::{Solid, require_ok};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::MeshGLP;
use std::sync::Arc;

const POSITION_CHANNELS: u32 = 3;

/// A face name for a group of imported triangles.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedFace {
    pub source: String,
    pub role: FaceRole,
}

impl Solid {
    /// A closed, consistently wound mesh; `triangle_faces[i]` indexes `faces` for triangle `i`.
    pub fn from_labeled_mesh(
        operation: &'static str,
        positions: &[[f64; 3]],
        triangles: &[[u32; 3]],
        triangle_faces: &[u32],
        faces: &[ImportedFace],
    ) -> Result<Self, KernelError> {
        if triangle_faces.len() != triangles.len() || triangle_faces.iter().any(|&face| face as usize >= faces.len()) {
            return Err(KernelError::InvalidParameter {
                operation,
                parameter: "triangle faces",
                value: format!("{} for {} triangles and {} faces", triangle_faces.len(), triangles.len(), faces.len()),
                expected: "one valid face index per triangle",
            });
        }
        // Manifold keeps one original id per run, so triangles are grouped by source: each source
        // gets its own id and its roles are numbered within it.
        let mut sources: Vec<&str> = Vec::new();
        let mut source_of_face = Vec::with_capacity(faces.len());
        let mut role_index = Vec::with_capacity(faces.len());
        let mut roles_by_source: Vec<Vec<FaceRole>> = Vec::new();
        for face in faces {
            let source = match sources.iter().position(|known| *known == face.source) {
                Some(index) => index,
                None => {
                    sources.push(&face.source);
                    roles_by_source.push(Vec::new());
                    sources.len() - 1
                }
            };
            source_of_face.push(source);
            role_index.push(roles_by_source[source].len() as u32);
            roles_by_source[source].push(face.role.clone());
        }
        let first_id = Manifold::reserve_ids(sources.len() as u32);
        let mut order: Vec<usize> = (0..triangles.len()).collect();
        order.sort_by_key(|&triangle| source_of_face[triangle_faces[triangle] as usize]);
        let mut tri_verts = Vec::with_capacity(triangles.len() * 3);
        let mut face_id = Vec::with_capacity(triangles.len());
        let mut run_index = vec![0];
        let mut run_original_id = Vec::new();
        let mut current: Option<usize> = None;
        for triangle in order {
            let face = triangle_faces[triangle] as usize;
            let source = source_of_face[face];
            if current != Some(source) {
                if current.is_some() {
                    run_index.push(tri_verts.len() as u32);
                }
                run_original_id.push(first_id + source as u32);
                current = Some(source);
            }
            tri_verts.extend_from_slice(&triangles[triangle]);
            face_id.push(role_index[face]);
        }
        run_index.push(tri_verts.len() as u32);
        let mesh = MeshGLP::<f64, u32> {
            num_prop: POSITION_CHANNELS,
            vert_properties: positions.iter().flatten().copied().collect(),
            run_index,
            run_original_id,
            tri_verts,
            face_id,
            ..Default::default()
        };
        let manifold = Manifold::from_mesh_glp(&mesh);
        require_ok(operation, &manifold)?;
        let labels = roles_by_source.iter().enumerate().fold(LabelTable::default(), |labels, (source, roles)| {
            labels.merged(&LabelTable::for_source(first_id + source as u32, sources[source], roles))
        });
        Ok(Solid::from_parts(manifold, Arc::new(labels)))
    }
}
