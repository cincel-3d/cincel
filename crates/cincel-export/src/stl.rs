//! Binary STL export for 3D printing: all parts merged into one facet list, in scene units and Z up
//! (the convention slicers expect), with each facet normal computed from the triangle's winding.

use crate::ExportError;
use crate::validation::validate_geometry;
use cincel_scene::{Scene, Units};

const HEADER_LENGTH: usize = 80;
const TRIANGLE_COUNT_LENGTH: usize = 4;
/// Normal and three corners as 12 f32 values, then the 2-byte attribute field.
const FACET_LENGTH: usize = 50;
/// Most readers ignore the attribute field; zero is the standard value.
const ATTRIBUTE_BYTE_COUNT: u16 = 0;
/// Readers detect ASCII STL by a leading "solid", so the header starts with "Cincel"; spaces keep it printable.
const HEADER_PADDING: u8 = b' ';
/// Zero-area triangles have no direction; a zero normal tells slicers to recompute it.
const DEGENERATE_FACET_NORMAL: [f32; 3] = [0.0; 3];

/// Writes every part of `scene` into one binary STL. Fails before writing anything if the scene is malformed.
pub fn write_stl(scene: &Scene) -> Result<Vec<u8>, ExportError> {
    validate_geometry(scene)?;
    let triangle_count: usize = scene.parts.iter().map(|part| part.mesh.triangles.len()).sum();
    let triangle_count_field = u32::try_from(triangle_count).map_err(|_| ExportError::OutputTooLarge {
        format: "STL",
        quantity: "triangle count",
        value: triangle_count,
    })?;

    let mut stl = Vec::with_capacity(HEADER_LENGTH + TRIANGLE_COUNT_LENGTH + FACET_LENGTH * triangle_count);
    stl.extend_from_slice(&header(scene.units));
    stl.extend_from_slice(&triangle_count_field.to_le_bytes());
    for part in &scene.parts {
        for triangle in &part.mesh.triangles {
            append_facet(&mut stl, triangle.map(|vertex| part.mesh.positions[vertex as usize]));
        }
    }
    Ok(stl)
}

/// STL has no unit field, so the unit is recorded in the free-text header for people and tools to read.
fn header(units: Units) -> [u8; HEADER_LENGTH] {
    let text = format!("Cincel {} binary STL, units: {}, Z up", crate::CINCEL_VERSION, units.symbol());
    let mut header = [HEADER_PADDING; HEADER_LENGTH];
    let length = text.len().min(HEADER_LENGTH);
    header[..length].copy_from_slice(&text.as_bytes()[..length]);
    header
}

fn append_facet(stl: &mut Vec<u8>, corners: [[f64; 3]; 3]) {
    for component in facet_normal(corners) {
        stl.extend_from_slice(&component.to_le_bytes());
    }
    for component in corners.iter().flatten() {
        stl.extend_from_slice(&(*component as f32).to_le_bytes());
    }
    stl.extend_from_slice(&ATTRIBUTE_BYTE_COUNT.to_le_bytes());
}

/// Unit normal on the side from which the corners appear counter-clockwise, computed in f64.
fn facet_normal(corners: [[f64; 3]; 3]) -> [f32; 3] {
    let [first, second, third] = corners;
    let edge_a = [second[0] - first[0], second[1] - first[1], second[2] - first[2]];
    let edge_b = [third[0] - first[0], third[1] - first[1], third[2] - first[2]];
    let normal = [
        edge_a[1] * edge_b[2] - edge_a[2] * edge_b[1],
        edge_a[2] * edge_b[0] - edge_a[0] * edge_b[2],
        edge_a[0] * edge_b[1] - edge_a[1] * edge_b[0],
    ];
    let length = normal.iter().map(|component| component * component).sum::<f64>().sqrt();
    if length == 0.0 {
        return DEGENERATE_FACET_NORMAL;
    }
    normal.map(|component| (component / length) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_clockwise_floor_triangle_faces_up() {
        let normal = facet_normal([[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]]);
        assert_eq!(normal, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn degenerate_triangle_has_zero_normal() {
        let normal = facet_normal([[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [2.0, 2.0, 2.0]]);
        assert_eq!(normal, DEGENERATE_FACET_NORMAL);
    }

    #[test]
    fn header_names_the_unit_and_never_looks_ascii() {
        let header = header(Units::Inch);
        let text = String::from_utf8_lossy(&header);
        assert!(text.starts_with("Cincel "));
        assert!(text.contains("units: in"));
    }
}
