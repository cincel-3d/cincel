//! A chart drawn on the packing grid: every cell its triangles touch (conservative, so two charts
//! whose cells do not meet cannot overlap), as rows of bits, plus the same grown by the padding.

use crate::vector::Vec2;

pub(crate) struct ChartMask {
    pub width: usize,
    pub height: usize,
    /// Cells the chart touches, `height` rows of `words` u64 each.
    pub cells: Vec<u64>,
    /// `cells` grown by the padding on every side; used for the fit test only.
    pub padded: Vec<u64>,
    pub words: usize,
}

impl ChartMask {
    pub fn row<'a>(&self, bits: &'a [u64], row: usize) -> &'a [u64] {
        &bits[row * self.words..(row + 1) * self.words]
    }
}

/// Draws triangles (already turned and starting at the origin) on cells of side `cell`.
pub(crate) fn draw(triangles: &[[Vec2; 3]], size: Vec2, cell: f64, margin: usize) -> ChartMask {
    let width = (size[0] / cell).ceil() as usize + 1 + 2 * margin;
    let height = (size[1] / cell).ceil() as usize + 1 + 2 * margin;
    let words = width.div_ceil(64);
    let mut cells = vec![0u64; words * height];
    let shift = margin as f64 * cell;
    for triangle in triangles {
        let points = triangle.map(|[x, y]| [(x + shift) / cell, (y + shift) / cell]);
        let low = points.iter().fold([f64::MAX; 2], |low, p| [low[0].min(p[0]), low[1].min(p[1])]);
        let high = points.iter().fold([f64::MIN; 2], |high, p| [high[0].max(p[0]), high[1].max(p[1])]);
        for row in (low[1].floor() as usize)..=(high[1].floor() as usize).min(height - 1) {
            for column in (low[0].floor() as usize)..=(high[0].floor() as usize).min(width - 1) {
                if touches_cell(points, column as f64, row as f64) {
                    cells[row * words + column / 64] |= 1 << (column % 64);
                }
            }
        }
    }
    let padded = grow(&cells, width, height, words, margin);
    ChartMask { width, height, cells, padded, words }
}

/// Separating-axis test of a triangle against the unit cell at (column, row).
fn touches_cell(points: [Vec2; 3], column: f64, row: f64) -> bool {
    let corners = [[column, row], [column + 1.0, row], [column, row + 1.0], [column + 1.0, row + 1.0]];
    for axis in 0..2 {
        let (low, high) = points.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[axis]), h.max(p[axis])));
        let start = if axis == 0 { column } else { row };
        if high < start || low > start + 1.0 {
            return false;
        }
    }
    for edge in 0..3 {
        let (a, b, other) = (points[edge], points[(edge + 1) % 3], points[(edge + 2) % 3]);
        let normal = [b[1] - a[1], a[0] - b[0]];
        let project = |p: Vec2| normal[0] * (p[0] - a[0]) + normal[1] * (p[1] - a[1]);
        let inside_sign = project(other).signum();
        if corners.iter().all(|corner| project(*corner) * inside_sign < 0.0) {
            return false;
        }
    }
    true
}

/// Chebyshev growth by `margin` cells: rows widened by shifting, then stacked over neighbours.
fn grow(cells: &[u64], width: usize, height: usize, words: usize, margin: usize) -> Vec<u64> {
    let mut wide = cells.to_vec();
    for _ in 0..margin {
        for row in wide.chunks_mut(words) {
            let original = row.to_vec();
            for word in 0..words {
                let left = (original[word] << 1) | if word > 0 { original[word - 1] >> 63 } else { 0 };
                let right = (original[word] >> 1) | if word + 1 < words { original[word + 1] << 63 } else { 0 };
                row[word] = original[word] | left | right;
            }
        }
    }
    let spare = words * 64 - width;
    if spare > 0 {
        for row in wide.chunks_mut(words) {
            row[words - 1] &= u64::MAX >> spare;
        }
    }
    let mut grown = vec![0u64; wide.len()];
    for row in 0..height {
        for source in row.saturating_sub(margin)..=(row + margin).min(height - 1) {
            for word in 0..words {
                grown[row * words + word] |= wide[source * words + word];
            }
        }
    }
    grown
}
