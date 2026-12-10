//! Splits a drawing into its painted regions (roof, glass, base…), so each model part can be
//! compared with its own piece of the art. Regions grow across small color steps, which follows
//! shading gradients but stops at ink lines and color changes; thin leftovers (ink lines,
//! anti-aliased edges) are then absorbed by the region next to them. This is the flat-fill
//! segmentation used for cartoon art; generic segmenters over-split shaded fills.

use crate::art_lines::drawn_lines;
use crate::distance::distance_to;
use crate::mask::Mask;
use std::collections::VecDeque;

/// Largest RGB step between neighbouring pixels of one region: follows gradients and JPEG noise,
/// stops at real color edges.
const COLOR_STEP: f64 = 18.0;
/// Regions thinner than this (half-width in pixels) are lines, not parts.
const MIN_HALF_WIDTH_PX: f64 = 2.5;
/// Half-width relative to the drawing's long side, for large sheets with thick lines.
const MIN_HALF_WIDTH_FRACTION: f64 = 0.006;
/// Regions smaller than this share of the silhouette are specks.
const MIN_AREA_FRACTION: f64 = 0.004;

pub struct ArtRegions {
    pub width: usize,
    pub height: usize,
    /// Region number (1-based, reading order) per pixel; 0 outside the silhouette.
    pub labels: Vec<u32>,
    pub count: u32,
    /// Lines drawn inside the silhouette (region borders and ink strokes).
    pub lines: Mask,
    /// Solid paint before thin leftovers were absorbed: the drawing minus its ink and edges.
    pub fills: Mask,
}

/// `rgba` covers exactly the silhouette's box (`silhouette.width × silhouette.height`).
pub fn split(rgba: &[u8], silhouette: &Mask) -> ArtRegions {
    let (width, height) = (silhouette.width, silhouette.height);
    let raw = grow(rgba, silhouette);
    let kept = keep_solid_regions(&raw, silhouette);
    let filled = absorb_leftovers(&kept, silhouette);
    let (labels, count) = renumber_in_reading_order(&filled);
    let lines = drawn_lines(rgba, silhouette, &kept, &labels);
    let fills = Mask::from_fn(width, height, |column, row| kept[row * width + column] != 0);
    ArtRegions { width, height, labels, count, lines, fills }
}

/// Connected pieces of the silhouette whose neighbouring pixels differ by less than `COLOR_STEP`.
fn grow(rgba: &[u8], silhouette: &Mask) -> Vec<u32> {
    let (width, height) = (silhouette.width, silhouette.height);
    let color = |index: usize| [rgba[index * 4], rgba[index * 4 + 1], rgba[index * 4 + 2]];
    let mut labels = vec![0u32; width * height];
    let mut next = 0u32;
    let mut queue = VecDeque::new();
    for start in 0..labels.len() {
        if labels[start] != 0 || !silhouette.pixels()[start] {
            continue;
        }
        next += 1;
        labels[start] = next;
        queue.push_back(start);
        while let Some(index) = queue.pop_front() {
            for neighbour in neighbours(index, width, height) {
                if labels[neighbour] == 0
                    && silhouette.pixels()[neighbour]
                    && color_step(color(index), color(neighbour)) < COLOR_STEP
                {
                    labels[neighbour] = next;
                    queue.push_back(neighbour);
                }
            }
        }
    }
    labels
}

/// Keeps regions that are both wide and large enough to be a part; the rest become 0.
fn keep_solid_regions(labels: &[u32], silhouette: &Mask) -> Vec<u32> {
    let (width, height) = (silhouette.width, silhouette.height);
    let borders = Mask::from_fn(width, height, |column, row| {
        let index = row * width + column;
        neighbours(index, width, height).any(|neighbour| labels[neighbour] != labels[index])
            || column == 0
            || row == 0
            || column + 1 == width
            || row + 1 == height
    });
    let half_width = distance_to(&borders);
    let region_count = labels.iter().copied().max().unwrap_or(0) as usize;
    let (mut area, mut widest) = (vec![0usize; region_count + 1], vec![0.0f64; region_count + 1]);
    for (index, label) in labels.iter().enumerate() {
        area[*label as usize] += 1;
        widest[*label as usize] = widest[*label as usize].max(half_width[index]);
    }
    let min_half_width = MIN_HALF_WIDTH_PX.max(MIN_HALF_WIDTH_FRACTION * width.max(height) as f64);
    let min_area = (silhouette.count() as f64 * MIN_AREA_FRACTION) as usize;
    let is_kept: Vec<bool> = (0..=region_count)
        .map(|label| label != 0 && widest[label] >= min_half_width && area[label] >= min_area)
        .collect();
    labels.iter().map(|label| if is_kept[*label as usize] { *label } else { 0 }).collect()
}

/// Gives every unlabeled silhouette pixel the label of the nearest kept region (breadth-first, so
/// an ink line splits evenly between the regions on either side).
fn absorb_leftovers(kept: &[u32], silhouette: &Mask) -> Vec<u32> {
    let (width, height) = (silhouette.width, silhouette.height);
    let mut labels = kept.to_vec();
    let mut queue: VecDeque<usize> = (0..labels.len()).filter(|&index| labels[index] != 0).collect();
    if queue.is_empty() {
        // Nothing solid (a pure line drawing): the whole silhouette is one region.
        return silhouette.pixels().iter().map(|inside| u32::from(*inside)).collect();
    }
    while let Some(index) = queue.pop_front() {
        for neighbour in neighbours(index, width, height) {
            if labels[neighbour] == 0 && silhouette.pixels()[neighbour] {
                labels[neighbour] = labels[index];
                queue.push_back(neighbour);
            }
        }
    }
    labels
}

/// Renumbers regions 1..n by the reading order of their topmost-then-leftmost pixel.
fn renumber_in_reading_order(labels: &[u32]) -> (Vec<u32>, u32) {
    let mut first_seen: Vec<(usize, u32)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (index, label) in labels.iter().enumerate() {
        if *label != 0 && seen.insert(*label) {
            first_seen.push((index, *label));
        }
    }
    let renumber: std::collections::HashMap<u32, u32> =
        first_seen.iter().enumerate().map(|(order, (_, label))| (*label, order as u32 + 1)).collect();
    (labels.iter().map(|label| if *label == 0 { 0 } else { renumber[label] }).collect(), first_seen.len() as u32)
}

pub(crate) fn neighbours(index: usize, width: usize, height: usize) -> impl Iterator<Item = usize> {
    let (column, row) = (index % width, index / width);
    [
        (column > 0).then(|| index - 1),
        (column + 1 < width).then(|| index + 1),
        (row > 0).then(|| index - width),
        (row + 1 < height).then(|| index + width),
    ]
    .into_iter()
    .flatten()
}

pub(crate) fn color_step(first: [u8; 3], second: [u8; 3]) -> f64 {
    (0..3).map(|channel| (f64::from(first[channel]) - f64::from(second[channel])).powi(2)).sum::<f64>().sqrt()
}

impl ArtRegions {
    pub fn mask_of(&self, regions: &[u32]) -> Mask {
        Mask::from_fn(self.width, self.height, |column, row| regions.contains(&self.labels[row * self.width + column]))
    }

    /// Center of each region (index = region number - 1), in region-crop pixels.
    pub fn centers(&self) -> Vec<[f64; 2]> {
        let mut sums = vec![[0.0f64; 3]; self.count as usize];
        for (index, label) in self.labels.iter().enumerate() {
            if *label != 0 {
                let sum = &mut sums[*label as usize - 1];
                sum[0] += (index % self.width) as f64 + 0.5;
                sum[1] += (index / self.width) as f64 + 0.5;
                sum[2] += 1.0;
            }
        }
        sums.into_iter().map(|[x, y, count]| [x / count, y / count]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shaded body under a flat roof, separated by a 3-pixel ink line.
    #[test]
    fn gradient_body_and_roof_become_two_regions() {
        let (width, height) = (60, 60);
        let pixels: Vec<u8> = (0..height)
            .flat_map(|row| (0..width).map(move |column| (column, row)))
            .flat_map(|(column, row)| match row {
                0..20 => [100, 70, 50, 255],
                20..23 => [30, 25, 20, 255],
                _ => [250 - column as u8 * 2, 210 - column as u8, 120, 255],
            })
            .collect();
        let silhouette = Mask::from_fn(width, height, |_, _| true);
        let regions = split(&pixels, &silhouette);
        assert_eq!(regions.count, 2);
        assert_eq!(regions.labels[5 * width + 30], 1, "roof first in reading order");
        assert_eq!(regions.labels[50 * width + 5], regions.labels[50 * width + 55], "gradient stays one region");
    }
}
