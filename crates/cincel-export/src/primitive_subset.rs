//! A primitive cut down to some of its triangles (a simplified level, a chunk under an engine's
//! triangle limit), keeping only the vertices those triangles use and their face ranges.

use crate::part_primitive::{FaceSpan, PrimitiveGeometry};

/// `kept` (flat corner indices) regrouped by face over only the vertices still used. A triangle takes the face
/// of its first vertex: groups that share soft-edge vertices may trade a few border triangles, which
/// only blurs where a label's range ends.
pub(crate) fn subset(geometry: &PrimitiveGeometry, kept: &[u32]) -> PrimitiveGeometry {
    let mut vertex_span = vec![0usize; geometry.positions.len()];
    for (span_index, span) in geometry.face_spans.iter().enumerate() {
        for triangle in &geometry.triangles[span.first_triangle..span.first_triangle + span.triangle_count] {
            triangle.iter().for_each(|&vertex| vertex_span[vertex as usize] = span_index);
        }
    }
    let mut triangles: Vec<[u32; 3]> = kept.as_chunks::<3>().0.to_vec();
    triangles.sort_by_key(|triangle| vertex_span[triangle[0] as usize]);
    let face_spans = spans(&triangles, |triangle| vertex_span[triangle[0] as usize], &geometry.face_spans);
    let mut new_index = vec![u32::MAX; geometry.positions.len()];
    let mut used = Vec::new();
    for vertex in triangles.iter_mut().flatten() {
        if new_index[*vertex as usize] == u32::MAX {
            new_index[*vertex as usize] = used.len() as u32;
            used.push(*vertex as usize);
        }
        *vertex = new_index[*vertex as usize];
    }
    PrimitiveGeometry {
        positions: pick(&geometry.positions, &used),
        normals: pick(&geometry.normals, &used),
        texture_coordinates: pick(&geometry.texture_coordinates, &used),
        colors: pick(&geometry.colors, &used),
        triangles,
        face_spans,
    }
}

fn pick<const N: usize>(values: &[[f32; N]], used: &[usize]) -> Vec<[f32; N]> {
    if values.is_empty() { Vec::new() } else { used.iter().map(|&vertex| values[vertex]).collect() }
}

/// Contiguous runs of triangles from the same face span, relabeled for the new triangle order.
fn spans(triangles: &[[u32; 3]], span_of: impl Fn(&[u32; 3]) -> usize, original: &[FaceSpan]) -> Vec<FaceSpan> {
    if original.is_empty() {
        return Vec::new();
    }
    let mut result: Vec<FaceSpan> = Vec::new();
    for (index, triangle) in triangles.iter().enumerate() {
        let label = &original[span_of(triangle)].label;
        match result.last_mut() {
            Some(span) if &span.label == label => span.triangle_count += 1,
            _ => result.push(FaceSpan { label: label.clone(), first_triangle: index, triangle_count: 1 }),
        }
    }
    result
}
