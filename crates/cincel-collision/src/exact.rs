//! Boxes, spheres, cylinders and cones as exact physics shapes: engines collide with the true round
//! surface, not its facets, and a box costs one shape. Only when the graph's transforms keep the
//! shape what it is: a sheared box or a squashed sphere falls back to a convex hull.

use cincel_graph::Affine;
use cincel_graph::{AxisKey, Primitive, values};
use cincel_scene::CollisionShape;

/// Relative tolerance for "these axes are square to each other" and "these lengths are equal".
const SQUARENESS: f64 = 1e-9;

/// The exact shape of `primitive` placed by `placement`, if one exists.
pub(crate) fn exact_shape(primitive: &Primitive, placement: &Affine) -> Option<CollisionShape> {
    let columns = [0, 1, 2].map(|index| placement.column(index));
    let lengths = columns.map(length);
    if !are_square(&columns, &lengths) {
        return None;
    }
    let center = placement.apply([0.0; 3]);
    match primitive {
        Primitive::Box { size } => {
            let size = values(*size);
            Some(CollisionShape::Box {
                center,
                axes: right_handed(columns.map(normalized), 2),
                size: [0, 1, 2].map(|axis| size[axis] * lengths[axis]),
            })
        }
        Primitive::Sphere { radius } => {
            let is_round = is_equal(lengths[0], lengths[1]) && is_equal(lengths[1], lengths[2]);
            is_round.then(|| CollisionShape::Sphere { center, radius: radius.0 * lengths[0] })
        }
        Primitive::Cylinder { radius_bottom, radius_top, height, axis } => {
            let along = match axis {
                AxisKey::X => 0,
                AxisKey::Y => 1,
                AxisKey::Z => 2,
            };
            let [first, second] = [(along + 1) % 3, (along + 2) % 3];
            if !is_equal(lengths[first], lengths[second]) {
                return None;
            }
            // Local Z must stay the bottom-to-top direction (it matters for cones); a mirror flips
            // a radial axis instead, which a round section does not notice.
            let axes =
                right_handed([normalized(columns[first]), normalized(columns[second]), normalized(columns[along])], 0);
            let radial = lengths[first];
            Some(CollisionShape::Cylinder {
                center,
                axes,
                radius_bottom: radius_bottom.0 * radial,
                radius_top: radius_top.0 * radial,
                height: height.0 * lengths[along],
            })
        }
        Primitive::Extrude { .. } | Primitive::Revolve { .. } | Primitive::Sweep { .. } | Primitive::Loft { .. } => {
            None
        }
    }
}

fn are_square(columns: &[[f64; 3]; 3], lengths: &[f64; 3]) -> bool {
    let pairs = [(0, 1), (0, 2), (1, 2)];
    lengths.iter().all(|length| *length > 0.0)
        && pairs.iter().all(|&(a, b)| dot(columns[a], columns[b]).abs() <= SQUARENESS * lengths[a] * lengths[b])
}

/// Flips axis `flip` when the frame is mirrored, so every frame handed out is a proper rotation.
fn right_handed(mut axes: [[f64; 3]; 3], flip: usize) -> [[f64; 3]; 3] {
    if dot(cross(axes[0], axes[1]), axes[2]) < 0.0 {
        axes[flip] = axes[flip].map(|value| -value);
    }
    axes
}

fn is_equal(first: f64, second: f64) -> bool {
    (first - second).abs() <= SQUARENESS * first.max(second)
}

fn dot(first: [f64; 3], second: [f64; 3]) -> f64 {
    (0..3).map(|axis| first[axis] * second[axis]).sum()
}

fn cross(first: [f64; 3], second: [f64; 3]) -> [f64; 3] {
    [
        first[1] * second[2] - first[2] * second[1],
        first[2] * second[0] - first[0] * second[2],
        first[0] * second[1] - first[1] * second[0],
    ]
}

fn length(vector: [f64; 3]) -> f64 {
    dot(vector, vector).sqrt()
}

fn normalized(vector: [f64; 3]) -> [f64; 3] {
    let size = length(vector);
    vector.map(|value| value / size)
}
