//! A placed box as a Minecraft model element: Cincel's Z-up frame turned into Minecraft's Y-up
//! block space, and the box's turn split into an axis-aligned box plus the rotation the game
//! version allows (one axis, or x then y then z since 1.21.11).

use crate::extract::PlacedBox;
use crate::version::{ANGLE_STEP, TurnSupport};
use cincel_graph::Affine;

/// Block space: the script's x and y are centered on the block (-8..8), z goes up from the floor.
/// Minecraft's x is east, y up, z south; the script's front (-y) becomes the model's north face,
/// which is the face a block model shows as its front.
const BLOCK_CENTER: f64 = 8.0;
/// Rows of the turn from script to Minecraft axes: x → -x, z → y, y → z (a proper rotation).
const TO_MINECRAFT: [[f64; 3]; 3] = [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
const TOLERANCE: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }
}

/// An element's turn about `origin`: right-handed degrees about x, then y, then z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rotation {
    pub degrees: [f64; 3],
    pub origin: [f64; 3],
}

impl Rotation {
    /// The one axis turned and its angle, when only one is.
    pub fn single_axis(&self) -> Option<(Axis, f64)> {
        let turned: Vec<usize> = (0..3).filter(|axis| self.degrees[*axis].abs() > TOLERANCE).collect();
        let [axis] = turned.as_slice() else { return None };
        Some(([Axis::X, Axis::Y, Axis::Z][*axis], self.degrees[*axis]))
    }

    pub fn matrix(&self) -> [[f64; 3]; 3] {
        let [x, y, z] = self.degrees;
        multiply(&turn(Axis::Z, z), &multiply(&turn(Axis::Y, y), &turn(Axis::X, x)))
    }
}

/// One model element in Minecraft block space (pixels, 16 per block).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Element {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub rotation: Option<Rotation>,
}

/// Why a box cannot be an element in the chosen version.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refusal {
    /// Scaled after turning, the box became a slanted block.
    Sheared,
    /// Turned about more than one axis, which needs 1.21.11 or later.
    SeveralAxes,
    /// Turned by an angle other than ±22.5° or ±45°, which needs 1.21.6 or later.
    OffStep(f64),
}

/// The map from script space to Minecraft block space.
pub fn to_block_space() -> Affine {
    Affine { linear: TO_MINECRAFT, offset: [BLOCK_CENTER, 0.0, BLOCK_CENTER] }
}

/// The element for `placed` under the version's turn rules.
pub fn element(placed: &PlacedBox, support: TurnSupport) -> Result<Element, Refusal> {
    let map = to_block_space().after(&placed.placement);
    let center = map.apply(placed.cuboid.center());
    let (degrees, square) = match split_turn(&map.linear) {
        Some(split) => split,
        None if support == TurnSupport::AnyAxes => general_turn(&map.linear).ok_or(Refusal::Sheared)?,
        None if general_turn(&map.linear).is_some() => return Err(Refusal::SeveralAxes),
        None => return Err(Refusal::Sheared),
    };
    if support == TurnSupport::SingleAxisSteps
        && let Some(angle) =
            degrees.iter().copied().find(|angle| (angle / ANGLE_STEP - (angle / ANGLE_STEP).round()).abs() > TOLERANCE)
    {
        return Err(Refusal::OffStep(angle));
    }
    // The unturned box keeps its center, so the rotation turns it about that center.
    let size = placed.cuboid.size();
    let half = [0, 1, 2].map(|row| (0..3).map(|column| (square[row][column] * size[column]).abs()).sum::<f64>() / 2.0);
    let rotation = degrees.iter().any(|angle| angle.abs() > TOLERANCE).then_some(Rotation { degrees, origin: center });
    Ok(Element {
        from: [0, 1, 2].map(|axis| center[axis] - half[axis]),
        to: [0, 1, 2].map(|axis| center[axis] + half[axis]),
        rotation,
    })
}

/// `linear` as a turn about one axis (angle folded into ±45°) after a map that only scales, flips
/// and swaps axes.
fn split_turn(linear: &[[f64; 3]; 3]) -> Option<([f64; 3], [[f64; 3]; 3])> {
    if is_square(linear) {
        return Some(([0.0; 3], *linear));
    }
    [Axis::X, Axis::Y, Axis::Z].into_iter().find_map(|axis| {
        let index = axis as usize;
        let (first, second) = ((index + 1) % 3, (index + 2) % 3);
        let column = (0..3).find(|column| linear[index][*column].abs() < TOLERANCE)?;
        let angle = linear[second][column].atan2(linear[first][column]).to_degrees();
        let folded = 45.0 - (45.0 - angle).rem_euclid(90.0);
        let square = multiply(&turn(axis, -folded), linear);
        let mut degrees = [0.0; 3];
        degrees[index] = folded;
        is_square(&square).then_some((degrees, square))
    })
}

/// Any turn: the box's own axes (scaled, square to each other) read as x, then y, then z angles,
/// choosing among the 24 ways to name the box's axes the one with the smallest angles.
fn general_turn(linear: &[[f64; 3]; 3]) -> Option<([f64; 3], [[f64; 3]; 3])> {
    let columns = [0, 1, 2].map(|column| [0, 1, 2].map(|row| linear[row][column]));
    let lengths = columns.map(|column| column.iter().map(|value| value * value).sum::<f64>().sqrt());
    let dot = |a: usize, b: usize| {
        (0..3).map(|row| columns[a][row] * columns[b][row]).sum::<f64>() / (lengths[a] * lengths[b])
    };
    if lengths.iter().any(|length| *length < TOLERANCE)
        || [(0, 1), (0, 2), (1, 2)].iter().any(|(a, b)| dot(*a, *b).abs() > TOLERANCE)
    {
        return None;
    }
    let unit = [0, 1, 2].map(|row| [0, 1, 2].map(|column| linear[row][column] / lengths[column]));
    signed_permutations()
        .filter_map(|naming| {
            let turn = multiply(&unit, &naming);
            (determinant(&turn) > 0.0).then(|| (euler_xyz(&turn), naming))
        })
        .min_by(|(first, _), (second, _)| largest(first).total_cmp(&largest(second)))
        .map(|(degrees, naming)| {
            // Element axis i is box axis j where naming[j][i] ≠ 0; its length scales with column j.
            let square = [0, 1, 2].map(|row| [0, 1, 2].map(|column| naming[column][row] * lengths[column]));
            (degrees, square)
        })
}

fn largest(degrees: &[f64; 3]) -> f64 {
    degrees.iter().fold(0.0, |most, angle| most.max(angle.abs()))
}

/// Angles (x, y, z) with `turn = Rz · Ry · Rx`.
fn euler_xyz(turn: &[[f64; 3]; 3]) -> [f64; 3] {
    let y = (-turn[2][0]).clamp(-1.0, 1.0).asin();
    let (x, z) = if turn[2][0].abs() < 1.0 - 1e-12 {
        (turn[2][1].atan2(turn[2][2]), turn[1][0].atan2(turn[0][0]))
    } else {
        ((-turn[1][2]).atan2(turn[1][1]), 0.0)
    };
    [x, y, z].map(|angle| {
        let degrees = angle.to_degrees();
        if degrees.abs() < 1e-9 { 0.0 } else { degrees }
    })
}

fn signed_permutations() -> impl Iterator<Item = [[f64; 3]; 3]> {
    const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    ORDERS.into_iter().flat_map(|order| {
        (0..8).map(move |signs: usize| {
            let mut matrix = [[0.0; 3]; 3];
            for (row, column) in order.iter().enumerate() {
                matrix[row][*column] = if signs >> row & 1 == 1 { -1.0 } else { 1.0 };
            }
            matrix
        })
    })
}

fn determinant(matrix: &[[f64; 3]; 3]) -> f64 {
    let [a, b, c] = matrix;
    a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
}

fn is_square(linear: &[[f64; 3]; 3]) -> bool {
    linear.iter().all(|row| row.iter().filter(|value| value.abs() > TOLERANCE).count() == 1)
        && (0..3).all(|column| linear.iter().filter(|row| row[column].abs() > TOLERANCE).count() == 1)
}

/// Right-handed turn about `axis`.
pub fn turn(axis: Axis, degrees: f64) -> [[f64; 3]; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    match axis {
        Axis::X => [[1.0, 0.0, 0.0], [0.0, cos, -sin], [0.0, sin, cos]],
        Axis::Y => [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]],
        Axis::Z => [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]],
    }
}

fn multiply(left: &[[f64; 3]; 3], right: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [0, 1, 2].map(|row| [0, 1, 2].map(|column| (0..3).map(|k| left[row][k] * right[k][column]).sum()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cuboid::Cuboid;

    fn placed(placement: Affine) -> PlacedBox {
        let mut graph = cincel_graph::Graph::default();
        let shape = cincel_graph::Primitive::Box { size: cincel_graph::numbers([4.0, 2.0, 8.0]) };
        let node = graph.add(cincel_graph::Node::Primitive { shape, name: "box".into() });
        PlacedBox { cuboid: Cuboid::new([-2.0, -1.0, -4.0], [2.0, 1.0, 4.0]).unwrap(), placement, node }
    }

    /// Every corner of the element, turned by its rotation, lands on a corner of the placed box.
    fn assert_same_corners(placed: &PlacedBox, element: &Element) {
        let map = to_block_space().after(&placed.placement);
        let corners = |low: [f64; 3], high: [f64; 3]| -> Vec<[f64; 3]> {
            (0..8)
                .map(|index| [0, 1, 2].map(|axis| if index >> axis & 1 == 1 { high[axis] } else { low[axis] }))
                .collect()
        };
        let expected: Vec<[f64; 3]> =
            corners(placed.cuboid.low, placed.cuboid.high).into_iter().map(|corner| map.apply(corner)).collect();
        for corner in corners(element.from, element.to) {
            let turned = match element.rotation {
                None => corner,
                Some(rotation) => {
                    let local = [0, 1, 2].map(|axis| corner[axis] - rotation.origin[axis]);
                    let matrix = rotation.matrix();
                    [0, 1, 2].map(|row| (0..3).map(|k| matrix[row][k] * local[k]).sum::<f64>() + rotation.origin[row])
                }
            };
            assert!(
                expected.iter().any(|point| (0..3).all(|axis| (point[axis] - turned[axis]).abs() < 1e-9)),
                "{turned:?} not in {expected:?}"
            );
        }
    }

    #[test]
    fn a_moved_box_lands_in_block_space_with_front_to_north() {
        let element = element(&placed(Affine::translation([0.0, -3.0, 4.0])), TurnSupport::SingleAxisSteps).unwrap();
        assert_eq!((element.from, element.to, element.rotation), ([6.0, 0.0, 4.0], [10.0, 8.0, 6.0], None));
    }

    #[test]
    fn single_axis_turns_become_one_rotation() {
        let cases = [
            ([0.0, 0.0, 22.5], Axis::Y),
            ([30.0, 0.0, 0.0], Axis::X),
            ([0.0, -22.5, 0.0], Axis::Z),
            ([0.0, 0.0, 112.5], Axis::Y),
        ];
        for (degrees, expected_axis) in cases {
            let box_ = placed(Affine::rotation(degrees, [1.0, 2.0, 3.0]));
            let element =
                element(&box_, TurnSupport::SingleAxis).unwrap_or_else(|refusal| panic!("{degrees:?}: {refusal:?}"));
            assert_eq!(element.rotation.unwrap().single_axis().unwrap().0, expected_axis, "{degrees:?}");
            assert_same_corners(&box_, &element);
        }
    }

    #[test]
    fn versions_decide_steps_and_several_axes() {
        let thirty = placed(Affine::rotation([30.0, 0.0, 0.0], [0.0; 3]));
        assert_eq!(element(&thirty, TurnSupport::SingleAxisSteps), Err(Refusal::OffStep(-30.0)));
        let both = placed(Affine::rotation([30.0, 40.0, 10.0], [5.0, 0.0, 0.0]));
        assert_eq!(element(&both, TurnSupport::SingleAxis), Err(Refusal::SeveralAxes));
        let element = element(&both, TurnSupport::AnyAxes).unwrap();
        assert!(element.rotation.unwrap().single_axis().is_none());
        assert_same_corners(&both, &element);
        let sheared = placed(Affine::scaling([1.0, 3.0, 1.0]).after(&Affine::rotation([0.0, 0.0, 30.0], [0.0; 3])));
        assert_eq!(super::element(&sheared, TurnSupport::AnyAxes), Err(Refusal::Sheared));
    }
}
