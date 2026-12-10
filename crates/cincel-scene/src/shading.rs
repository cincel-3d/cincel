//! Shading normals, shared by the renderer and the exporters so both show identical hard and soft edges.
//! A vertex is split wherever its triangles belong to a flat group, to different face groups that
//! meet at an angle, and, for painted parts, wherever its corners carry different texture
//! coordinates or colors. Smooth groups that meet tangentially (a wall and its fillet, the sides of
//! a subdivided body) share one normal, so no false edge shows between them.

use crate::vertex_lists::VertexLists;
use crate::{FaceGroup, TriangleMesh};

/// Render-ready mesh: one normal per vertex, vertices duplicated along hard edges.
#[derive(Debug, Clone, Default)]
pub struct ShadedMesh {
    pub positions: Vec<[f64; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// For each triangle, its face group index (unchanged from the source mesh).
    pub triangle_faces: Vec<u32>,
    /// For each output vertex, one source triangle corner `(triangle, corner)` that uses it, to
    /// read per-corner attributes (texture coordinates, colors) from.
    pub vertex_corners: Vec<(u32, u8)>,
}

/// What, besides its source vertex, keeps an output vertex apart: its face group, for flat groups
/// the plane direction (so coplanar triangles of a flat face share vertices while differently
/// oriented facets split), and the caller's per-corner attribute key.
#[derive(PartialEq, Eq, Clone, Copy)]
struct VertexVariant {
    face: u32,
    flat_direction: Option<[i64; 3]>,
    attributes: u64,
}

/// cos(30°): smooth groups whose normals at a shared vertex are closer than this blend together,
/// matching the renderer's crease angle.
const BLEND_COSINE: f64 = 0.866;

/// Unit-normal components are rounded to this many steps per unit to decide "same plane".
const DIRECTION_QUANTIZATION: f64 = 1e6;

pub fn shade(mesh: &TriangleMesh, faces: &[FaceGroup]) -> ShadedMesh {
    shade_with_corner_keys(mesh, faces, None)
}

/// Like [`shade`], also splitting vertices whose corners have different `corner_keys` (one per
/// triangle corner, such as a hash of the corner's texture coordinates).
pub fn shade_with_corner_keys(
    mesh: &TriangleMesh,
    faces: &[FaceGroup],
    corner_keys: Option<&[[u64; 3]]>,
) -> ShadedMesh {
    // Growing these vectors costs more than filling them, so they start at the usual size: a closed
    // mesh has about half as many vertices as triangles, and hard edges about double them.
    let expected_vertices = mesh.triangles.len();
    let mut output = ShadedMesh {
        positions: Vec::with_capacity(expected_vertices),
        triangles: Vec::with_capacity(mesh.triangles.len()),
        triangle_faces: mesh.triangle_faces.clone(),
        vertex_corners: Vec::with_capacity(expected_vertices),
        ..Default::default()
    };
    let mut accumulated: Vec<[f64; 3]> = Vec::with_capacity(expected_vertices);
    // Each variant's output vertex index; a source vertex has only a handful of variants.
    let mut variants = VertexLists::new(mesh.positions.len(), expected_vertices);
    let blended = blended_faces(mesh, faces);

    for (triangle_index, triangle) in mesh.triangles.iter().enumerate() {
        let face = mesh.triangle_faces.get(triangle_index).copied().unwrap_or(0);
        let is_smooth = faces.get(face as usize).is_some_and(|group| group.smooth);
        let corners = triangle.map(|vertex| mesh.positions[vertex as usize]);
        let weighted_normal = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let flat_direction = (!is_smooth).then(|| quantized_direction(weighted_normal));

        let mut output_triangle = [0u32; 3];
        for (corner, &source_vertex) in triangle.iter().enumerate() {
            let attributes = corner_keys.map_or(0, |keys| keys[triangle_index][corner]);
            let shared_face = if is_smooth { leader_of(&blended, source_vertex, face) } else { face };
            let variant = VertexVariant { face: shared_face, flat_direction, attributes };
            let known = variants.of(source_vertex).find(|(_, (existing, _))| *existing == variant);
            let index = match known.map(|(_, &(_, index))| index) {
                Some(index) => index,
                None => {
                    output.positions.push(mesh.positions[source_vertex as usize]);
                    output.vertex_corners.push((triangle_index as u32, corner as u8));
                    accumulated.push([0.0; 3]);
                    let index = (output.positions.len() - 1) as u32;
                    variants.push(source_vertex, (variant, index));
                    index
                }
            };
            // Area-weighted accumulation: larger triangles dominate the shared normal.
            let sum = &mut accumulated[index as usize];
            for axis in 0..3 {
                sum[axis] += weighted_normal[axis];
            }
            output_triangle[corner] = index;
        }
        output.triangles.push(output_triangle);
    }
    output.normals = accumulated.into_iter().map(normalize).collect();
    output
}

/// The face whose normal `face` shares at `vertex`.
fn leader_of(leaders: &VertexLists<(u32, u32)>, vertex: u32, face: u32) -> u32 {
    leaders.of(vertex).find(|(_, (own, _))| *own == face).map_or(face, |(_, (_, leader))| *leader)
}

/// For each vertex, `(smooth face, the face whose normal it shares)`: the first smooth face (by
/// index) at that vertex whose own normal there is within the blend angle. Empty where fewer than
/// two smooth faces meet.
fn blended_faces(mesh: &TriangleMesh, faces: &[FaceGroup]) -> VertexLists<(u32, u32)> {
    let normal_at = smooth_normals_at_vertices(mesh, faces);
    let mut leaders = VertexLists::new(normal_at.vertex_count(), 0);
    let mut here: Vec<(u32, [f32; 3])> = Vec::new();
    let mut leading: Vec<(u32, [f32; 3])> = Vec::new();
    for vertex in 0..normal_at.vertex_count() as u32 {
        here.clear();
        here.extend(normal_at.of(vertex).map(|(_, (face, normal))| (*face, normalize(*normal))));
        if here.len() < 2 {
            continue;
        }
        here.sort_by_key(|(face, _)| *face);
        leading.clear();
        for &(face, normal) in &here {
            let found = leading.iter().find(|(_, lead)| f64::from(dot(*lead, normal)) > BLEND_COSINE);
            let leader = found.map_or(face, |(leader, _)| *leader);
            if leader == face {
                leading.push((face, normal));
            }
            leaders.push(vertex, (face, leader));
        }
    }
    leaders
}

/// Area-weighted normal sum of each smooth face at each of its vertices.
fn smooth_normals_at_vertices(mesh: &TriangleMesh, faces: &[FaceGroup]) -> VertexLists<(u32, [f64; 3])> {
    // A smooth face's vertex is usually on that face alone.
    let mut normal_at = VertexLists::new(mesh.positions.len(), mesh.positions.len());
    for (triangle_index, triangle) in mesh.triangles.iter().enumerate() {
        let face = mesh.triangle_faces.get(triangle_index).copied().unwrap_or(0);
        if !faces.get(face as usize).is_some_and(|group| group.smooth) {
            continue;
        }
        let corners = triangle.map(|vertex| mesh.positions[vertex as usize]);
        let weighted = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        for &vertex in triangle {
            let known = normal_at.of(vertex).find(|(_, (own, _))| *own == face).map(|(entry, _)| entry);
            let entry = known.unwrap_or_else(|| normal_at.push(vertex, (face, [0.0; 3])));
            let sum = &mut normal_at.get_mut(entry).1;
            (0..3).for_each(|axis| sum[axis] += weighted[axis]);
        }
    }
    normal_at
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn quantized_direction(vector: [f64; 3]) -> [i64; 3] {
    normalize(vector).map(|component| (f64::from(component) * DIRECTION_QUANTIZATION).round() as i64)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalize(vector: [f64; 3]) -> [f32; 3] {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if length == 0.0 {
        return [0.0, 0.0, 1.0];
    }
    vector.map(|component| (component / length) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_triangle_square(smooth: bool) -> (TriangleMesh, Vec<FaceGroup>) {
        let mesh = TriangleMesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            triangle_faces: vec![0, 0],
        };
        (mesh, vec![FaceGroup { label: "top".into(), smooth }])
    }

    #[test]
    fn smooth_group_shares_vertices() {
        let (mesh, faces) = two_triangle_square(true);
        let shaded = shade(&mesh, &faces);
        assert_eq!(shaded.positions.len(), 4);
        assert!(shaded.normals.iter().all(|normal| *normal == [0.0, 0.0, 1.0]));
    }

    #[test]
    fn flat_coplanar_group_shares_vertices() {
        let (mesh, faces) = two_triangle_square(false);
        assert_eq!(shade(&mesh, &faces).positions.len(), 4);
    }

    #[test]
    fn different_corner_keys_split_a_shared_vertex() {
        let (mesh, faces) = two_triangle_square(true);
        let keys = [[0, 0, 0], [0, 1, 0]];
        let shaded = shade_with_corner_keys(&mesh, &faces, Some(&keys));
        assert_eq!(shaded.positions.len(), 5);
        assert_eq!(shaded.vertex_corners.len(), 5);
    }

    #[test]
    fn tangent_smooth_groups_share_a_normal_but_folded_ones_split() {
        let mesh = TriangleMesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [2.0, 0.0, 0.1],
                [2.0, 1.0, 0.1],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]],
            triangle_faces: vec![0, 0, 1, 1],
        };
        let faces = vec![FaceGroup { label: "a".into(), smooth: true }, FaceGroup { label: "b".into(), smooth: true }];
        assert_eq!(shade(&mesh, &faces).positions.len(), 6, "a 6° bend blends");
        let mut folded = mesh.clone();
        folded.positions[4][2] = 1.0;
        folded.positions[5][2] = 1.0;
        assert_eq!(shade(&folded, &faces).positions.len(), 8, "a 45° fold stays a hard edge");
    }

    #[test]
    fn flat_group_splits_at_a_fold() {
        let (mut mesh, faces) = two_triangle_square(false);
        mesh.positions[3][2] = 1.0;
        assert_eq!(shade(&mesh, &faces).positions.len(), 6);
    }
}
