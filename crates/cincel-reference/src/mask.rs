//! A binary image: which pixels belong to the object. Row-major, row 0 at the top.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    pixels: Vec<bool>,
}

/// Inclusive-exclusive pixel rectangle: columns `left..right`, rows `top..bottom`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelBox {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl PixelBox {
    pub fn width(&self) -> usize {
        self.right - self.left
    }

    pub fn height(&self) -> usize {
        self.bottom - self.top
    }

    pub fn center(&self) -> [f64; 2] {
        [(self.left + self.right) as f64 / 2.0, (self.top + self.bottom) as f64 / 2.0]
    }

    pub fn union(&self, other: &PixelBox) -> PixelBox {
        PixelBox {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

impl Mask {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, pixels: vec![false; width * height] }
    }

    pub fn from_fn(width: usize, height: usize, inside: impl Fn(usize, usize) -> bool) -> Self {
        let pixels = (0..height)
            .flat_map(|row| (0..width).map(move |column| (column, row)))
            .map(|(c, r)| inside(c, r))
            .collect();
        Self { width, height, pixels }
    }

    pub fn get(&self, column: usize, row: usize) -> bool {
        self.pixels[row * self.width + column]
    }

    /// Out-of-range coordinates read as empty, which simplifies neighbour checks at the border.
    pub fn get_signed(&self, column: i64, row: i64) -> bool {
        column >= 0
            && row >= 0
            && (column as usize) < self.width
            && (row as usize) < self.height
            && self.get(column as usize, row as usize)
    }

    pub fn set(&mut self, column: usize, row: usize, value: bool) {
        self.pixels[row * self.width + column] = value;
    }

    pub fn count(&self) -> usize {
        self.pixels.iter().filter(|pixel| **pixel).count()
    }

    pub fn pixels(&self) -> &[bool] {
        &self.pixels
    }

    pub fn bounds(&self) -> Option<PixelBox> {
        let mut found: Option<PixelBox> = None;
        for row in 0..self.height {
            for column in 0..self.width {
                if self.get(column, row) {
                    let pixel = PixelBox { left: column, top: row, right: column + 1, bottom: row + 1 };
                    found = Some(found.map_or(pixel, |bounds| bounds.union(&pixel)));
                }
            }
        }
        found
    }

    /// Pixels inside the object with at least one 4-neighbour outside it.
    pub fn boundary(&self) -> Mask {
        Mask::from_fn(self.width, self.height, |column, row| {
            let (c, r) = (column as i64, row as i64);
            self.get(column, row)
                && !(self.get_signed(c - 1, r)
                    && self.get_signed(c + 1, r)
                    && self.get_signed(c, r - 1)
                    && self.get_signed(c, r + 1))
        })
    }

    pub fn combine(&self, other: &Mask, rule: impl Fn(bool, bool) -> bool) -> Mask {
        assert_eq!((self.width, self.height), (other.width, other.height), "masks must have the same size");
        Mask {
            width: self.width,
            height: self.height,
            pixels: self.pixels.iter().zip(&other.pixels).map(|(a, b)| rule(*a, *b)).collect(),
        }
    }

    /// Copies `source` so that its pixel (0, 0) lands at `offset` in this mask; pixels falling outside are dropped.
    pub fn paste(&mut self, source: &Mask, offset: [i64; 2]) {
        for row in 0..source.height {
            for column in 0..source.width {
                let (x, y) = (column as i64 + offset[0], row as i64 + offset[1]);
                if source.get(column, row)
                    && x >= 0
                    && y >= 0
                    && (x as usize) < self.width
                    && (y as usize) < self.height
                {
                    self.set(x as usize, y as usize, true);
                }
            }
        }
    }

    pub fn crop(&self, area: PixelBox) -> Mask {
        Mask::from_fn(area.width(), area.height(), |column, row| self.get(area.left + column, area.top + row))
    }

    /// Resampling where a target pixel is set when any source pixel it covers is set: keeps
    /// one-pixel lines that `resample` would drop.
    pub fn resample_any(&self, factor: f64) -> Mask {
        if factor >= 1.0 {
            return self.clone();
        }
        let width = ((self.width as f64 * factor).round() as usize).max(1);
        let height = ((self.height as f64 * factor).round() as usize).max(1);
        let mut target = Mask::new(width, height);
        for row in 0..self.height {
            for column in 0..self.width {
                if self.get(column, row) {
                    let x = ((column as f64 * factor) as usize).min(width - 1);
                    let y = ((row as f64 * factor) as usize).min(height - 1);
                    target.set(x, y, true);
                }
            }
        }
        target
    }

    /// Area resampling by `factor` (< 1 shrinks): a target pixel is inside when at least half of
    /// the source area it covers is inside, so thin parts survive as long as they are half a pixel wide.
    pub fn resample(&self, factor: f64) -> Mask {
        let width = ((self.width as f64 * factor).round() as usize).max(1);
        let height = ((self.height as f64 * factor).round() as usize).max(1);
        let (scale_x, scale_y) = (self.width as f64 / width as f64, self.height as f64 / height as f64);
        Mask::from_fn(width, height, |column, row| {
            let (left, right) = (column as f64 * scale_x, (column + 1) as f64 * scale_x);
            let (top, bottom) = (row as f64 * scale_y, (row + 1) as f64 * scale_y);
            coverage(self, left, top, right, bottom) >= 0.5
        })
    }
}

/// Fraction of the rectangle covered by inside pixels, weighting partially covered pixels.
fn coverage(mask: &Mask, left: f64, top: f64, right: f64, bottom: f64) -> f64 {
    let mut inside = 0.0;
    for row in top.floor() as usize..(bottom.ceil() as usize).min(mask.height) {
        let vertical = (bottom.min(row as f64 + 1.0) - top.max(row as f64)).max(0.0);
        for column in left.floor() as usize..(right.ceil() as usize).min(mask.width) {
            if mask.get(column, row) {
                inside += vertical * (right.min(column as f64 + 1.0) - left.max(column as f64)).max(0.0);
            }
        }
    }
    inside / ((right - left) * (bottom - top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_of_a_square_is_its_ring() {
        let square = Mask::from_fn(5, 5, |c, r| (1..4).contains(&c) && (1..4).contains(&r));
        assert_eq!(square.boundary().count(), 8);
    }

    #[test]
    fn halving_keeps_a_two_pixel_line() {
        let line = Mask::from_fn(8, 8, |_, r| r == 2 || r == 3);
        assert_eq!(line.resample(0.5).count(), 4);
    }
}
