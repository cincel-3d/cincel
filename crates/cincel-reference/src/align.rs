//! Finds the shift of the model silhouette that overlaps the art best, coarse to fine, so shape
//! errors are measured apart from where the model happens to sit.

use crate::mask::Mask;

/// Side of the coarse search image, in pixels.
const COARSE_SIDE: usize = 128;

/// Shift `[columns, rows]` (at most `max_shift` each way) that maximizes the overlap of `model`
/// moved by it with `reference`. Both masks must have the same size.
pub fn best_shift(reference: &Mask, model: &Mask, max_shift: i64) -> [i64; 2] {
    let factor = (COARSE_SIDE as f64 / reference.width.max(reference.height) as f64).min(1.0);
    let step = (1.0 / factor).round().max(1.0) as i64;
    let coarse = if step > 1 {
        let shift = search(&reference.resample(factor), &model.resample(factor), [0, 0], max_shift / step + 1);
        [shift[0] * step, shift[1] * step]
    } else {
        [0, 0]
    };
    let radius = if step > 1 { step } else { max_shift };
    search(reference, model, coarse, radius)
}

fn search(reference: &Mask, model: &Mask, around: [i64; 2], radius: i64) -> [i64; 2] {
    let inside: Vec<(i64, i64)> = (0..model.height)
        .flat_map(|row| (0..model.width).map(move |column| (column, row)))
        .filter(|&(column, row)| model.get(column, row))
        .map(|(column, row)| (column as i64, row as i64))
        .collect();
    let mut best = (usize::MIN, i64::MAX, around);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let shift = [around[0] + dx, around[1] + dy];
            let overlap =
                inside.iter().filter(|(column, row)| reference.get_signed(column + shift[0], row + shift[1])).count();
            // Ties go to the smallest shift, so a symmetric part does not wander.
            let distance = shift[0].abs() + shift[1].abs();
            if overlap > best.0 || (overlap == best.0 && distance < best.1) {
                best = (overlap, distance, shift);
            }
        }
    }
    best.2
}

/// `mask` moved by `shift`; pixels leaving the image are dropped.
pub fn shifted(mask: &Mask, shift: [i64; 2]) -> Mask {
    let mut moved = Mask::new(mask.width, mask.height);
    moved.paste(mask, shift);
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_known_offset() {
        let reference = Mask::from_fn(300, 300, |c, r| (100..180).contains(&c) && (90..140).contains(&r));
        let model = Mask::from_fn(300, 300, |c, r| (93..173).contains(&c) && (95..145).contains(&r));
        assert_eq!(best_shift(&reference, &model, 30), [7, -5]);
    }
}
