//! Fixed-point scan conversion of one triangle. Coverage uses exact integer edge functions with the
//! top-left fill rule, so triangles sharing an edge never leave cracks or flicker between runs.

use super::attributes::{AttributePlanes, CornerAttributes};
use super::edge::{EdgeFunction, RowSpans, SUBPIXEL_STEPS, edge_value};
use super::span::write_segment;
use super::{Band, ScreenVertex};
use crate::math::round_to_i64;

/// Samples are tested at their centers.
const HALF_SAMPLE: i64 = SUBPIXEL_STEPS / 2;
/// Triangles spanning fewer columns than this test each column of a row directly.
const NARROW_TRIANGLE_COLUMNS: i64 = 4;

/// Inclusive range of sample indices whose centers may be covered.
struct SampleRange {
    first_x: usize,
    last_x: usize,
    first_y: usize,
    last_y: usize,
}

pub(super) fn rasterize(band: &mut Band, corners: [&ScreenVertex; 3], part_id: u16) {
    let mut corners = corners;
    let mut points = corners.map(|corner| [snap(corner.x), snap(corner.y)]);
    let doubled_area = edge_value(points[0], points[1], points[2]);
    // Screen y points down, so a triangle wound counter-clockwise toward the viewer (a front face)
    // has negative signed area here. Parts are closed solids, so back faces are always hidden
    // behind front faces and skipping them halves the work; a part with inverted winding shows
    // inside out, which makes the modeling error visible.
    if doubled_area >= 0 {
        return;
    }
    // Reorder so coverage tests for positive edge values.
    points.swap(1, 2);
    corners.swap(1, 2);
    let Some(range) = sample_range(&points, band.width, band.height) else {
        return;
    };
    let origin = [sample_center(range.first_x), sample_center(range.first_y)];
    let edges = [
        EdgeFunction::new(points[1], points[2], origin),
        EdgeFunction::new(points[2], points[0], origin),
        EdgeFunction::new(points[0], points[1], origin),
    ];
    let corners =
        CornerAttributes { depths: corners.map(|corner| corner.depth), normals: corners.map(|corner| corner.normal) };
    let planes = AttributePlanes::new(&edges, &corners, -doubled_area);
    fill(band, &range, &edges, &planes, part_id);
}

/// Fills the triangle's rows that lie in the band. Rows are counted from the triangle's own first
/// row whichever band draws them, so coverage and attributes are the same exact values.
fn fill(band: &mut Band, range: &SampleRange, edges: &[EdgeFunction; 3], planes: &AttributePlanes, part_id: u16) {
    let rows = band.rows();
    let (first_y, last_y) = (range.first_y.max(rows.start), range.last_y.min(rows.end.saturating_sub(1)));
    if first_y > last_y {
        return;
    }
    let skipped = (first_y - range.first_y) as i64;
    let last_column = (range.last_x - range.first_x) as i64;
    let mut spans =
        (last_column >= NARROW_TRIANGLE_COLUMNS).then(|| RowSpans::starting_at(edges, last_column, skipped));
    let mut row_values = edges.map(|edge| edge.at_origin + skipped * edge.step_y);
    for y in first_y..=last_y {
        let row = (y - range.first_y) as i64;
        let columns = match &mut spans {
            Some(spans) => spans.next_row(),
            None => covered_columns(edges, row_values, last_column),
        };
        row_values = [0, 1, 2].map(|edge| row_values[edge] + edges[edge].step_y);
        if let Some((first, last)) = columns {
            let start = (y - rows.start) * band.width + range.first_x + first as usize;
            let ramps = planes.segment(first, row);
            write_segment(band, start, (last - first + 1) as usize, &ramps, part_id);
        }
    }
}

/// Covered columns of a row found by testing each one; for narrow triangles this is cheaper than
/// setting up `RowSpans`, which costs integer divisions. Triangles are convex, so the covered
/// columns are contiguous.
fn covered_columns(edges: &[EdgeFunction; 3], row_values: [i64; 3], last_column: i64) -> Option<(i64, i64)> {
    let is_covered = |column: i64| (0..3).all(|edge| row_values[edge] + edges[edge].step_x * column >= 0);
    let first = (0..=last_column).find(|&column| is_covered(column))?;
    let last = (first..=last_column).rev().find(|&column| is_covered(column))?;
    Some((first, last))
}

fn snap(coordinate: f64) -> i64 {
    round_to_i64(coordinate * SUBPIXEL_STEPS as f64)
}

fn sample_center(index: usize) -> i64 {
    index as i64 * SUBPIXEL_STEPS + HALF_SAMPLE
}

fn sample_range(points: &[[i64; 2]; 3], width: usize, height: usize) -> Option<SampleRange> {
    let axis_range = |axis: usize, samples: usize| {
        let minimum = points.iter().map(|point| point[axis]).min()?;
        let maximum = points.iter().map(|point| point[axis]).max()?;
        // First and last sample whose center lies within [minimum, maximum].
        let first = -((HALF_SAMPLE - minimum).div_euclid(SUBPIXEL_STEPS));
        let last = (maximum - HALF_SAMPLE).div_euclid(SUBPIXEL_STEPS);
        let first = first.max(0);
        let last = last.min(samples as i64 - 1);
        (first <= last).then_some((first as usize, last as usize))
    };
    let (first_x, last_x) = axis_range(0, width)?;
    let (first_y, last_y) = axis_range(1, height)?;
    Some(SampleRange { first_x, last_x, first_y, last_y })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::GBuffer;

    fn vertex(x: f64, y: f64) -> ScreenVertex {
        ScreenVertex { x, y, depth: 1.0, normal: [0.0, 0.0, 1.0] }
    }

    /// Two triangles sharing a diagonal must cover every sample of the square exactly once.
    #[test]
    fn shared_edges_leave_no_cracks_and_no_overlap() {
        let corners = [vertex(0.3, 0.7), vertex(9.6, 0.2), vertex(9.9, 9.4), vertex(0.1, 9.8)];
        let mut coverage = vec![0u32; 100];
        // Wound clockwise in y-down sample space, so both face the viewer.
        for triangle in [[0, 2, 1], [0, 3, 2]] {
            let mut gbuffer = GBuffer::new(10, 10);
            rasterize(&mut gbuffer.bands(10)[0], triangle.map(|index| &corners[index]), 1);
            for (count, &part) in coverage.iter_mut().zip(&gbuffer.part_ids) {
                *count += u32::from(part);
            }
        }
        // Interior samples (away from the outer border, which is not shared) are covered once.
        for y in 1..9 {
            for x in 1..9 {
                assert_eq!(coverage[y * 10 + x], 1, "sample ({x}, {y})");
            }
        }
    }

    #[test]
    fn front_faces_are_drawn_and_back_faces_skipped() {
        // Counter-clockwise as seen by the viewer (y up) is clockwise in y-down sample space.
        let front = [vertex(1.0, 9.0), vertex(9.0, 9.0), vertex(5.0, 1.0)];
        let mut gbuffer = GBuffer::new(10, 10);
        rasterize(&mut gbuffer.bands(10)[0], [&front[0], &front[1], &front[2]], 1);
        assert_eq!(gbuffer.part_ids[5 * 10 + 5], 1);
        assert!(gbuffer.normals[2][5 * 10 + 5] > 0);
        let mut gbuffer = GBuffer::new(10, 10);
        rasterize(&mut gbuffer.bands(10)[0], [&front[0], &front[2], &front[1]], 1);
        assert!(gbuffer.part_ids.iter().all(|&part| part == 0));
    }
}
