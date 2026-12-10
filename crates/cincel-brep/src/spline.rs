//! A smooth curve through given points: global cubic B-spline interpolation with chord-length
//! parameters and averaged knots (Piegl & Tiller, The NURBS Book, algorithm A9.1). C2 everywhere,
//! so a profile swept along it turns without kinks.

const DEGREE: usize = 3;

/// A clamped B-spline: its degree, knot vector and control points.
pub(crate) struct Spline {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub control: Vec<[f64; 3]>,
}

/// The clamped cubic through `points` (at least two, no two equal in a row). Two or three points
/// give the lowest-degree curve their count allows.
pub(crate) fn interpolate(points: &[[f64; 3]]) -> Result<Spline, String> {
    let count = points.len();
    if count < 2 {
        return Err(format!("{count} points; a smooth path needs at least 2"));
    }
    let degree = DEGREE.min(count - 1);
    let parameters = chord_parameters(points)?;
    let knots = averaged_knots(&parameters, degree);
    let matrix: Vec<Vec<f64>> = parameters.iter().map(|&t| basis_row(&knots, degree, count, t)).collect();
    let control = (0..3)
        .map(|axis| solve(matrix.clone(), points.iter().map(|point| point[axis]).collect()))
        .collect::<Result<Vec<_>, _>>()?;
    let control = (0..count).map(|index| [control[0][index], control[1][index], control[2][index]]).collect();
    Ok(Spline { degree, knots, control })
}

fn chord_parameters(points: &[[f64; 3]]) -> Result<Vec<f64>, String> {
    let lengths: Vec<f64> = points.windows(2).map(|pair| distance(pair[0], pair[1])).collect();
    if let Some(index) = lengths.iter().position(|length| *length <= f64::EPSILON) {
        return Err(format!("points {index} and {} coincide", index + 1));
    }
    let total: f64 = lengths.iter().sum();
    let mut parameters = vec![0.0];
    let mut run = 0.0;
    for length in &lengths {
        run += length;
        parameters.push(run / total);
    }
    Ok(parameters)
}

fn averaged_knots(parameters: &[f64], degree: usize) -> Vec<f64> {
    let count = parameters.len();
    let mut knots = vec![0.0; degree + 1];
    for interior in 1..count - degree {
        knots.push(parameters[interior..interior + degree].iter().sum::<f64>() / degree as f64);
    }
    knots.extend(std::iter::repeat_n(1.0, degree + 1));
    knots
}

/// The values at `t` of every basis function, by Cox–de Boor recursion.
fn basis_row(knots: &[f64], degree: usize, count: usize, t: f64) -> Vec<f64> {
    let span = (degree..count).rev().find(|&index| knots[index] <= t).unwrap_or(degree).min(count - 1);
    let mut values = vec![0.0; count];
    let mut local = vec![0.0; degree + 1];
    local[0] = 1.0;
    for level in 1..=degree {
        let mut saved = 0.0;
        for index in 0..level {
            let right = knots[span + index + 1] - t;
            let left = t - knots[span + 1 + index - level];
            let denominator = right + left;
            let share = if denominator == 0.0 { 0.0 } else { local[index] / denominator };
            local[index] = saved + right * share;
            saved = left * share;
        }
        local[level] = saved;
    }
    for (offset, value) in local.into_iter().enumerate() {
        values[span - degree + offset] = value;
    }
    values
}

/// Gaussian elimination with partial pivoting; the system is small (one row per point).
fn solve(mut matrix: Vec<Vec<f64>>, mut values: Vec<f64>) -> Result<Vec<f64>, String> {
    let size = values.len();
    for column in 0..size {
        let pivot = (column..size)
            .max_by(|&a, &b| matrix[a][column].abs().total_cmp(&matrix[b][column].abs()))
            .unwrap_or(column);
        if matrix[pivot][column].abs() < 1e-12 {
            return Err("the points give a singular interpolation system".into());
        }
        matrix.swap(column, pivot);
        values.swap(column, pivot);
        for row in column + 1..size {
            let factor = matrix[row][column] / matrix[column][column];
            let (above, below) = matrix.split_at_mut(row);
            for (target, source) in below[0][column..].iter_mut().zip(&above[column][column..]) {
                *target -= factor * source;
            }
            values[row] -= factor * values[column];
        }
    }
    let mut solution = vec![0.0; size];
    for row in (0..size).rev() {
        let known: f64 = (row + 1..size).map(|entry| matrix[row][entry] * solution[entry]).sum();
        solution[row] = (values[row] - known) / matrix[row][row];
    }
    Ok(solution)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(degree: usize, knots: &[f64], control: &[[f64; 3]], t: f64) -> [f64; 3] {
        let row = basis_row(knots, degree, control.len(), t);
        [0, 1, 2].map(|axis| row.iter().zip(control).map(|(weight, point)| weight * point[axis]).sum())
    }

    #[test]
    fn the_curve_passes_through_every_point() {
        let points = [[0.0, 0.0, 0.0], [10.0, 5.0, 0.0], [20.0, 0.0, 3.0], [30.0, -4.0, 8.0], [40.0, 0.0, 0.0]];
        let Spline { degree, knots, control } = interpolate(&points).unwrap();
        let parameters = chord_parameters(&points).unwrap();
        for (point, t) in points.iter().zip(parameters) {
            let on_curve = evaluate(degree, &knots, &control, t);
            assert!(distance(*point, on_curve) < 1e-9, "{point:?} vs {on_curve:?}");
        }
    }

    #[test]
    fn repeated_points_are_refused() {
        assert!(interpolate(&[[0.0; 3], [0.0; 3], [1.0, 0.0, 0.0]]).is_err());
    }
}
