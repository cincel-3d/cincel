//! The lines drawn inside a silhouette: borders between painted regions and dark ink strokes
//! (panel seams, folds) that do not split a region. The outer contour is left out; the silhouette
//! comparison already covers it.

use crate::distance::distance_to;
use crate::mask::Mask;

/// An ink stroke is at most this share of the brightness around it…
const STROKE_BRIGHTNESS_RATIO: f64 = 0.75;
/// …and at least this much darker (0–255 luma), so noise in near-black paint is not a stroke.
const STROKE_MIN_DARKER_BY: f64 = 20.0;
/// "Around" is the solid paint within this many pixels: local, so gradients and dark faces work.
const SURROUNDING_RADIUS_PX: usize = 4;
/// Lines this close to the silhouette's edge (in pixels) belong to the outer contour.
const CONTOUR_MARGIN_PX: f64 = 3.0;

/// `kept[i]` is nonzero when pixel `i` belongs to a solid region (0 = thin leftover, later
/// absorbed); `labels[i]` is its final region.
pub fn drawn_lines(rgba: &[u8], silhouette: &Mask, kept: &[u32], labels: &[u32]) -> Mask {
    let (width, height) = (silhouette.width, silhouette.height);
    let luma = |index: usize| {
        0.2126 * f64::from(rgba[index * 4])
            + 0.7152 * f64::from(rgba[index * 4 + 1])
            + 0.0722 * f64::from(rgba[index * 4 + 2])
    };
    let near_contour = near_contour(silhouette);
    Mask::from_fn(width, height, |column, row| {
        let index = row * width + column;
        if labels[index] == 0 || near_contour[index] {
            return false;
        }
        let is_region_border = [(column + 1 < width).then(|| index + 1), (row + 1 < height).then(|| index + width)]
            .into_iter()
            .flatten()
            .any(|neighbour| labels[neighbour] != 0 && labels[neighbour] != labels[index]);
        is_region_border
            || (kept[index] == 0 && is_stroke(luma(index), surrounding_luma(kept, width, column, row, &luma)))
    })
}

fn is_stroke(luma: f64, surrounding: Option<f64>) -> bool {
    surrounding.is_some_and(|around| luma < around * STROKE_BRIGHTNESS_RATIO && luma < around - STROKE_MIN_DARKER_BY)
}

/// Mean luma of the solid pixels near (`column`, `row`); strokes and thin bands are left out so
/// they do not darken what they are compared with.
fn surrounding_luma(
    kept: &[u32],
    width: usize,
    column: usize,
    row: usize,
    luma: &impl Fn(usize) -> f64,
) -> Option<f64> {
    let height = kept.len() / width;
    let rows = row.saturating_sub(SURROUNDING_RADIUS_PX)..(row + SURROUNDING_RADIUS_PX + 1).min(height);
    let (mut sum, mut pixels) = (0.0, 0usize);
    for y in rows {
        let columns = column.saturating_sub(SURROUNDING_RADIUS_PX)..(column + SURROUNDING_RADIUS_PX + 1).min(width);
        for index in columns.map(|x| y * width + x).filter(|&index| kept[index] != 0) {
            sum += luma(index);
            pixels += 1;
        }
    }
    (pixels > 0).then(|| sum / pixels as f64)
}

/// Pixels within `CONTOUR_MARGIN_PX` of the outside (the crop's border counts as outside).
fn near_contour(silhouette: &Mask) -> Vec<bool> {
    let (width, height) = (silhouette.width, silhouette.height);
    let outside = Mask::from_fn(width, height, |column, row| {
        !silhouette.get(column, row) || column == 0 || row == 0 || column + 1 == width || row + 1 == height
    });
    distance_to(&outside).into_iter().map(|distance| distance <= CONTOUR_MARGIN_PX).collect()
}
