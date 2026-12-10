//! Lower levels of detail of an export-ready primitive, by meshoptimizer's quadric simplification
//! (ported to Rust in `cincel-simplify`).
//! It runs on the split vertices the engine will receive, so texture and color seams, hard edges and
//! face-group borders stay put (meshoptimizer only collapses along a seam, never across it) and every
//! kept vertex keeps its exact normal, texture coordinate and color: all levels share one material.

use crate::part_primitive::PrimitiveGeometry;
use crate::primitive_subset::subset;

/// Levels beyond the full mesh; past four the savings no longer pay for the extra nodes.
pub(crate) const MAX_LEVELS: usize = 4;
/// Largest shape error a level may have, as a share of the part's size: past it the level keeps
/// more triangles than asked rather than lose its silhouette.
const MAX_RELATIVE_ERROR: f32 = 0.02;
/// A level must drop at least this share of the previous level's triangles to be worth a switch.
const MIN_SAVING: f32 = 0.2;
/// How much a turned normal, a moved texture coordinate or a changed color weighs against moving
/// the surface (positions count 1 per mesh size).
const NORMAL_WEIGHT: f32 = 0.5;
const TEXTURE_WEIGHT: f32 = 1.0;
const COLOR_WEIGHT: f32 = 0.5;
/// Screen height the switch distances are tuned for, and the error a switch may show on it.
const REFERENCE_SCREEN_PIXELS: f32 = 1080.0;
const ALLOWED_PIXEL_ERROR: f32 = 1.0;

/// One simplified level and its shape error, as a share of the part's size.
pub(crate) struct Level {
    pub geometry: PrimitiveGeometry,
    pub error: f32,
}

/// Fails unless `ratios` are shares in (0, 1), each smaller than the last, at most [`MAX_LEVELS`].
pub(crate) fn validate_ratios(ratios: &[f32]) -> Result<(), crate::ExportError> {
    let is_decreasing = ratios.windows(2).all(|pair| pair[1] < pair[0]);
    let is_inside = ratios.iter().all(|ratio| *ratio > 0.0 && *ratio < 1.0);
    if ratios.len() > MAX_LEVELS || !is_decreasing || !is_inside {
        return Err(crate::ExportError::InvalidLevelsOfDetail { ratios: ratios.to_vec() });
    }
    Ok(())
}

/// The levels for `ratios` of the full mesh's triangles, each simplified from the full mesh;
/// a level that saves too little over the one before (a box cannot lose triangles) is left out.
pub(crate) fn levels(full: &PrimitiveGeometry, ratios: &[f32]) -> Vec<Level> {
    let mut kept: Vec<Level> = Vec::new();
    let mut previous_count = full.triangles.len();
    for &ratio in ratios {
        let level = simplified(full, ratio);
        if level.geometry.triangles.len() as f32 > previous_count as f32 * (1.0 - MIN_SAVING) {
            continue;
        }
        previous_count = level.geometry.triangles.len();
        kept.push(level);
    }
    kept
}

/// `MSFT_screencoverage` for the full mesh and `levels`: each level takes over once the one before
/// would err by under a pixel, read as the share of the screen the part covers. The last is 0 so
/// the part never vanishes.
pub(crate) fn screen_coverage(levels: &[Level]) -> Vec<f32> {
    let mut coverage = Vec::with_capacity(levels.len() + 1);
    let mut previous = 1.0f32;
    for level in levels {
        let largest_pixels = ALLOWED_PIXEL_ERROR / level.error.max(f32::EPSILON);
        let share = (largest_pixels / REFERENCE_SCREEN_PIXELS).powi(2).min(previous);
        coverage.push(share);
        previous = share;
    }
    coverage.push(0.0);
    coverage
}

fn simplified(geometry: &PrimitiveGeometry, ratio: f32) -> Level {
    let indices: Vec<u32> = geometry.triangles.iter().flatten().copied().collect();
    let target = ((geometry.triangles.len() as f32 * ratio).round() as usize).max(1) * 3;
    let (attributes, weights) = attributes_of(geometry);
    let kept =
        cincel_simplify::simplify(&indices, &geometry.positions, &attributes, &weights, target, MAX_RELATIVE_ERROR);
    Level { geometry: subset(geometry, &kept.indices), error: kept.error }
}

/// Normals, texture coordinates and colors side by side per vertex, with their weights.
fn attributes_of(geometry: &PrimitiveGeometry) -> (Vec<f32>, Vec<f32>) {
    let mut weights = vec![NORMAL_WEIGHT; 3];
    if !geometry.texture_coordinates.is_empty() {
        weights.extend([TEXTURE_WEIGHT; 2]);
    }
    if !geometry.colors.is_empty() {
        weights.extend([COLOR_WEIGHT; 4]);
    }
    let mut attributes = Vec::with_capacity(geometry.positions.len() * weights.len());
    for vertex in 0..geometry.positions.len() {
        attributes.extend(geometry.normals[vertex]);
        if let Some(uv) = geometry.texture_coordinates.get(vertex) {
            attributes.extend(uv);
        }
        if let Some(color) = geometry.colors.get(vertex) {
            attributes.extend(color);
        }
    }
    (attributes, weights)
}
