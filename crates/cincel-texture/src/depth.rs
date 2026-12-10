//! What each view sees: the scene drawn into a depth buffer on the view's own pixel grid, so a
//! surface point hidden behind another part (or behind its own front) takes no paint from it.

use crate::art_view::ArtView;
use cincel_scene::Scene;

pub struct DepthMap {
    width: usize,
    height: usize,
    /// Nearest depth along the view's forward axis per pixel; +∞ where nothing is drawn.
    nearest: Vec<f64>,
    /// How far behind the nearest surface a point may lie and still count as seen.
    tolerance: f64,
}

/// Pixels of slack in the visibility test: covers rasterization and art-to-model mismatch.
const TOLERANCE_PIXELS: f64 = 2.0;

impl DepthMap {
    /// Depth along `forward` (smaller is closer to the viewer).
    pub fn new(scene: &Scene, view: &ArtView, forward: [f64; 3]) -> Self {
        let mut map = Self {
            width: view.width,
            height: view.height,
            nearest: vec![f64::INFINITY; view.width * view.height],
            tolerance: TOLERANCE_PIXELS / view.pixels_per_unit(),
        };
        for part in &scene.parts {
            for triangle in &part.mesh.triangles {
                let corners = triangle.map(|vertex| {
                    let point = part.mesh.positions[vertex as usize];
                    let [column, row] = view.pixel_of(point);
                    [column, row, dot(point, forward)]
                });
                map.draw(corners);
            }
        }
        map
    }

    pub fn sees(&self, view: &ArtView, point: [f64; 3], forward: [f64; 3]) -> bool {
        let [column, row] = view.pixel_of(point);
        if column < 0.0 || row < 0.0 {
            return false;
        }
        let (column, row) = (column as usize, row as usize);
        if column >= self.width || row >= self.height {
            return false;
        }
        // The nearest of the pixel and its neighbours, so points on a silhouette are not missed.
        let mut nearest = f64::INFINITY;
        for next_row in row.saturating_sub(1)..=(row + 1).min(self.height - 1) {
            for next_column in column.saturating_sub(1)..=(column + 1).min(self.width - 1) {
                nearest = nearest.min(self.nearest[next_row * self.width + next_column]);
            }
        }
        dot(point, forward) <= nearest + self.tolerance
    }

    /// Scan-converts one triangle given as (column, row, depth) per corner, at pixel centers.
    fn draw(&mut self, [a, b, c]: [[f64; 3]; 3]) {
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area.abs() < f64::MIN_POSITIVE {
            return;
        }
        let low_column = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
        let high_column = (a[0].max(b[0]).max(c[0]).ceil() as usize).min(self.width);
        let low_row = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
        let high_row = (a[1].max(b[1]).max(c[1]).ceil() as usize).min(self.height);
        for row in low_row..high_row {
            for column in low_column..high_column {
                let (x, y) = (column as f64 + 0.5, row as f64 + 0.5);
                let weight_a = ((b[0] - x) * (c[1] - y) - (c[0] - x) * (b[1] - y)) / area;
                let weight_b = ((c[0] - x) * (a[1] - y) - (a[0] - x) * (c[1] - y)) / area;
                let weight_c = 1.0 - weight_a - weight_b;
                if weight_a < 0.0 || weight_b < 0.0 || weight_c < 0.0 {
                    continue;
                }
                let depth = weight_a * a[2] + weight_b * b[2] + weight_c * c[2];
                let slot = &mut self.nearest[row * self.width + column];
                *slot = slot.min(depth);
            }
        }
    }
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
