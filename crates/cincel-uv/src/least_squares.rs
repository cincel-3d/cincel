//! Sparse linear least squares for the unwrappers: the equations' left sides are added one row at
//! a time, then `prepare` factors the normal equations AᵀA once (sparse Cholesky) so any number
//! of right sides solve cheaply. Should the factorization fail (a chart whose degenerate triangles
//! leave it loose), Jacobi-preconditioned conjugate gradients take over.

use crate::cholesky::{Factor, SymmetricBuilder};

/// Conjugate gradients stop when the residual has shrunk by this factor…
const RELATIVE_TOLERANCE: f64 = 1e-12;
/// …or after this many iterations per unknown.
const ITERATIONS_PER_UNKNOWN: usize = 4;
const MIN_ITERATIONS: usize = 200;

pub(crate) struct LeastSquares {
    columns: usize,
    rows: Vec<Vec<(usize, f64)>>,
}

pub(crate) struct Solver {
    system: LeastSquares,
    factor: Option<Factor>,
}

impl LeastSquares {
    pub fn new(columns: usize) -> Self {
        Self { columns, rows: Vec::new() }
    }

    /// Adds the left side Σ value·x[column] of the next equation.
    pub fn add_row(&mut self, entries: Vec<(usize, f64)>) {
        self.rows.push(entries);
    }

    pub fn prepare(self) -> Solver {
        let mut normal = SymmetricBuilder::new(self.columns);
        for row in &self.rows {
            for &(a, value_a) in row {
                // Each pair of columns once (the larger first); the builder mirrors it.
                for &(b, value_b) in row.iter().filter(|(b, _)| *b <= a) {
                    normal.add(a, b, value_a * value_b);
                }
            }
        }
        let factor = normal.factor();
        Solver { system: self, factor }
    }

    fn transposed_times(&self, values: &[f64]) -> Vec<f64> {
        let mut result = vec![0.0; self.columns];
        for (row, value) in self.rows.iter().zip(values) {
            for &(column, entry) in row {
                result[column] += entry * value;
            }
        }
        result
    }

    /// AᵀA·x, as Aᵀ(A·x).
    fn normal_times(&self, values: &[f64]) -> Vec<f64> {
        let row_values: Vec<f64> =
            self.rows.iter().map(|row| row.iter().map(|&(column, entry)| entry * values[column]).sum()).collect();
        self.transposed_times(&row_values)
    }
}

impl Solver {
    /// The x minimizing |Ax − targets|²; `initial` seeds the iterative fallback.
    pub fn solve(&self, targets: &[f64], initial: &[f64]) -> Vec<f64> {
        let right_side = self.system.transposed_times(targets);
        match &self.factor {
            Some(factor) => factor.solve(&right_side),
            None => self.conjugate_gradients(&right_side, initial),
        }
    }

    fn conjugate_gradients(&self, right_side: &[f64], initial: &[f64]) -> Vec<f64> {
        let system = &self.system;
        let mut solution = initial.to_vec();
        let preconditioner: Vec<f64> =
            column_norms(system).iter().map(|norm| 1.0 / norm.max(f64::MIN_POSITIVE)).collect();
        let product = system.normal_times(&solution);
        let mut residual: Vec<f64> = right_side.iter().zip(&product).map(|(b, ax)| b - ax).collect();
        let mut preconditioned: Vec<f64> = residual.iter().zip(&preconditioner).map(|(r, p)| r * p).collect();
        let mut direction = preconditioned.clone();
        let mut alignment = dot(&residual, &preconditioned);
        let threshold = RELATIVE_TOLERANCE * dot(right_side, right_side).max(f64::MIN_POSITIVE);
        for _ in 0..(system.columns * ITERATIONS_PER_UNKNOWN).max(MIN_ITERATIONS) {
            if dot(&residual, &residual) <= threshold {
                break;
            }
            let pushed = system.normal_times(&direction);
            let curvature = dot(&direction, &pushed);
            if curvature <= 0.0 {
                break;
            }
            let step = alignment / curvature;
            for index in 0..system.columns {
                solution[index] += step * direction[index];
                residual[index] -= step * pushed[index];
                preconditioned[index] = residual[index] * preconditioner[index];
            }
            let next_alignment = dot(&residual, &preconditioned);
            let blend = next_alignment / alignment;
            alignment = next_alignment;
            for index in 0..system.columns {
                direction[index] = preconditioned[index] + blend * direction[index];
            }
        }
        solution
    }
}

fn column_norms(system: &LeastSquares) -> Vec<f64> {
    let mut norms = vec![0.0; system.columns];
    for row in &system.rows {
        for &(column, value) in row {
            norms[column] += value * value;
        }
    }
    norms
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_overdetermined_line_fit_is_exact_when_the_points_agree() {
        // y = 2x + 1 sampled at four points: unknowns slope and offset.
        let mut system = LeastSquares::new(2);
        let xs = [0.0, 1.0, 2.0, 3.0];
        for x in xs {
            system.add_row(vec![(0, x), (1, 1.0)]);
        }
        let targets: Vec<f64> = xs.iter().map(|x| 2.0 * x + 1.0).collect();
        let solver = system.prepare();
        let solution = solver.solve(&targets, &[0.0, 0.0]);
        assert!((solution[0] - 2.0).abs() < 1e-9 && (solution[1] - 1.0).abs() < 1e-9, "{solution:?}");
        let fallback = solver.conjugate_gradients(&solver.system.transposed_times(&targets), &[0.0, 0.0]);
        assert!((fallback[0] - 2.0).abs() < 1e-9, "{fallback:?}");
    }
}
