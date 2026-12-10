//! A part's paint color on the art: the per-channel median of its solid paint in every view, so ink,
//! highlights and shadows at the ends of a gradient do not pull it away from the color a flat-shaded
//! game model should use.

use crate::part_compare::PartAssignment;
use crate::sheet::{ReferenceView, Sheet};
use std::collections::BTreeMap;

/// Running per-channel histograms of one part's paint.
#[derive(Default)]
pub struct ColorSamples {
    histograms: BTreeMap<String, [[u32; 256]; 3]>,
}

impl ColorSamples {
    /// Adds the paint under `assignment` in `view` (its mask minus ink and edges).
    pub fn add(&mut self, sheet: &Sheet, view: &ReferenceView, assignment: &PartAssignment) {
        let histogram = self.histograms.entry(assignment.part.clone()).or_insert([[0; 256]; 3]);
        let width = assignment.mask.width;
        for (index, inside) in assignment.mask.pixels().iter().enumerate() {
            let (column, row) = (index % width, index / width);
            if !*inside || !view.regions.fills.get(column, row) {
                continue;
            }
            let start = ((view.region.top + row) * sheet.width + view.region.left + column) * 4;
            for (channel, counts) in histogram.iter_mut().enumerate() {
                counts[usize::from(sheet.rgba[start + channel])] += 1;
            }
        }
    }

    /// The median color of `part`, or `None` when no paint of it was seen.
    pub fn median(&self, part: &str) -> Option<[u8; 3]> {
        let histogram = self.histograms.get(part)?;
        let total: u32 = histogram[0].iter().sum();
        if total == 0 {
            return None;
        }
        Some(histogram.map(|counts| median_of(&counts, total)))
    }
}

fn median_of(counts: &[u32; 256], total: u32) -> u8 {
    let mut seen = 0;
    for (value, count) in counts.iter().enumerate() {
        seen += count;
        if seen * 2 >= total {
            return value as u8;
        }
    }
    u8::MAX
}
