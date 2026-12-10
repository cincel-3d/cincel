//! Where the model and the art disagree: error area per grid cell, and how much of each part lies
//! outside the art. These turn "IoU 0.8" into "E3 is missing 40 mm²; barrel_left sticks out".
//! Pixels within the contour tolerance of the other silhouette are anti-aliasing and line weight,
//! not something to fix, so they are left out.

use crate::canvas::WorkingCanvas;
use crate::components::label;
use crate::grid::Grid;
use crate::mask::{Mask, PixelBox};
use crate::metrics::EdgeDistances;
use std::cmp::Reverse;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    /// Cell range covering the area, e.g. "B2:D3" or "above C1".
    pub cells: String,
    /// Art without model, and model without art, in pixels of the working canvas.
    pub missing_px: usize,
    pub extra_px: usize,
    /// Part covering most of the extra pixels, when there are any.
    pub extra_part: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartOutside {
    pub part: usize,
    pub outside_fraction: f64,
}

/// Connected areas where model and art disagree, largest first. Each is named by the grid cells it
/// spans, so one wrong part reads as one line ("B2:D3 missing"), not a list of cells.
pub fn error_zones(
    canvas: &WorkingCanvas,
    model: &Mask,
    part_ids: &[u16],
    grid: &Grid,
    edges: &EdgeDistances,
    tolerance_px: f64,
) -> Vec<Zone> {
    let beyond_tolerance = |index: usize, distances: &[f64]| distances[index] > tolerance_px;
    let missing = Mask::from_fn(canvas.side, canvas.side, |column, row| {
        let index = row * canvas.side + column;
        canvas.reference.get(column, row) && !model.get(column, row) && beyond_tolerance(index, &edges.to_model)
    });
    let extra = Mask::from_fn(canvas.side, canvas.side, |column, row| {
        let index = row * canvas.side + column;
        model.get(column, row) && !canvas.reference.get(column, row) && beyond_tolerance(index, &edges.to_reference)
    });
    let mut zones: Vec<Zone> = Vec::new();
    for (mask, is_missing) in [(&missing, true), (&extra, false)] {
        let (labels, components) = label(mask);
        for component in components {
            let pixels = || {
                labels.iter().enumerate().filter(move |(_, label)| **label == component.label).map(|(index, _)| index)
            };
            let part = if is_missing { None } else { most_common_part(pixels().map(|index| part_ids[index])) };
            zones.push(Zone {
                cells: range_name(canvas, grid, &component.bounds),
                missing_px: if is_missing { component.pixels } else { 0 },
                extra_px: if is_missing { 0 } else { component.pixels },
                extra_part: part,
            });
        }
    }
    zones.sort_by(|a, b| {
        (b.missing_px + b.extra_px).cmp(&(a.missing_px + a.extra_px)).then_with(|| a.cells.cmp(&b.cells))
    });
    zones
}

fn most_common_part(ids: impl Iterator<Item = u16>) -> Option<usize> {
    let mut counts: HashMap<u16, usize> = HashMap::new();
    for id in ids.filter(|id| *id != 0) {
        *counts.entry(id).or_default() += 1;
    }
    counts.into_iter().max_by_key(|(id, count)| (*count, Reverse(*id))).map(|(id, _)| id as usize - 1)
}

/// "C2", "B2:D3", or "above C1:D1" when the area lies beyond the art's grid.
pub(crate) fn range_name(canvas: &WorkingCanvas, grid: &Grid, bounds: &PixelBox) -> String {
    let first = canvas.cell_name(bounds.left, bounds.top, grid.columns, grid.rows);
    let last = canvas.cell_name(bounds.right - 1, bounds.bottom - 1, grid.columns, grid.rows);
    let (first_side, first_cell) = split_side(&first);
    let (last_side, last_cell) = split_side(&last);
    let side = if first_side.is_empty() { last_side } else { first_side };
    if first_cell == last_cell { format!("{side}{first_cell}") } else { format!("{side}{first_cell}:{last_cell}") }
}

fn split_side(name: &str) -> (&str, &str) {
    match name.rfind(' ') {
        Some(space) => name.split_at(space + 1),
        None => ("", name),
    }
}

/// Parts with some of their silhouette outside the art, most outside first.
pub fn parts_outside(
    canvas: &WorkingCanvas,
    part_ids: &[u16],
    part_count: usize,
    edges: &EdgeDistances,
    tolerance_px: f64,
) -> Vec<PartOutside> {
    let (mut total, mut outside) = (vec![0usize; part_count], vec![0usize; part_count]);
    for (index, id) in part_ids.iter().enumerate() {
        if *id == 0 {
            continue;
        }
        let part = *id as usize - 1;
        total[part] += 1;
        if !canvas.reference.pixels()[index] && edges.to_reference[index] > tolerance_px {
            outside[part] += 1;
        }
    }
    let mut parts: Vec<PartOutside> = (0..part_count)
        .filter(|&part| total[part] > 0 && outside[part] > 0)
        .map(|part| PartOutside { part, outside_fraction: outside[part] as f64 / total[part] as f64 })
        .collect();
    parts.sort_by(|a, b| b.outside_fraction.total_cmp(&a.outside_fraction));
    parts
}

/// `part_ids` moved by `shift`, like `align::shifted` for masks.
pub fn shifted_ids(part_ids: &[u16], side: usize, shift: [i64; 2]) -> Vec<u16> {
    let mut moved = vec![0u16; part_ids.len()];
    for row in 0..side {
        for column in 0..side {
            let (x, y) = (column as i64 + shift[0], row as i64 + shift[1]);
            if x >= 0 && y >= 0 && (x as usize) < side && (y as usize) < side {
                moved[y as usize * side + x as usize] = part_ids[row * side + column];
            }
        }
    }
    moved
}
