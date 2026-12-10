//! Splits a drawing between seeds placed by the agent, along the drawing's own lines. The solid
//! paint grows from the seeds without crossing ink, each pixel going to the seed it reaches over the
//! lowest color edge (ties to the nearer seed); then ink, and any paint no seed reached, joins the
//! nearest grown part, so a line is shared by the parts on either side. This is the seeded
//! watershed of line-art fill tools (gaps are closed first, in `gap_closing`): no model, no GPU.

use crate::art_regions::{color_step, neighbours};
use crate::mask::Mask;
use std::collections::VecDeque;

/// Barrier levels run 0..=MAX_BARRIER; color edges are scaled into them.
const MAX_BARRIER: u8 = u8::MAX;
const COLOR_EDGE_SCALE: f64 = 0.55;

/// Seed pixels for one label (1-based); label 0 means unreached.
pub struct Seed {
    pub label: u16,
    pub pixels: Vec<usize>,
}

/// One label per silhouette pixel. `rgba` and `fills` (solid paint) cover the silhouette's box.
pub fn split_by_seeds(rgba: &[u8], silhouette: &Mask, fills: &Mask, seeds: &[Seed]) -> Vec<u16> {
    let fills = silhouette.combine(fills, |inside, paint| inside && paint);
    let mut labels = vec![0u16; silhouette.width * silhouette.height];
    for seed in seeds {
        for &pixel in &seed.pixels {
            if silhouette.pixels()[pixel] && labels[pixel] == 0 {
                labels[pixel] = seed.label;
            }
        }
    }
    grow_fills(rgba, &fills, &mut labels);
    give_rest_to_nearest(silhouette, &mut labels);
    labels
}

/// Watershed over the fills: one FIFO per barrier level, taken in rising order; inside a level the
/// FIFO keeps breadth-first order, so ties go to the nearer seed.
fn grow_fills(rgba: &[u8], fills: &Mask, labels: &mut [u16]) {
    let (width, height) = (fills.width, fills.height);
    let barrier = barriers(rgba, fills);
    let mut levels: Vec<VecDeque<usize>> = vec![VecDeque::new(); usize::from(MAX_BARRIER) + 1];
    levels[0].extend((0..labels.len()).filter(|pixel| labels[*pixel] != 0));
    for level in 0..levels.len() {
        while let Some(pixel) = levels[level].pop_front() {
            for neighbour in neighbours(pixel, width, height) {
                if labels[neighbour] != 0 || !fills.pixels()[neighbour] {
                    continue;
                }
                labels[neighbour] = labels[pixel];
                levels[level.max(usize::from(barrier[neighbour]))].push_back(neighbour);
            }
        }
    }
}

/// Lines and unreached fills join the nearest labelled pixel, walking inside the silhouette.
fn give_rest_to_nearest(silhouette: &Mask, labels: &mut [u16]) {
    let (width, height) = (silhouette.width, silhouette.height);
    let mut queue: VecDeque<usize> = (0..labels.len()).filter(|pixel| labels[*pixel] != 0).collect();
    while let Some(pixel) = queue.pop_front() {
        for neighbour in neighbours(pixel, width, height) {
            if labels[neighbour] == 0 && silhouette.pixels()[neighbour] {
                labels[neighbour] = labels[pixel];
                queue.push_back(neighbour);
            }
        }
    }
}

/// How hard each paint pixel is to enter: its strongest color step to neighbouring paint.
fn barriers(rgba: &[u8], fills: &Mask) -> Vec<u8> {
    let (width, height) = (fills.width, fills.height);
    let color = |index: usize| [rgba[index * 4], rgba[index * 4 + 1], rgba[index * 4 + 2]];
    (0..width * height)
        .map(|index| {
            let edge = neighbours(index, width, height)
                .filter(|neighbour| fills.pixels()[*neighbour])
                .map(|neighbour| color_step(color(index), color(neighbour)))
                .fold(0.0, f64::max);
            (edge * COLOR_EDGE_SCALE).min(f64::from(MAX_BARRIER)) as u8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gray bar split by a vertical ink line; the seeds sit at different distances from it.
    #[test]
    fn same_colored_parts_split_at_the_line() {
        let (width, height) = (20, 6);
        let rgba: Vec<u8> = (0..width * height).flat_map(|_| [128, 128, 128, 255]).collect();
        let silhouette = Mask::from_fn(width, height, |_, _| true);
        let fills = Mask::from_fn(width, height, |column, _| column != 10);
        let seeds = [Seed { label: 1, pixels: vec![2 * width + 2] }, Seed { label: 2, pixels: vec![2 * width + 13] }];
        let labels = split_by_seeds(&rgba, &silhouette, &fills, &seeds);
        for row in 0..height {
            assert_eq!(labels[row * width + 9], 1, "row {row}");
            assert_eq!(labels[row * width + 11], 2, "row {row}");
        }
    }
}
