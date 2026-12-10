//! Thins strokes to one-pixel center lines (Zhang–Suen), so a line's pixel count is its length
//! and a thick ink stroke counts the same as a thin rendered outline; measures those lines.

use crate::mask::Mask;

/// Neighbour offsets clockwise from north: P2, P3, … P9 in Zhang and Suen's naming.
const NEIGHBOURS: [[i64; 2]; 8] = [[0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1]];

pub fn thinned(mask: &Mask) -> Mask {
    let mut current = mask.clone();
    loop {
        let removed_first = thinning_pass(&mut current, Pass::First);
        let removed_second = thinning_pass(&mut current, Pass::Second);
        if removed_first + removed_second == 0 {
            return current;
        }
    }
}

/// Length in pixels of the one-pixel lines labelled `label` in `labels`: each step to a
/// neighbour counts 1 straight and √2 diagonal, and a diagonal is skipped when a straight
/// two-step path already joins the same pixels (otherwise staircases count double).
pub fn line_length(labels: &[u32], width: usize, label: u32) -> f64 {
    let height = labels.len() / width;
    let is_on = |column: i64, row: i64| {
        column >= 0
            && row >= 0
            && (column as usize) < width
            && (row as usize) < height
            && labels[row as usize * width + column as usize] == label
    };
    let mut length = 0.0;
    for (index, _) in labels.iter().enumerate().filter(|(_, value)| **value == label) {
        let (column, row) = ((index % width) as i64, (index / width) as i64);
        length += [is_on(column + 1, row), is_on(column, row + 1)].iter().filter(|on| **on).count() as f64;
        for dx in [-1, 1] {
            let joined_straight = is_on(column + dx, row) || is_on(column, row + 1);
            if is_on(column + dx, row + 1) && !joined_straight {
                length += std::f64::consts::SQRT_2;
            }
        }
    }
    length
}

#[derive(Clone, Copy)]
enum Pass {
    /// Peels south-east boundary points and north-west corners.
    First,
    /// Peels north-west boundary points and south-east corners.
    Second,
}

/// Removes every pixel the pass allows, judged on the mask as it was before the pass.
fn thinning_pass(mask: &mut Mask, pass: Pass) -> usize {
    let mut doomed = Vec::new();
    for row in 0..mask.height {
        for column in 0..mask.width {
            if mask.get(column, row) && is_removable(mask, column, row, pass) {
                doomed.push((column, row));
            }
        }
    }
    for &(column, row) in &doomed {
        mask.set(column, row, false);
    }
    doomed.len()
}

fn is_removable(mask: &Mask, column: usize, row: usize, pass: Pass) -> bool {
    let around = NEIGHBOURS.map(|[dx, dy]| mask.get_signed(column as i64 + dx, row as i64 + dy));
    let set_neighbours = around.iter().filter(|on| **on).count();
    // Fewer than 2 would erase a line end; more than 6 would dig into a solid area.
    if !(2..=6).contains(&set_neighbours) {
        return false;
    }
    let off_to_on = (0..8).filter(|&index| !around[index] && around[(index + 1) % 8]).count();
    if off_to_on != 1 {
        return false; // the pixel joins two branches: removing it would break the line
    }
    let [north, _, east, _, south, _, west, _] = around;
    match pass {
        Pass::First => !(north && east && south) && !(east && south && west),
        Pass::Second => !(north && east && west) && !(north && south && west),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thick_bar_becomes_a_one_pixel_line_of_the_same_length() {
        let bar = Mask::from_fn(40, 9, |column, row| (5..35).contains(&column) && (2..7).contains(&row));
        let line = thinned(&bar);
        let rows: Vec<usize> = (0..9).filter(|&row| (0..40).any(|column| line.get(column, row))).collect();
        assert_eq!(rows.len(), 1, "one row left, got {rows:?}");
        assert!((24..=30).contains(&line.count()), "length {}", line.count());
    }

    #[test]
    fn diagonal_lines_measure_their_true_length() {
        let diagonal = Mask::from_fn(30, 30, |column, row| column == row);
        let labels: Vec<u32> = diagonal.pixels().iter().map(|on| u32::from(*on)).collect();
        let expected = 29.0 * std::f64::consts::SQRT_2;
        assert!((line_length(&labels, 30, 1) - expected).abs() < 0.01, "{}", line_length(&labels, 30, 1));
    }
}
