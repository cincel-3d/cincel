//! Places charts in one square atlas cell by cell, the way xatlas does: each chart, largest first,
//! goes to the spot (in any of four quarter turns) that keeps the atlas smallest and most square,
//! so small charts can sit inside the holes and bays of large ones. The grid is coarse enough to
//! search quickly and fine enough that the padding is whole cells.

use crate::orient::Oriented;
use crate::raster::{ChartMask, draw};
use crate::vector::Vec2;

/// Cells across the atlas for the final layout…
pub(crate) const FINE_GRID: f64 = 256.0;
/// …and for trial layouts, which only compare how well charts fill the atlas.
pub(crate) const TRIAL_GRID: f64 = 128.0;
/// Charts cover about this share of the atlas; sets the first guess of its side.
const EXPECTED_FILL: f64 = 0.6;
/// Repacks when the atlas came out this much off the cell count aimed for.
const GRID_TOLERANCE: f64 = 0.15;
const MAX_PASSES: usize = 4;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Placement {
    /// Where the chart's origin lands, in model units.
    pub offset: Vec2,
    pub quarter_turns: u8,
}

/// Placements and the atlas side, in model units.
pub(crate) fn pack(
    charts: &[Oriented],
    area: f64,
    grid: f64,
    resolution: u32,
    padding_pixels: u32,
) -> (Vec<Placement>, f64) {
    let mut cell = (area / EXPECTED_FILL).sqrt() / grid;
    let mut result = (Vec::new(), 0.0);
    for _ in 0..MAX_PASSES {
        let pixels_per_cell = f64::from(resolution) / grid;
        let margin = (f64::from(padding_pixels) / pixels_per_cell).ceil().max(1.0) as usize;
        let (placements, side_cells) = pack_on_grid(charts, cell, margin);
        result = (placements, side_cells as f64 * cell);
        let ratio = side_cells as f64 / grid;
        if (ratio - 1.0).abs() <= GRID_TOLERANCE {
            break;
        }
        cell *= ratio;
    }
    result
}

fn pack_on_grid(charts: &[Oriented], cell: f64, margin: usize) -> (Vec<Placement>, usize) {
    let masks: Vec<[ChartMask; 4]> = charts
        .iter()
        .map(|chart| {
            std::array::from_fn(|turns| {
                draw(&turned_corners(chart, turns as u8), turned_size(chart.size, turns as u8), cell, margin)
            })
        })
        .collect();
    let mut order: Vec<usize> = (0..charts.len()).collect();
    order.sort_by(|a, b| {
        (charts[*b].size[0] * charts[*b].size[1]).total_cmp(&(charts[*a].size[0] * charts[*a].size[1]))
    });
    let total_cells: usize = masks.iter().map(|mask| mask[0].width * mask[0].height).sum();
    let largest = masks.iter().map(|mask| mask[0].width.max(mask[0].height)).max().unwrap_or(1);
    let bound = 2 * ((total_cells as f64).sqrt().ceil() as usize).max(largest) + largest;
    let mut atlas = Atlas::new(bound);
    let mut placements = vec![Placement::default(); charts.len()];
    for index in order {
        let (turns, x, y) = atlas.best_spot(&masks[index]);
        atlas.stamp(&masks[index][turns], x, y);
        // The mask starts `margin` cells before the chart's origin.
        let origin = [(x + margin) as f64 * cell, (y + margin) as f64 * cell];
        placements[index] = Placement { offset: origin, quarter_turns: turns as u8 };
    }
    (placements, atlas.extent[0].max(atlas.extent[1]))
}

pub(crate) fn turned_size([w, h]: Vec2, turns: u8) -> Vec2 {
    if turns % 2 == 1 { [h, w] } else { [w, h] }
}

/// A point of a chart starting at the origin with the given size, turned by quarter turns
/// counter-clockwise about its rectangle, so it still starts at the origin.
pub(crate) fn turned_point([x, y]: Vec2, [w, h]: Vec2, turns: u8) -> Vec2 {
    match turns % 4 {
        0 => [x, y],
        1 => [h - y, x],
        2 => [w - x, h - y],
        _ => [y, w - x],
    }
}

fn turned_corners(chart: &Oriented, turns: u8) -> Vec<[Vec2; 3]> {
    chart.corners.iter().map(|triangle| triangle.map(|point| turned_point(point, chart.size, turns))).collect()
}

struct Atlas {
    side: usize,
    words: usize,
    rows: Vec<u64>,
    extent: [usize; 2],
}

impl Atlas {
    fn new(side: usize) -> Self {
        let words = side.div_ceil(64) + 1;
        Self { side, words, rows: vec![0; words * side], extent: [0, 0] }
    }

    /// The turn and cell keeping the atlas smallest; ties go low, then left.
    fn best_spot(&self, masks: &[ChartMask; 4]) -> (usize, usize, usize) {
        let mut best = (usize::MAX, usize::MAX, usize::MAX, 0usize);
        let reach = self.extent[0].max(self.extent[1]);
        for (turns, mask) in masks.iter().enumerate() {
            let limit_x = (reach.max(mask.width)).min(self.side - mask.width);
            let limit_y = (reach.max(mask.height)).min(self.side - mask.height);
            for y in 0..=limit_y {
                for x in 0..=limit_x {
                    let size = (self.extent[0].max(x + mask.width)).max(self.extent[1].max(y + mask.height));
                    if (size, y, x) >= (best.0, best.1, best.2) {
                        continue;
                    }
                    if self.fits(mask, x, y) {
                        best = (size, y, x, turns);
                    }
                }
            }
        }
        (best.3, best.2, best.1)
    }

    fn fits(&self, mask: &ChartMask, x: usize, y: usize) -> bool {
        (0..mask.height).all(|row| {
            let atlas_row = &self.rows[(y + row) * self.words..(y + row + 1) * self.words];
            !overlaps(atlas_row, mask.row(&mask.padded, row), x)
        })
    }

    fn stamp(&mut self, mask: &ChartMask, x: usize, y: usize) {
        for row in 0..mask.height {
            let start = (y + row) * self.words;
            for (word, bits) in mask.row(&mask.cells, row).iter().enumerate() {
                let (index, shift) = (x / 64 + word, x % 64);
                self.rows[start + index] |= bits << shift;
                if shift > 0 {
                    self.rows[start + index + 1] |= bits >> (64 - shift);
                }
            }
        }
        self.extent = [self.extent[0].max(x + mask.width), self.extent[1].max(y + mask.height)];
    }
}

/// Whether `bits`, shifted right by `x` cells, meets anything already in `row`.
fn overlaps(row: &[u64], bits: &[u64], x: usize) -> bool {
    let (first, shift) = (x / 64, x % 64);
    bits.iter().enumerate().any(|(word, value)| {
        let low = row[first + word] & (value << shift);
        let high = if shift > 0 { row[first + word + 1] & (value >> (64 - shift)) } else { 0 };
        low | high != 0
    })
}
