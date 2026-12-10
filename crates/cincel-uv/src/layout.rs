//! Lays charts out in the atlas and decides how many extra seams pay off: the chart that sets
//! the atlas's size (the longest) is split and everything repacked, several times in a row, and
//! the layout with the best fill after charging each extra seam is kept. Looking several splits
//! ahead matters: halving a cone's unrolled fan gains nothing until its cap is moved too.

use crate::UnwrapOptions;
use crate::charts::{Chart, split_chart};
use crate::orient::{Oriented, orient};
use crate::packing::{FINE_GRID, Placement, TRIAL_GRID, pack};
use crate::vector::signed_area_2;
use cincel_scene::TriangleMesh;

/// Share of atlas fill each extra chart must buy to be worth its seam.
const SEAM_COST: f64 = 0.025;
/// Most extra seams tried after the charts first lie flat.
const MAX_REFINEMENTS: usize = 8;

pub(crate) struct Layout {
    pub charts: Vec<Chart>,
    pub oriented: Vec<Oriented>,
    pub placements: Vec<Placement>,
    /// Atlas side in model units.
    pub side: f64,
    pub fill: f64,
}

pub(crate) fn best_layout(mesh: &TriangleMesh, charts: Vec<Chart>, area: f64, options: UnwrapOptions) -> Layout {
    let first = lay_out(charts, area, TRIAL_GRID, options);
    let base_count = first.charts.len();
    let score = |layout: &Layout| layout.fill - SEAM_COST * (layout.charts.len() - base_count) as f64;
    let mut current = first.charts.clone();
    let mut current_layout_longest = longest_chart(&first);
    let mut best = first;
    for _ in 0..MAX_REFINEMENTS {
        let Some(longest) = current_layout_longest else { break };
        let pieces = split_chart(mesh, &current[longest]);
        if pieces.len() < 2 {
            break;
        }
        current.remove(longest);
        current.extend(pieces);
        let trial = lay_out(current.clone(), area, TRIAL_GRID, options);
        current_layout_longest = longest_chart(&trial);
        current = trial.charts.clone();
        if score(&trial) > score(&best) {
            best = trial;
        }
    }
    lay_out(best.charts, area, FINE_GRID, options)
}

fn lay_out(charts: Vec<Chart>, area: f64, grid: f64, options: UnwrapOptions) -> Layout {
    let oriented: Vec<Oriented> = charts.iter().map(|chart| orient(&chart.corners)).collect();
    let (placements, side) = pack(&oriented, area, grid, options.resolution.max(1), options.padding_pixels);
    let flat_area: f64 =
        charts.iter().flat_map(|chart| &chart.corners).map(|[a, b, c]| signed_area_2(*a, *b, *c).abs() / 2.0).sum();
    let fill = flat_area / (side * side).max(f64::MIN_POSITIVE);
    Layout { charts, oriented, placements, side, fill }
}

/// The chart with the longest side, if it has more than one triangle to split.
fn longest_chart(layout: &Layout) -> Option<usize> {
    let length = |index: usize| layout.oriented[index].size[0].max(layout.oriented[index].size[1]);
    (0..layout.charts.len())
        .filter(|index| layout.charts[*index].triangles.len() > 1)
        .max_by(|a, b| length(*a).total_cmp(&length(*b)))
}
