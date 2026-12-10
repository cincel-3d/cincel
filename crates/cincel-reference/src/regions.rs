//! Finds the separate drawings on a reference sheet (front, side, top…) as regions in reading
//! order, so the agent only has to say which view each one is.

use crate::components::label;
use crate::mask::{Mask, PixelBox};

/// Pieces closer than this fraction of the sheet's longer side belong to the same drawing.
const MERGE_GAP_FRACTION: f64 = 0.02;
/// Drawings smaller than this fraction of the largest one are labels or notes, not views.
const MIN_REGION_FRACTION: f64 = 0.03;

pub fn view_regions(mask: &Mask) -> Vec<PixelBox> {
    let (_, components) = label(mask);
    let gap = (mask.width.max(mask.height) as f64 * MERGE_GAP_FRACTION).ceil() as usize;
    let mut clusters: Vec<(PixelBox, usize)> =
        components.iter().map(|component| (component.bounds, component.pixels)).collect();
    while let Some((first, second)) = find_close_pair(&clusters, gap) {
        let (bounds, pixels) = clusters.swap_remove(second);
        clusters[first] = (clusters[first].0.union(&bounds), clusters[first].1 + pixels);
    }
    let largest = clusters.iter().map(|(_, pixels)| *pixels).max().unwrap_or(0);
    let mut regions: Vec<PixelBox> = clusters
        .into_iter()
        .filter(|(_, pixels)| *pixels as f64 >= MIN_REGION_FRACTION * largest as f64)
        .map(|(bounds, _)| bounds)
        .collect();
    sort_reading_order(&mut regions);
    regions
}

fn find_close_pair(clusters: &[(PixelBox, usize)], gap: usize) -> Option<(usize, usize)> {
    for first in 0..clusters.len() {
        for second in first + 1..clusters.len() {
            if boxes_within(&clusters[first].0, &clusters[second].0, gap) {
                return Some((first, second));
            }
        }
    }
    None
}

fn boxes_within(first: &PixelBox, second: &PixelBox, gap: usize) -> bool {
    first.left <= second.right + gap
        && second.left <= first.right + gap
        && first.top <= second.bottom + gap
        && second.top <= first.bottom + gap
}

/// Rows top to bottom (regions whose centers are within half a region height share a row), then
/// left to right inside a row.
fn sort_reading_order(regions: &mut [PixelBox]) {
    regions.sort_by(|a, b| a.center()[1].total_cmp(&b.center()[1]));
    let mut row_of = vec![0usize; regions.len()];
    for index in 1..regions.len() {
        let (previous, current) = (&regions[index - 1], &regions[index]);
        let tolerance = previous.height().min(current.height()) as f64 / 2.0;
        let same_row = (current.center()[1] - previous.center()[1]).abs() <= tolerance;
        row_of[index] = row_of[index - 1] + usize::from(!same_row);
    }
    let mut keyed: Vec<(usize, PixelBox)> = row_of.into_iter().zip(regions.iter().copied()).collect();
    keyed.sort_by_key(|(row, region)| (*row, region.left));
    for (slot, (_, region)) in regions.iter_mut().zip(keyed) {
        *slot = region;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_views_come_back_in_reading_order() {
        let sheet = Mask::from_fn(300, 200, |c, r| {
            let front = (10..110).contains(&c) && (10..80).contains(&r);
            let side = (150..210).contains(&c) && (10..80).contains(&r);
            let top = (10..110).contains(&c) && (120..180).contains(&r);
            let label_speck = (250..254).contains(&c) && (190..192).contains(&r);
            front || side || top || label_speck
        });
        let regions = view_regions(&sheet);
        let lefts_tops: Vec<(usize, usize)> = regions.iter().map(|region| (region.left, region.top)).collect();
        assert_eq!(lefts_tops, vec![(10, 10), (150, 10), (10, 120)]);
    }
}
