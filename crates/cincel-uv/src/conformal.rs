//! Least squares conformal maps (Lévy et al. 2002): flattens a disk-shaped chart so every triangle
//! keeps its angles as well as possible. Two boundary vertices far apart are pinned; the rest
//! follows from one sparse least-squares solve.

use crate::least_squares::LeastSquares;
use crate::topology::LocalMesh;
use crate::vector::{Vec2, flattened, length, signed_area_2, sub};

/// Triangles with less doubled area than this (in squared model units) carry no shape to keep.
const DEGENERATE_AREA: f64 = 1e-14;

pub(crate) fn conformal(local: &LocalMesh) -> Vec<Vec2> {
    let (first, second) = farthest_boundary_pair(local);
    let span = length(sub(local.positions[second], local.positions[first]));
    let mut pinned: Vec<Option<Vec2>> = vec![None; local.positions.len()];
    pinned[first] = Some([0.0, 0.0]);
    pinned[second] = Some([span, 0.0]);
    let mut column_of = vec![usize::MAX; local.positions.len()];
    let mut columns = 0;
    for vertex in 0..local.positions.len() {
        if pinned[vertex].is_none() {
            column_of[vertex] = columns;
            columns += 2;
        }
    }
    let mut system = LeastSquares::new(columns);
    let mut targets = Vec::new();
    for triangle in &local.triangles {
        add_triangle(&mut system, &mut targets, local, *triangle, &pinned, &column_of);
    }
    let solution = system.prepare().solve(&targets, &vec![0.0; columns]);
    (0..local.positions.len())
        .map(|vertex| pinned[vertex].unwrap_or_else(|| [solution[column_of[vertex]], solution[column_of[vertex] + 1]]))
        .collect()
}

/// The two conformality equations of one triangle: the gradient of v is the gradient of u turned
/// a quarter turn. With e_j the edge opposite corner j, that is Σ(u·ex − v·ey) = 0 and
/// Σ(u·ey + v·ex) = 0, weighted so each triangle counts by its area.
fn add_triangle(
    system: &mut LeastSquares,
    targets: &mut Vec<f64>,
    local: &LocalMesh,
    triangle: [usize; 3],
    pinned: &[Option<Vec2>],
    column_of: &[usize],
) {
    let flat = flattened(triangle.map(|vertex| local.positions[vertex]));
    let doubled_area = signed_area_2(flat[0], flat[1], flat[2]);
    if doubled_area < DEGENERATE_AREA {
        return;
    }
    let weight = 1.0 / doubled_area.sqrt();
    let mut rows = [(Vec::new(), 0.0), (Vec::new(), 0.0)];
    for corner in 0..3 {
        let (next, after) = (flat[(corner + 1) % 3], flat[(corner + 2) % 3]);
        let [ex, ey] = [(after[0] - next[0]) * weight, (after[1] - next[1]) * weight];
        // Coefficients of (u, v) in the two equations.
        let coefficients = [[ex, -ey], [ey, ex]];
        let vertex = triangle[corner];
        for (row, [on_u, on_v]) in rows.iter_mut().zip(coefficients) {
            match pinned[vertex] {
                Some([u, v]) => row.1 -= on_u * u + on_v * v,
                None => row.0.extend([(column_of[vertex], on_u), (column_of[vertex] + 1, on_v)]),
            }
        }
    }
    for (entries, target) in rows {
        system.add_row(entries);
        targets.push(target);
    }
}

/// Two boundary vertices about as far apart as possible: the farthest from any start, then the
/// farthest from that one.
fn farthest_boundary_pair(local: &LocalMesh) -> (usize, usize) {
    let boundary = local.boundary_vertices();
    let candidates = if boundary.len() >= 2 { boundary } else { (0..local.positions.len()).collect() };
    let farthest_from = |origin: usize| {
        *candidates
            .iter()
            .max_by(|a, b| {
                let distance = |vertex: usize| length(sub(local.positions[vertex], local.positions[origin]));
                distance(**a).total_cmp(&distance(**b))
            })
            .unwrap_or(&origin)
    };
    let first = farthest_from(candidates[0]);
    (first, farthest_from(first))
}
