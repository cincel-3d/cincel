//! The field tree turned into something fast to evaluate millions of times: rotations become
//! matrices, sizes become half-extents and noise tables are built once.

use crate::field::{Axis, Field};
use crate::noise::Noise;
use crate::primitives::{self, Point};

type Matrix = [[f64; 3]; 3];

#[derive(Debug, Clone)]
enum Op {
    Sphere(f64),
    Box {
        half: Point,
        round: f64,
    },
    Ellipsoid(Point),
    Cylinder {
        radius: f64,
        half_height: f64,
        round: f64,
    },
    Cone {
        half_height: f64,
        radius_bottom: f64,
        radius_top: f64,
    },
    Torus {
        major: f64,
        minor: f64,
    },
    Capsule {
        from: Point,
        to: Point,
        radius: f64,
    },
    Union(Box<Op>, Box<Op>, f64),
    Carve(Box<Op>, Box<Op>, f64),
    Intersect(Box<Op>, Box<Op>, f64),
    Move(Box<Op>, Point),
    /// Holds the inverse rotation: points are carried back into the input's frame.
    Rotate(Box<Op>, Matrix),
    Scale(Box<Op>, f64),
    Symmetric(Box<Op>, usize),
    Round(Box<Op>, f64),
    Shell(Box<Op>, f64),
    Noise {
        input: Box<Op>,
        amplitude: f64,
        size: f64,
        noise: Box<Noise>,
    },
}

/// A compiled field; `distance` is negative inside.
#[derive(Debug, Clone)]
pub struct Program {
    root: Op,
}

impl Program {
    pub fn new(field: &Field) -> Self {
        Self { root: compile(field) }
    }

    pub fn distance(&self, point: [f64; 3]) -> f64 {
        evaluate(&self.root, point)
    }
}

fn compile(field: &Field) -> Op {
    let boxed = |input: &Field| Box::new(compile(input));
    match field {
        Field::Sphere { radius } => Op::Sphere(radius.0),
        Field::Box { size, round } => Op::Box { half: size.map(|side| side.0 / 2.0), round: round.0 },
        Field::Ellipsoid { radii } => Op::Ellipsoid(radii.map(|radius| radius.0)),
        Field::Cylinder { radius, height, round } => {
            Op::Cylinder { radius: radius.0, half_height: height.0 / 2.0, round: round.0 }
        }
        Field::Cone { radius_bottom, radius_top, height } => {
            Op::Cone { half_height: height.0 / 2.0, radius_bottom: radius_bottom.0, radius_top: radius_top.0 }
        }
        Field::Torus { major, minor } => Op::Torus { major: major.0, minor: minor.0 },
        Field::Capsule { from, to, radius } => {
            Op::Capsule { from: from.map(|value| value.0), to: to.map(|value| value.0), radius: radius.0 }
        }
        Field::Union { first, second, smooth } => Op::Union(boxed(first), boxed(second), smooth.0),
        Field::Carve { target, tool, smooth } => Op::Carve(boxed(target), boxed(tool), smooth.0),
        Field::Intersect { first, second, smooth } => Op::Intersect(boxed(first), boxed(second), smooth.0),
        Field::Move { input, offset } => Op::Move(boxed(input), offset.map(|value| value.0)),
        Field::Rotate { input, degrees } => Op::Rotate(boxed(input), transpose(rotation(degrees.map(|value| value.0)))),
        Field::Scale { input, factor } => Op::Scale(boxed(input), factor.0),
        Field::Symmetric { input, axis } => Op::Symmetric(boxed(input), axis_index(*axis)),
        Field::Round { input, radius } => Op::Round(boxed(input), radius.0),
        Field::Shell { input, thickness } => Op::Shell(boxed(input), thickness.0),
        Field::Noise { input, amplitude, size, seed } => {
            Op::Noise { input: boxed(input), amplitude: amplitude.0, size: size.0, noise: Box::new(Noise::new(*seed)) }
        }
    }
}

fn evaluate(op: &Op, point: Point) -> f64 {
    match op {
        Op::Sphere(radius) => primitives::sphere(point, *radius),
        Op::Box { half, round } => primitives::rounded_box(point, *half, *round),
        Op::Ellipsoid(radii) => primitives::ellipsoid(point, *radii),
        Op::Cylinder { radius, half_height, round } => {
            primitives::rounded_cylinder(point, *radius, *half_height, *round)
        }
        Op::Cone { half_height, radius_bottom, radius_top } => {
            primitives::capped_cone(point, *half_height, *radius_bottom, *radius_top)
        }
        Op::Torus { major, minor } => primitives::torus(point, *major, *minor),
        Op::Capsule { from, to, radius } => primitives::capsule(point, *from, *to, *radius),
        Op::Union(first, second, smooth) => {
            primitives::smooth_min(evaluate(first, point), evaluate(second, point), *smooth)
        }
        Op::Carve(target, tool, smooth) => {
            primitives::smooth_max(evaluate(target, point), -evaluate(tool, point), *smooth)
        }
        Op::Intersect(first, second, smooth) => {
            primitives::smooth_max(evaluate(first, point), evaluate(second, point), *smooth)
        }
        Op::Move(input, offset) => evaluate(input, [0, 1, 2].map(|axis| point[axis] - offset[axis])),
        Op::Rotate(input, inverse) => evaluate(input, apply(inverse, point)),
        Op::Scale(input, factor) => evaluate(input, point.map(|value| value / factor)) * factor,
        Op::Symmetric(input, axis) => {
            let mut folded = point;
            folded[*axis] = folded[*axis].abs();
            evaluate(input, folded)
        }
        Op::Round(input, radius) => evaluate(input, point) - radius,
        Op::Shell(input, thickness) => {
            let distance = evaluate(input, point);
            distance.max(-(distance + thickness))
        }
        Op::Noise { input, amplitude, size, noise } => {
            evaluate(input, point) + amplitude * noise.at(point.map(|value| value / size))
        }
    }
}

pub(crate) fn axis_index(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

/// Rz · Ry · Rx: X first, then Y, then Z, matching how shapes rotate.
pub(crate) fn rotation(degrees: [f64; 3]) -> Matrix {
    let [x, y, z] = degrees.map(f64::to_radians);
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    [
        [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx],
        [sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx],
        [-sy, cy * sx, cy * cx],
    ]
}

pub(crate) fn apply(matrix: &Matrix, point: Point) -> Point {
    matrix.map(|row| row[0] * point[0] + row[1] * point[1] + row[2] * point[2])
}

fn transpose(matrix: Matrix) -> Matrix {
    std::array::from_fn(|row| std::array::from_fn(|column| matrix[column][row]))
}
