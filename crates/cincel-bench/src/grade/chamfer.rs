//! Symmetric Chamfer distance between two surfaces, from area-weighted point samples and a k-d tree
//! nearest-neighbour search.

use crate::check::{cross, sub};
use crate::mesh::TriMesh;
use crate::random::Random;

pub const SAMPLES: usize = 20_000;
const SEED: u64 = 0xC4A3_F3E2;

pub fn sample(mesh: &TriMesh, count: usize) -> Vec<[f64; 3]> {
    let areas: Vec<f64> = (0..mesh.triangles.len())
        .map(|triangle| {
            let [a, b, c] = mesh.corners(triangle);
            let normal = cross(sub(b, a), sub(c, a));
            (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt() / 2.0
        })
        .collect();
    let cumulative: Vec<f64> = areas
        .iter()
        .scan(0.0, |total, area| {
            *total += area;
            Some(*total)
        })
        .collect();
    let total = *cumulative.last().unwrap_or(&0.0);
    if total <= 0.0 {
        return Vec::new();
    }
    let mut random = Random::new(SEED);
    (0..count)
        .map(|_| {
            let target = random.range(0.0, total);
            let triangle = cumulative.partition_point(|&sum| sum < target).min(areas.len() - 1);
            let [a, b, c] = mesh.corners(triangle);
            let (mut s, mut t) = (random.range(0.0, 1.0), random.range(0.0, 1.0));
            if s + t > 1.0 {
                (s, t) = (1.0 - s, 1.0 - t);
            }
            std::array::from_fn(|axis| a[axis] + s * (b[axis] - a[axis]) + t * (c[axis] - a[axis]))
        })
        .collect()
}

/// Nearest-point lookup over a point cloud: a k-d tree stored in place (each subtree's median sits
/// in the middle of its slice), so lookups stay fast however far a point is from the cloud.
struct Index {
    points: Vec<[f64; 3]>,
}

impl Index {
    fn new(points: &[[f64; 3]]) -> Self {
        let mut points = points.to_vec();
        Self::build(&mut points, 0);
        Self { points }
    }

    fn build(points: &mut [[f64; 3]], axis: usize) {
        if points.len() <= 1 {
            return;
        }
        let middle = points.len() / 2;
        points.select_nth_unstable_by(middle, |a, b| a[axis].total_cmp(&b[axis]));
        let (below, above) = points.split_at_mut(middle);
        Self::build(below, (axis + 1) % 3);
        Self::build(&mut above[1..], (axis + 1) % 3);
    }

    fn nearest(&self, point: &[f64; 3]) -> f64 {
        let mut best = f64::INFINITY;
        Self::search(&self.points, 0, point, &mut best);
        best.sqrt()
    }

    /// Visits the side of the split holding `point` first, and the other side only when the
    /// splitting plane is closer than the best squared distance so far.
    fn search(points: &[[f64; 3]], axis: usize, point: &[f64; 3], best: &mut f64) {
        if points.is_empty() {
            return;
        }
        let middle = points.len() / 2;
        let split = points[middle];
        let distance = (0..3).map(|i| (split[i] - point[i]).powi(2)).sum::<f64>();
        *best = best.min(distance);
        let offset = point[axis] - split[axis];
        let (near, far) = if offset < 0.0 {
            (&points[..middle], &points[middle + 1..])
        } else {
            (&points[middle + 1..], &points[..middle])
        };
        let next = (axis + 1) % 3;
        Self::search(near, next, point, best);
        if offset * offset < *best {
            Self::search(far, next, point, best);
        }
    }
}

/// Mean of the two directed mean nearest distances, in model units.
pub fn chamfer(first: &[[f64; 3]], second: &[[f64; 3]]) -> f64 {
    if first.is_empty() || second.is_empty() {
        return f64::INFINITY;
    }
    let directed = |from: &[[f64; 3]], to: &[[f64; 3]]| {
        let index = Index::new(to);
        from.iter().map(|point| index.nearest(point)).sum::<f64>() / from.len() as f64
    };
    (directed(first, second) + directed(second, first)) / 2.0
}
