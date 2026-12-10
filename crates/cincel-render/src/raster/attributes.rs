//! Per-triangle interpolation of depth and normal: each attribute is an affine function of the
//! sample position, set up once per triangle and evaluated once per covered row segment.

use super::edge::EdgeFunction;
use super::span::{Ramp, SegmentRamps};

/// Values at the three corners, in the order of the edges opposite them.
pub(super) struct CornerAttributes {
    pub depths: [f32; 3],
    pub normals: [[f32; 3]; 3],
}

/// `value(column, row) = at_origin + column * per_column + row * per_row`, in f64 so that long
/// rows far from the origin keep full f32 precision.
#[derive(Clone, Copy)]
struct Plane {
    at_origin: f64,
    per_column: f64,
    per_row: f64,
}

impl Plane {
    /// Edge value k is proportional to the barycentric weight of corner k.
    fn new(edges: &[EdgeFunction; 3], corner_values: [f32; 3], inverse_doubled_area: f64) -> Self {
        let weighted = |edge_term: fn(&EdgeFunction) -> i64| {
            let sum: f64 =
                (0..3).map(|corner| f64::from(corner_values[corner]) * edge_term(&edges[corner]) as f64).sum();
            sum * inverse_doubled_area
        };
        Self {
            at_origin: weighted(|edge| edge.at_origin),
            per_column: weighted(|edge| edge.step_x),
            per_row: weighted(|edge| edge.step_y),
        }
    }

    fn ramp_from(&self, column: i64, row: i64) -> Ramp {
        let at_start = self.at_origin + column as f64 * self.per_column + row as f64 * self.per_row;
        Ramp { at_start: at_start as f32, per_sample: self.per_column as f32 }
    }
}

pub(super) struct AttributePlanes {
    depth: Plane,
    normal: [Plane; 3],
}

impl AttributePlanes {
    /// `doubled_area` is the (positive) edge-function area of the triangle.
    pub fn new(edges: &[EdgeFunction; 3], corners: &CornerAttributes, doubled_area: i64) -> Self {
        let inverse = 1.0 / doubled_area as f64;
        let [first, second, third] = corners.normals;
        Self {
            depth: Plane::new(edges, corners.depths, inverse),
            normal: std::array::from_fn(|axis| Plane::new(edges, [first[axis], second[axis], third[axis]], inverse)),
        }
    }

    /// Ramps along `row` starting at `column`, both counted from the triangle's first sample.
    pub fn segment(&self, column: i64, row: i64) -> SegmentRamps {
        SegmentRamps {
            depth: self.depth.ramp_from(column, row),
            normal: self.normal.each_ref().map(|plane| plane.ramp_from(column, row)),
        }
    }
}
