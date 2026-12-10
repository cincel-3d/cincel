//! Splits a primitive that holds more triangles than an engine takes per mesh (Roblox: 20,000) into
//! compact chunks, cutting at the median along the widest spread so each chunk is a solid patch of
//! the part rather than scattered strips.

use crate::part_primitive::PrimitiveGeometry;
use crate::primitive_subset::subset;

/// `geometry` as chunks of at most `limit` triangles each; itself when it already fits.
pub(crate) fn split(geometry: PrimitiveGeometry, limit: usize) -> Vec<PrimitiveGeometry> {
    if geometry.triangles.len() <= limit {
        return vec![geometry];
    }
    let mut triangles: Vec<usize> = (0..geometry.triangles.len()).collect();
    let mut chunks = Vec::new();
    divide(&geometry, &mut triangles, limit, &mut chunks);
    chunks
}

fn divide(geometry: &PrimitiveGeometry, triangles: &mut [usize], limit: usize, chunks: &mut Vec<PrimitiveGeometry>) {
    if triangles.len() <= limit {
        let kept: Vec<u32> = triangles.iter().flat_map(|&triangle| geometry.triangles[triangle]).collect();
        chunks.push(subset(geometry, &kept));
        return;
    }
    let centroid = |triangle: usize| {
        let corners = geometry.triangles[triangle].map(|vertex| geometry.positions[vertex as usize]);
        [0, 1, 2].map(|axis| corners.iter().map(|corner| corner[axis]).sum::<f32>() / 3.0)
    };
    let axis = widest_axis(triangles.iter().map(|&triangle| centroid(triangle)));
    // Split so both sides need about the same number of chunks: 45,000 triangles at 20,000 become
    // 2 + 1 chunks of 15,000, not 22,500 + 22,500 halves that each split again.
    let chunk_count = triangles.len().div_ceil(limit);
    let left = triangles.len() * chunk_count.div_ceil(2) / chunk_count;
    triangles.select_nth_unstable_by(left, |&first, &second| centroid(first)[axis].total_cmp(&centroid(second)[axis]));
    let (low, high) = triangles.split_at_mut(left);
    divide(geometry, low, limit, chunks);
    divide(geometry, high, limit, chunks);
}

fn widest_axis(points: impl Iterator<Item = [f32; 3]>) -> usize {
    let (low, high) = points.fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(low, high), point| {
        ([0, 1, 2].map(|axis| low[axis].min(point[axis])), [0, 1, 2].map(|axis| high[axis].max(point[axis])))
    });
    (0..3).max_by(|&first, &second| (high[first] - low[first]).total_cmp(&(high[second] - low[second]))).unwrap_or(0)
}
