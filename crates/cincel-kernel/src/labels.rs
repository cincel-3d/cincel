//! Face provenance: which source (named primitive) and which role (`top`, `wall`…) each triangle has.
//! Manifold keeps an original-mesh id per run and a face id per triangle through booleans; this table
//! turns those numbers back into names.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceRole {
    pub role: String,
    /// Curved faces (walls, spheres) are shaded smooth; planar faces keep hard edges.
    pub smooth: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LabelTable {
    /// Role of each (original mesh id, face id) pair.
    roles: HashMap<(u32, u32), FaceRole>,
    /// Name of the primitive each original mesh id came from.
    sources: HashMap<u32, String>,
}

impl LabelTable {
    pub(crate) fn for_source(original_id: u32, source: &str, roles: &[FaceRole]) -> Self {
        let mut table = Self::default();
        table.sources.insert(original_id, source.to_string());
        for (face_id, role) in roles.iter().enumerate() {
            table.roles.insert((original_id, face_id as u32), role.clone());
        }
        table
    }

    pub(crate) fn merged(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        merged.roles.extend(other.roles.iter().map(|(key, role)| (*key, role.clone())));
        merged.sources.extend(other.sources.iter().map(|(key, name)| (*key, name.clone())));
        merged
    }

    /// The longest known source that `text` (`source.role`) starts with: sources may contain dots.
    pub(crate) fn source_named_by(&self, text: &str) -> Option<&str> {
        self.sources
            .values()
            .filter(|source| text.strip_prefix(source.as_str()).is_some_and(|rest| rest.starts_with('.')))
            .max_by_key(|source| source.len())
            .map(String::as_str)
    }

    /// `source.role`, or a generic fallback for faces created by the kernel itself.
    pub fn label_of(&self, original_id: u32, face_id: u32) -> (String, bool) {
        let source = self.sources.get(&original_id).map(String::as_str).unwrap_or("?");
        match self.roles.get(&(original_id, face_id)) {
            Some(role) => (format!("{source}.{}", role.role), role.smooth),
            None => (format!("{source}.face{face_id}"), false),
        }
    }
}
