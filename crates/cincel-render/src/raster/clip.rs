//! Guard-band clipping: keeps fixed-point edge functions far from `i64` overflow when a calibrated
//! close-up projects vertices millions of samples off the tile. Rarely taken.

use super::ScreenVertex;

/// Largest sample coordinate the fixed-point rasterizer accepts. With 8 subpixel bits, edge
/// function products stay below 2^59, well inside `i64`.
const GUARD_BAND_SAMPLES: f64 = (1 << 20) as f64;
/// Clipped polygons extend this far past the tile so their edges inside the tile stay exact.
const CLIP_MARGIN_SAMPLES: f64 = 16.0;

pub(super) fn is_inside_guard_band(corners: [&ScreenVertex; 3]) -> bool {
    corners.iter().all(|corner| corner.x.abs() <= GUARD_BAND_SAMPLES && corner.y.abs() <= GUARD_BAND_SAMPLES)
}

/// Clips the triangle to the tile plus a margin and hands the resulting fan to `rasterize`.
/// Attributes are interpolated linearly, which is exact for an orthographic projection.
pub(super) fn clip_to_guard_band(
    corners: [&ScreenVertex; 3],
    width: usize,
    height: usize,
    mut rasterize: impl FnMut([&ScreenVertex; 3]),
) {
    if corners.iter().any(|corner| !(corner.x.is_finite() && corner.y.is_finite())) {
        return;
    }
    let low = -CLIP_MARGIN_SAMPLES;
    let mut polygon: Vec<ScreenVertex> = corners.iter().map(|&&corner| corner).collect();
    polygon = clip_polygon(&polygon, |vertex| vertex.x - low);
    polygon = clip_polygon(&polygon, |vertex| width as f64 + CLIP_MARGIN_SAMPLES - vertex.x);
    polygon = clip_polygon(&polygon, |vertex| vertex.y - low);
    polygon = clip_polygon(&polygon, |vertex| height as f64 + CLIP_MARGIN_SAMPLES - vertex.y);
    for index in 2..polygon.len() {
        rasterize([&polygon[0], &polygon[index - 1], &polygon[index]]);
    }
}

/// Sutherland–Hodgman against one half-plane where `inside_distance >= 0`.
fn clip_polygon(polygon: &[ScreenVertex], inside_distance: impl Fn(&ScreenVertex) -> f64) -> Vec<ScreenVertex> {
    let mut clipped = Vec::with_capacity(polygon.len() + 1);
    for (index, current) in polygon.iter().enumerate() {
        let next = &polygon[(index + 1) % polygon.len()];
        let (current_distance, next_distance) = (inside_distance(current), inside_distance(next));
        if current_distance >= 0.0 {
            clipped.push(*current);
        }
        if (current_distance >= 0.0) != (next_distance >= 0.0) {
            let amount = current_distance / (current_distance - next_distance);
            clipped.push(interpolate(current, next, amount));
        }
    }
    clipped
}

fn interpolate(from: &ScreenVertex, to: &ScreenVertex, amount: f64) -> ScreenVertex {
    let amount_f32 = amount as f32;
    ScreenVertex {
        x: from.x + (to.x - from.x) * amount,
        y: from.y + (to.y - from.y) * amount,
        depth: from.depth + (to.depth - from.depth) * amount_f32,
        normal: std::array::from_fn(|axis| from.normal[axis] + (to.normal[axis] - from.normal[axis]) * amount_f32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(x: f64, y: f64) -> ScreenVertex {
        ScreenVertex { x, y, depth: 0.0, normal: [0.0, 0.0, 1.0] }
    }

    #[test]
    fn huge_triangle_is_clipped_to_the_tile_margin() {
        let corners = [vertex(-1e9, -1e9), vertex(1e9, -1e9), vertex(0.0, 1e9)];
        assert!(!is_inside_guard_band([&corners[0], &corners[1], &corners[2]]));
        let mut pieces = Vec::new();
        clip_to_guard_band([&corners[0], &corners[1], &corners[2]], 64, 64, |piece| {
            pieces.push(piece.map(|corner| *corner));
        });
        assert!(!pieces.is_empty());
        for corner in pieces.iter().flatten() {
            assert!(corner.x >= -16.0 - 1e-6 && corner.x <= 80.0 + 1e-6, "{corner:?}");
            assert!(corner.y >= -16.0 - 1e-6 && corner.y <= 80.0 + 1e-6, "{corner:?}");
        }
    }
}
