//! Grades one answer against the reference: validity by the independent checker, volume IoU on
//! voxel grids, symmetric Chamfer distance, part-by-part IoU, and the measured facts the task's
//! checks compare.
//! Placement counts: answers are compared where they stand, never re-aligned.

mod chamfer;
mod parts;
mod voxel;

use crate::check::inspect;
use crate::mesh::{TriMesh, read_parts};
use std::path::Path;

/// Grid sizes (cells across the longest side): 64 as in T2C-Bench, and a finer 128.
const GRIDS: [usize; 2] = [64, 128];
/// Parts are paired on the finer grid: small parts need its resolution.
const PART_GRID: usize = 128;

fn merged(parts: &[(String, TriMesh)]) -> TriMesh {
    let mut mesh = TriMesh::default();
    parts.iter().for_each(|(_, part)| mesh.append(part));
    mesh
}

fn facts(mesh: &TriMesh) -> serde_json::Value {
    let report = inspect(mesh);
    let (size, centre) = match mesh.bounds() {
        Some((low, high)) => (
            (0..3).map(|axis| high[axis] - low[axis]).collect::<Vec<_>>(),
            (0..3).map(|axis| (high[axis] + low[axis]) / 2.0).collect::<Vec<_>>(),
        ),
        None => (vec![0.0; 3], vec![0.0; 3]),
    };
    serde_json::json!({
        "valid": report.is_valid_solid(),
        "closed": report.is_closed(),
        "touching_edges": report.touching_edges,
        "triangles": report.triangles,
        "open_edges": report.open_edges,
        "bad_edges": report.bad_edges,
        "volume": report.volume,
        "bodies": report.bodies,
        "holes": report.genus,
        "size": size,
        "center": centre,
    })
}

pub fn grade(reference: &Path, candidate: &Path) -> Result<serde_json::Value, String> {
    let (expected_parts, answer_parts) = (read_parts(reference)?, read_parts(candidate)?);
    let (expected, answer) = (merged(&expected_parts), merged(&answer_parts));
    let (Some((low_a, high_a)), Some((low_b, high_b))) = (expected.bounds(), answer.bounds()) else {
        return Ok(
            serde_json::json!({ "reference": facts(&expected), "answer": facts(&answer), "iou": {}, "chamfer": null }),
        );
    };
    let low: [f64; 3] = std::array::from_fn(|axis| low_a[axis].min(low_b[axis]));
    let high: [f64; 3] = std::array::from_fn(|axis| high_a[axis].max(high_b[axis]));
    let iou: serde_json::Map<String, serde_json::Value> = GRIDS
        .iter()
        .map(|&cells| (cells.to_string(), voxel::iou(&expected, &answer, &voxel::Grid::over(low, high, cells)).into()))
        .collect();
    let diagonal = (0..3).map(|axis| (high_a[axis] - low_a[axis]).powi(2)).sum::<f64>().sqrt();
    let (samples_a, samples_b) =
        (chamfer::sample(&expected, chamfer::SAMPLES), chamfer::sample(&answer, chamfer::SAMPLES));
    let distance = chamfer::chamfer(&samples_a, &samples_b);
    Ok(serde_json::json!({
        "reference": facts(&expected),
        "answer": facts(&answer),
        "iou": iou,
        "parts": parts::match_parts(&expected_parts, &answer_parts, &voxel::Grid::over(low, high, PART_GRID)),
        // Relative to the reference's bounding-box diagonal, so tasks of any size compare.
        "chamfer": distance / diagonal,
    }))
}
