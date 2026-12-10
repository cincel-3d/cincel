//! Turns every part's pick in one view into its mask. Region numbers are read straight off the
//! painted regions; cells become seeds, and the drawing is split between all the seeds of the view
//! at once, so neighbouring parts named by cells share the line between them.

use crate::art_pick::{ArtPick, CellPick, CellPoint};
use crate::gap_closing::close_gaps;
use crate::mask::Mask;
use crate::part_compare::PartAssignment;
use crate::seeded_split::{Seed, split_by_seeds};
use crate::sheet::{ReferenceView, Sheet};

/// How far, in cells, a point may move to land on the drawing off a line or the background.
const SNAP_CELLS: f64 = 0.5;
/// Longest gap in a line, in cells, that is closed before splitting: sketch-sized openings, not
/// the space between separate strokes.
const MAX_GAP_CELLS: f64 = 0.5;

/// Masks for every part picked in `view`, in the order given.
pub fn view_assignments(
    sheet: &Sheet,
    view: &ReferenceView,
    picks: &[(String, ArtPick)],
) -> Result<Vec<PartAssignment>, String> {
    if !picks.iter().any(|(_, pick)| matches!(pick, ArtPick::Cells(_))) {
        return Ok(picks
            .iter()
            .map(|(part, pick)| {
                let ArtPick::Regions(regions) = pick else { unreachable!("only region picks here") };
                PartAssignment { part: part.clone(), mask: view.regions.mask_of(regions) }
            })
            .collect());
    }
    let paint = close_gaps(&view.mask, &view.regions.fills, view.grid.cell_px * MAX_GAP_CELLS);
    let seeds = seeds_of(view, &paint, picks)?;
    let labels = split_by_seeds(&view.drawing_rgba(sheet), &view.mask, &paint, &seeds);
    Ok(picks
        .iter()
        .enumerate()
        .map(|(index, (part, pick))| {
            let mask = match pick {
                ArtPick::Regions(regions) => view.regions.mask_of(regions),
                ArtPick::Cells(cells) => cell_mask(view, &labels, label_of(index), cells),
            };
            PartAssignment { part: part.clone(), mask }
        })
        .collect())
}

/// Part `index` grows from label `index + 1`; cells it leaves out grow labels past every part.
fn label_of(index: usize) -> u16 {
    index as u16 + 1
}

fn seeds_of(view: &ReferenceView, paint: &Mask, picks: &[(String, ArtPick)]) -> Result<Vec<Seed>, String> {
    let mut seeds = Vec::new();
    let mut next_outside_label = label_of(picks.len());
    for (index, (part, pick)) in picks.iter().enumerate() {
        match pick {
            ArtPick::Regions(regions) => {
                let mask = view.regions.mask_of(regions);
                let pixels = (0..mask.pixels().len()).filter(|pixel| mask.pixels()[*pixel]).collect();
                seeds.push(Seed { label: label_of(index), pixels });
            }
            ArtPick::Cells(cells) => {
                for point in seed_points(cells) {
                    let pixel = snap(view, paint, &point).map_err(|error| format!("part {part}: {error}"))?;
                    let label = if point.include { label_of(index) } else { next_outside_label };
                    next_outside_label += u16::from(!point.include);
                    seeds.push(Seed { label, pixels: vec![pixel] });
                }
            }
        }
    }
    Ok(seeds)
}

/// The cells' points, or the box's middle when only a box was given.
fn seed_points(cells: &CellPick) -> Vec<CellPoint> {
    let mut points = cells.points.clone();
    if let (Some([left, top, right, bottom]), false) = (cells.area, points.iter().any(|point| point.include)) {
        points.push(CellPoint {
            cell: "the box's middle".into(),
            at: [(left + right) / 2.0, (top + bottom) / 2.0],
            include: true,
        });
    }
    points
}

/// The nearest pixel of the drawing within half a cell of the point, on solid paint when it can be:
/// a seed on an ink line would start on the barrier it should stop at.
fn snap(view: &ReferenceView, paint: &Mask, point: &CellPoint) -> Result<usize, String> {
    let (width, height) = (view.mask.width, view.mask.height);
    let reach = view.grid.cell_px * SNAP_CELLS;
    let [x, y] = point.at;
    let column_range = (x - reach).max(0.0) as usize..((x + reach).ceil() as usize).min(width);
    let row_range = (y - reach).max(0.0) as usize..((y + reach).ceil() as usize).min(height);
    row_range
        .flat_map(|row| column_range.clone().map(move |column| (column, row)))
        .filter(|(column, row)| view.mask.get(*column, *row))
        .map(|(column, row)| {
            let distance = (column as f64 + 0.5 - x).powi(2) + (row as f64 + 0.5 - y).powi(2);
            (!paint.get(column, row), distance, row * width + column)
        })
        .filter(|(_, distance, _)| *distance <= reach * reach)
        .min_by(|first, second| first.0.cmp(&second.0).then(first.1.total_cmp(&second.1)))
        .map(|(_, _, pixel)| pixel)
        .ok_or_else(|| format!("{} is not on the drawing; pick a cell over the part", point.cell))
}

/// The pixels split to the part, kept inside its box when it has one.
fn cell_mask(view: &ReferenceView, labels: &[u16], label: u16, cells: &CellPick) -> Mask {
    let width = view.mask.width;
    Mask::from_fn(width, view.mask.height, |column, row| {
        let inside_box = cells.area.is_none_or(|[left, top, right, bottom]| {
            let (x, y) = (column as f64 + 0.5, row as f64 + 0.5);
            x >= left && x < right && y >= top && y < bottom
        });
        inside_box && labels[row * width + column] == label
    })
}
