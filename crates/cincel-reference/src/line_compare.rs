//! Lines inside the silhouette: does the model have the seams, folds and part borders the art
//! draws, and no edges the art does not? A box where the art shows a bevelled panel matches in
//! outline but not in lines.

use crate::canvas::WorkingCanvas;
use crate::components::label;
use crate::distance::distance_to;
use crate::grid::Grid;
use crate::mask::Mask;
use crate::ruler::number;
use crate::sheet::ReferenceView;
use crate::thin::{line_length, thinned};
use crate::zones::range_name;

/// Model lines this close to the model's outside (canvas pixels) are its outer contour.
const CONTOUR_MARGIN_PX: f64 = 2.0;
/// Unmatched lines shorter than this share of the art's long side are noise.
const MIN_REPORTED_LENGTH_FRACTION: f64 = 0.05;

pub struct LineComparison {
    /// Share of the art's lines that the model also has, and of the model's lines the art has.
    pub art_matched: f64,
    pub model_matched: f64,
    /// Longest stretch of art lines the model lacks, and of model lines the art lacks.
    pub missing: Option<(String, f64)>,
    pub extra: Option<(String, f64)>,
    /// One-pixel lines on the canvas, aligned with the model: matched, art-only and model-only.
    pub matched_lines: Mask,
    pub missing_lines: Mask,
    pub extra_lines: Mask,
}

pub fn compare_lines(
    canvas: &WorkingCanvas,
    reference_view: &ReferenceView,
    model: &Mask,
    model_lines: &Mask,
    tolerance_px: f64,
) -> Option<LineComparison> {
    let art_lines = thinned(&placed_art_lines(canvas, reference_view));
    let model_inner = thinned(&inner_lines(model, model_lines));
    if art_lines.count() == 0 && model_inner.count() == 0 {
        return None;
    }
    let (to_model, to_art) = (distance_to(&model_inner), distance_to(&art_lines));
    let art_long_side = canvas.region.width().max(canvas.region.height()) as f64;
    let min_length_px = (art_long_side * MIN_REPORTED_LENGTH_FRACTION) as usize;
    let missing_lines = unmatched(&art_lines, &to_model, tolerance_px);
    let extra_lines = unmatched(&model_inner, &to_art, tolerance_px);
    Some(LineComparison {
        art_matched: share_of(&art_lines, &missing_lines),
        model_matched: share_of(&model_inner, &extra_lines),
        missing: longest(canvas, reference_view, &missing_lines, min_length_px),
        extra: longest(canvas, reference_view, &extra_lines, min_length_px),
        matched_lines: art_lines.combine(&missing_lines, |line, missing| line && !missing),
        missing_lines,
        extra_lines,
    })
}

impl LineComparison {
    pub fn line(&self, units: &str) -> String {
        let mut text = format!(
            "  lines: {:.0}% of art lines in model | {:.0}% of model lines in art",
            self.art_matched * 100.0,
            self.model_matched * 100.0
        );
        if let Some((cells, length)) = &self.missing {
            text.push_str(&format!(" | missing {cells} {}{units}", number(*length)));
        }
        if let Some((cells, length)) = &self.extra {
            text.push_str(&format!(" | extra {cells} {}{units}", number(*length)));
        }
        text
    }
}

fn placed_art_lines(canvas: &WorkingCanvas, reference_view: &ReferenceView) -> Mask {
    let factor = canvas.region.width() as f64 / reference_view.mask.width as f64;
    let mut placed = Mask::new(canvas.side, canvas.side);
    placed.paste(
        &reference_view.regions.lines.resample_any(factor),
        [canvas.region.left as i64, canvas.region.top as i64],
    );
    placed
}

/// Model lines without the outer contour.
fn inner_lines(model: &Mask, model_lines: &Mask) -> Mask {
    let to_outside = distance_to(&model.combine(model, |inside, _| !inside));
    Mask::from_fn(model.width, model.height, |column, row| {
        model_lines.get(column, row) && to_outside[row * model.width + column] > CONTOUR_MARGIN_PX
    })
}

/// Line pixels farther than `tolerance` from the other drawing's lines.
fn unmatched(lines: &Mask, distances: &[f64], tolerance: f64) -> Mask {
    Mask::from_fn(lines.width, lines.height, |column, row| {
        lines.get(column, row) && distances[row * lines.width + column] > tolerance
    })
}

fn share_of(lines: &Mask, unmatched: &Mask) -> f64 {
    let total = lines.count();
    if total == 0 {
        return 1.0;
    }
    1.0 - unmatched.count() as f64 / total as f64
}

/// Cells and length (model units) of the longest connected stretch of unmatched line.
fn longest(
    canvas: &WorkingCanvas,
    reference_view: &ReferenceView,
    unmatched: &Mask,
    min_length_px: usize,
) -> Option<(String, f64)> {
    let (labels, components) = label(unmatched);
    let (longest, length_px) = components
        .into_iter()
        .map(|component| {
            let length = line_length(&labels, unmatched.width, component.label);
            (component, length)
        })
        .max_by(|first, second| first.1.total_cmp(&second.1))?;
    if length_px < min_length_px.max(1) as f64 {
        return None;
    }
    let grid: &Grid = &reference_view.grid;
    Some((range_name(canvas, grid, &longest.bounds), length_px / canvas.pixels_per_unit))
}
