//! Sparse Cholesky factorization for the unwrappers' normal equations. Unknowns are renumbered
//! by reverse Cuthill–McKee so a mesh's matrix becomes a narrow band, then factored in envelope
//! (skyline) form: each row stores only from its first nonzero to the diagonal, and every inner
//! product runs over contiguous memory. One factorization serves many right-hand sides, which is
//! what makes as-rigid-as-possible iterations cheap.

use std::collections::{BTreeMap, VecDeque};

/// A symmetric matrix being assembled: lower triangle only, row → column → value.
pub(crate) struct SymmetricBuilder {
    rows: Vec<BTreeMap<usize, f64>>,
}

impl SymmetricBuilder {
    pub fn new(size: usize) -> Self {
        Self { rows: vec![BTreeMap::new(); size] }
    }

    /// Adds `value` at (row, column) and, implicitly, at (column, row).
    pub fn add(&mut self, row: usize, column: usize, value: f64) {
        let (high, low) = (row.max(column), row.min(column));
        *self.rows[high].entry(low).or_insert(0.0) += value;
    }

    pub fn factor(self) -> Option<Factor> {
        let order = reverse_cuthill_mckee(&self.rows);
        let mut position = vec![0; order.len()];
        for (new, &old) in order.iter().enumerate() {
            position[old] = new;
        }
        let mut permuted: Vec<Vec<(usize, f64)>> = vec![Vec::new(); order.len()];
        for (old_row, columns) in self.rows.iter().enumerate() {
            for (&old_column, &value) in columns {
                let (a, b) = (position[old_row], position[old_column]);
                permuted[a.max(b)].push((a.min(b), value));
            }
        }
        Factor::of(permuted, position)
    }
}

pub(crate) struct Factor {
    /// First stored column of each row.
    first: Vec<usize>,
    /// Start of each row in `values`; row i holds columns first[i]..=i.
    starts: Vec<usize>,
    values: Vec<f64>,
    /// New index of each original unknown.
    position: Vec<usize>,
}

impl Factor {
    fn of(rows: Vec<Vec<(usize, f64)>>, position: Vec<usize>) -> Option<Self> {
        let size = rows.len();
        let first: Vec<usize> = rows
            .iter()
            .enumerate()
            .map(|(row, entries)| entries.iter().map(|e| e.0).min().unwrap_or(row).min(row))
            .collect();
        let mut starts = Vec::with_capacity(size + 1);
        let mut total = 0;
        for (row, first_column) in first.iter().enumerate() {
            starts.push(total);
            total += row - first_column + 1;
        }
        starts.push(total);
        let mut values = vec![0.0; total];
        for (row, entries) in rows.iter().enumerate() {
            for &(column, value) in entries {
                values[starts[row] + column - first[row]] += value;
            }
        }
        let mut factor = Self { first, starts, values, position };
        factor.decompose().then_some(factor)
    }

    /// In-place L·Lᵀ; false if the matrix is not positive definite.
    fn decompose(&mut self) -> bool {
        for row in 0..self.first.len() {
            let row_first = self.first[row];
            for column in row_first..=row {
                let shared = row_first.max(self.first[column]);
                let row_part =
                    &self.values[self.starts[row] + shared - row_first..self.starts[row] + column - row_first];
                let column_part = &self.values[self.starts[column] + shared - self.first[column]
                    ..self.starts[column] + column - self.first[column]];
                let sum: f64 = row_part.iter().zip(column_part).map(|(a, b)| a * b).sum();
                let index = self.starts[row] + column - row_first;
                if column == row {
                    let pivot = self.values[index] - sum;
                    if pivot <= 0.0 || !pivot.is_finite() {
                        return false;
                    }
                    self.values[index] = pivot.sqrt();
                } else {
                    let diagonal = self.values[self.starts[column + 1] - 1];
                    self.values[index] = (self.values[index] - sum) / diagonal;
                }
            }
        }
        true
    }

    /// x with A·x = right_side, both in the original numbering.
    pub fn solve(&self, right_side: &[f64]) -> Vec<f64> {
        let size = self.first.len();
        let mut work = vec![0.0; size];
        for (old, value) in right_side.iter().enumerate() {
            work[self.position[old]] = *value;
        }
        for row in 0..size {
            let start = self.starts[row];
            let length = row - self.first[row];
            let sum: f64 =
                self.values[start..start + length].iter().zip(&work[self.first[row]..row]).map(|(a, b)| a * b).sum();
            work[row] = (work[row] - sum) / self.values[start + length];
        }
        for row in (0..size).rev() {
            let start = self.starts[row];
            let length = row - self.first[row];
            work[row] /= self.values[start + length];
            let value = work[row];
            for (offset, entry) in self.values[start..start + length].iter().enumerate() {
                work[self.first[row] + offset] -= entry * value;
            }
        }
        self.position.iter().map(|&new| work[new]).collect()
    }
}

/// Bandwidth-reducing order: breadth-first from a far-out unknown, neighbours by rising degree,
/// then reversed (which shrinks the envelope further).
fn reverse_cuthill_mckee(rows: &[BTreeMap<usize, f64>]) -> Vec<usize> {
    let size = rows.len();
    let mut neighbours: Vec<Vec<usize>> = vec![Vec::new(); size];
    for (row, columns) in rows.iter().enumerate() {
        for &column in columns.keys().filter(|column| **column != row) {
            neighbours[row].push(column);
            neighbours[column].push(row);
        }
    }
    let mut placed = vec![false; size];
    let mut order = Vec::with_capacity(size);
    for seed in 0..size {
        if placed[seed] {
            continue;
        }
        let start = farthest_from(farthest_from(seed, &neighbours), &neighbours);
        let mut queue = VecDeque::from([start]);
        placed[start] = true;
        while let Some(node) = queue.pop_front() {
            order.push(node);
            let mut next: Vec<usize> = neighbours[node].iter().copied().filter(|n| !placed[*n]).collect();
            next.sort_by_key(|n| neighbours[*n].len());
            next.dedup();
            for n in next {
                placed[n] = true;
                queue.push_back(n);
            }
        }
    }
    order.reverse();
    order
}

/// The last unknown a breadth-first search from `start` reaches.
fn farthest_from(start: usize, neighbours: &[Vec<usize>]) -> usize {
    let mut seen = vec![false; neighbours.len()];
    let mut queue = VecDeque::from([start]);
    seen[start] = true;
    let mut last = start;
    while let Some(node) = queue.pop_front() {
        last = node;
        for &n in &neighbours[node] {
            if !seen[n] {
                seen[n] = true;
                queue.push_back(n);
            }
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_a_small_positive_definite_system() {
        // [4 1 0; 1 3 1; 0 1 2] x = [1 2 3]
        let mut builder = SymmetricBuilder::new(3);
        for (row, column, value) in [(0, 0, 4.0), (1, 0, 1.0), (1, 1, 3.0), (2, 1, 1.0), (2, 2, 2.0)] {
            builder.add(row, column, value);
        }
        let x = builder.factor().unwrap().solve(&[1.0, 2.0, 3.0]);
        let product = [4.0 * x[0] + x[1], x[0] + 3.0 * x[1] + x[2], x[1] + 2.0 * x[2]];
        for (got, want) in product.iter().zip([1.0, 2.0, 3.0]) {
            assert!((got - want).abs() < 1e-12, "{x:?}");
        }
    }
}
