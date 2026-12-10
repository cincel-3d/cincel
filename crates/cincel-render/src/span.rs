//! The columns of each sample row that can hold anything but background: the row's own parts and
//! its neighbors', widened by one sample, since outlines mark the background on both sides of an
//! edge. Outlines and resolve visit only these columns; everything else is plain background.

use crate::raster::GBuffer;
use std::ops::Range;

/// Overwrites `spans` with one column range per row of `gbuffer`, empty where the row draws nothing.
pub(crate) fn drawn_spans(gbuffer: &GBuffer, spans: &mut Vec<Range<usize>>) {
    let width = gbuffer.width;
    spans.clear();
    if width == 0 {
        spans.resize(gbuffer.height, 0..0);
        return;
    }
    let occupied: Vec<Range<usize>> = gbuffer.part_ids.chunks_exact(width).map(occupied_columns).collect();
    spans.extend((0..gbuffer.height).map(|y| {
        let neighbors = &occupied[y.saturating_sub(1)..(y + 2).min(gbuffer.height)];
        let start = neighbors.iter().filter(|range| !range.is_empty()).map(|range| range.start).min();
        let end = neighbors.iter().map(|range| range.end).max().unwrap_or(0);
        match start {
            Some(start) => start.saturating_sub(1)..(end + 1).min(width),
            None => 0..0,
        }
    }));
}

/// From the first to just past the last column holding a part.
fn occupied_columns(row: &[u16]) -> Range<usize> {
    let Some(first) = row.iter().position(|&part| part != 0) else {
        return 0..0;
    };
    let last = row.iter().rposition(|&part| part != 0).unwrap_or(first);
    first..last + 1
}

/// The smallest range covering both; empty ranges add nothing.
pub(crate) fn union(first: &Range<usize>, second: &Range<usize>) -> Range<usize> {
    match (first.is_empty(), second.is_empty()) {
        (true, _) => second.clone(),
        (_, true) => first.clone(),
        _ => first.start.min(second.start)..first.end.max(second.end),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_cover_parts_and_one_sample_of_background_around_them() {
        let mut gbuffer = GBuffer::new(8, 4);
        gbuffer.part_ids[8 + 3] = 1; // row 1, column 3
        gbuffer.part_ids[8 + 5] = 2; // row 1, column 5
        let mut spans = Vec::new();
        drawn_spans(&gbuffer, &mut spans);
        assert_eq!(spans, vec![2..7, 2..7, 2..7, 0..0]);
        assert_eq!(occupied_columns(&[0, 0, 7, 0]), 2..3);
        assert_eq!(union(&(0..0), &(2..4)), 2..4);
        assert_eq!(union(&(1..3), &(2..6)), 1..6);
    }
}
