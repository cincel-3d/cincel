//! Turns one scene part into glTF-ready vertex arrays: shaded normals with the renderer's hard and soft
//! edges, glTF axes in meters, triangles grouped by face so each face group is one index range, and
//! the part's paint (texture coordinates, vertex colors) with vertices split wherever it changes.

use crate::color::linear_base_color;
use crate::gltf_axes::{scene_direction_to_gltf, scene_point_to_gltf};
use cincel_scene::{Part, PartPaint, shade_with_corner_keys};

/// Vertex and index data of one glTF primitive.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PrimitiveGeometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// Texture coordinates with v pointing down (glTF), one per vertex; empty when unpainted.
    pub texture_coordinates: Vec<[f32; 2]>,
    /// Linear RGBA, one per vertex; empty when the part has no vertex colors.
    pub colors: Vec<[f32; 4]>,
    /// Contiguous triangle ranges, one per face group that owns triangles, in face-group order.
    pub face_spans: Vec<FaceSpan>,
}

/// The triangles `first_triangle..first_triangle + triangle_count` of a primitive belong to face `label`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FaceSpan {
    pub label: String,
    pub first_triangle: usize,
    pub triangle_count: usize,
}

/// Builds the primitive of `part`; the part and its paint must already be validated.
pub(crate) fn primitive_geometry(part: &Part, paint: Option<&PartPaint>, meters_per_unit: f64) -> PrimitiveGeometry {
    let keys = paint.map(corner_keys).filter(|keys| !keys.is_empty());
    let shaded = shade_with_corner_keys(&part.mesh, &part.faces, keys.as_deref());
    let mut triangle_order: Vec<usize> = (0..shaded.triangles.len()).collect();
    // Stable sort keeps the kernel's order inside each face, so only face boundaries move.
    triangle_order.sort_by_key(|&triangle| shaded.triangle_faces.get(triangle).copied().unwrap_or_default());

    let triangles = triangle_order.iter().map(|&triangle| shaded.triangles[triangle]).collect();
    let (texture_coordinates, colors) = match paint {
        Some(paint) => (
            gather(&paint.corner_uvs, &shaded.vertex_corners, |[u, v]| [u, 1.0 - v]),
            gather(&paint.corner_colors, &shaded.vertex_corners, linear_base_color),
        ),
        None => (Vec::new(), Vec::new()),
    };
    let sorted_faces: Vec<u32> =
        triangle_order.iter().filter_map(|&triangle| shaded.triangle_faces.get(triangle).copied()).collect();
    PrimitiveGeometry {
        positions: shaded.positions.iter().map(|&point| scene_point_to_gltf(point, meters_per_unit)).collect(),
        normals: shaded.normals.iter().map(|&normal| scene_direction_to_gltf(normal)).collect(),
        triangles,
        texture_coordinates,
        colors,
        face_spans: face_spans(&sorted_faces, part),
    }
}

/// One value per shaded vertex, read from the corner it came from; empty when `values` is.
fn gather<const N: usize>(
    values: &[[[f32; N]; 3]],
    corners: &[(u32, u8)],
    convert: impl Fn([f32; N]) -> [f32; N],
) -> Vec<[f32; N]> {
    if values.is_empty() {
        return Vec::new();
    }
    corners.iter().map(|&(triangle, corner)| convert(values[triangle as usize][corner as usize])).collect()
}

/// A key per corner that differs wherever texture coordinates or colors do, so such corners never
/// share a vertex; empty when the paint has neither.
fn corner_keys(paint: &PartPaint) -> Vec<[u64; 3]> {
    let count = paint.corner_uvs.len().max(paint.corner_colors.len());
    (0..count)
        .map(|triangle| {
            std::array::from_fn(|corner| {
                let mut hasher = std::hash::DefaultHasher::new();
                if let Some(uvs) = paint.corner_uvs.get(triangle) {
                    std::hash::Hash::hash(&uvs[corner].map(f32::to_bits), &mut hasher);
                }
                if let Some(colors) = paint.corner_colors.get(triangle) {
                    std::hash::Hash::hash(&colors[corner].map(f32::to_bits), &mut hasher);
                }
                std::hash::Hasher::finish(&hasher)
            })
        })
        .collect()
}

/// Collapses a face-sorted list of per-triangle face indices into labeled ranges.
fn face_spans(sorted_faces: &[u32], part: &Part) -> Vec<FaceSpan> {
    let mut first_triangle = 0;
    sorted_faces
        .chunk_by(|left, right| left == right)
        .map(|run| {
            let span = FaceSpan {
                label: part.faces[run[0] as usize].label.clone(),
                first_triangle,
                triangle_count: run.len(),
            };
            first_triangle += run.len();
            span
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cincel_scene::{FaceGroup, Material, TriangleMesh};

    const METERS_PER_MILLIMETER: f64 = 0.001;

    /// A unit square folded along its diagonal, with the two halves in interleaved face order.
    fn folded_square() -> Part {
        Part {
            name: "fold".into(),
            mesh: TriangleMesh {
                positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0]],
                triangles: vec![[0, 2, 3], [0, 1, 2]],
                triangle_faces: vec![1, 0],
            },
            faces: vec![
                FaceGroup { label: "floor".into(), smooth: false },
                FaceGroup { label: "ramp".into(), smooth: false },
            ],
            material: Material::default(),
        }
    }

    #[test]
    fn triangles_are_grouped_by_face() {
        let geometry = primitive_geometry(&folded_square(), None, METERS_PER_MILLIMETER);
        let labels: Vec<&str> = geometry.face_spans.iter().map(|span| span.label.as_str()).collect();
        assert_eq!(labels, ["floor", "ramp"]);
        assert_eq!(geometry.face_spans[1].first_triangle, 1);
    }

    #[test]
    fn hard_fold_splits_vertices() {
        let geometry = primitive_geometry(&folded_square(), None, METERS_PER_MILLIMETER);
        assert_eq!(geometry.positions.len(), 6);
        assert_eq!(geometry.normals.len(), 6);
    }

    #[test]
    fn mesh_without_face_list_has_no_spans() {
        let mut part = folded_square();
        part.mesh.triangle_faces.clear();
        assert!(primitive_geometry(&part, None, METERS_PER_MILLIMETER).face_spans.is_empty());
    }
}
