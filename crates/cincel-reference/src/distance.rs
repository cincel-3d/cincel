//! Exact Euclidean distance transform (Felzenszwalb & Huttenlocher, 2012): for every pixel, the
//! distance to the nearest pixel of a set, in O(pixels). Contour distances in mm come from this.

use crate::mask::Mask;

/// Distance in pixels from each pixel to the nearest `true` pixel of `targets` (infinite if none).
pub fn distance_to(targets: &Mask) -> Vec<f64> {
    let (width, height) = (targets.width, targets.height);
    let mut squared: Vec<f64> =
        targets.pixels().iter().map(|inside| if *inside { 0.0 } else { f64::INFINITY }).collect();
    let mut buffer = Buffers::new(width.max(height));
    for column in 0..width {
        let line: Vec<f64> = (0..height).map(|row| squared[row * width + column]).collect();
        let transformed = buffer.transform(&line);
        for row in 0..height {
            squared[row * width + column] = transformed[row];
        }
    }
    for row in 0..height {
        let transformed = buffer.transform(&squared[row * width..(row + 1) * width]);
        squared[row * width..(row + 1) * width].copy_from_slice(&transformed);
    }
    squared.into_iter().map(f64::sqrt).collect()
}

/// Scratch space for the 1-D lower envelope of parabolas.
struct Buffers {
    vertices: Vec<usize>,
    boundaries: Vec<f64>,
}

impl Buffers {
    fn new(length: usize) -> Self {
        Self { vertices: vec![0; length], boundaries: vec![0.0; length + 1] }
    }

    fn transform(&mut self, values: &[f64]) -> Vec<f64> {
        let finite: Vec<usize> = (0..values.len()).filter(|&index| values[index].is_finite()).collect();
        if finite.is_empty() {
            return vec![f64::INFINITY; values.len()];
        }
        let mut count = 0;
        self.vertices[0] = finite[0];
        self.boundaries[0] = f64::NEG_INFINITY;
        self.boundaries[1] = f64::INFINITY;
        for &index in &finite[1..] {
            let mut crossing = self.intersection(values, index, count);
            while crossing <= self.boundaries[count] {
                count -= 1;
                crossing = self.intersection(values, index, count);
            }
            count += 1;
            self.vertices[count] = index;
            self.boundaries[count] = crossing;
            self.boundaries[count + 1] = f64::INFINITY;
        }
        let mut result = vec![0.0; values.len()];
        let mut envelope = 0;
        for (position, slot) in result.iter_mut().enumerate() {
            while self.boundaries[envelope + 1] < position as f64 {
                envelope += 1;
            }
            let vertex = self.vertices[envelope];
            let offset = position as f64 - vertex as f64;
            *slot = offset * offset + values[vertex];
        }
        result
    }

    fn intersection(&self, values: &[f64], index: usize, envelope: usize) -> f64 {
        let vertex = self.vertices[envelope];
        let (q, v) = (index as f64, vertex as f64);
        ((values[index] + q * q) - (values[vertex] + v * v)) / (2.0 * (q - v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_brute_force() {
        let targets = Mask::from_fn(9, 7, |c, r| (c, r) == (2, 1) || (c, r) == (7, 5));
        let distances = distance_to(&targets);
        for row in 0..7 {
            for column in 0..9 {
                let brute = [(2.0, 1.0), (7.0, 5.0)]
                    .iter()
                    .map(|(x, y): &(f64, f64)| ((column as f64 - x).powi(2) + (row as f64 - y).powi(2)).sqrt())
                    .fold(f64::INFINITY, f64::min);
                assert!((distances[row * 9 + column] - brute).abs() < 1e-9, "({column},{row})");
            }
        }
    }
}
