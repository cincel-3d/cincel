//! Affine maps (a linear part and an offset) that carry a primitive's frame up through the graph's
//! moves, rotations, scales and mirrors, matching the kernel's own transforms.

/// `point ↦ linear · point + offset`; `linear` is stored by rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    pub linear: [[f64; 3]; 3],
    pub offset: [f64; 3],
}

const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

impl Affine {
    pub fn identity() -> Self {
        Self { linear: IDENTITY, offset: [0.0; 3] }
    }

    pub fn translation(offset: [f64; 3]) -> Self {
        Self { linear: IDENTITY, offset }
    }

    /// The kernel's rotation: about X, then Y, then Z (degrees), around `pivot`.
    pub fn rotation(degrees: [f64; 3], pivot: [f64; 3]) -> Self {
        let [x, y, z] = degrees.map(|angle| (sin_degrees(angle), cos_degrees(angle)));
        let about_x = [[1.0, 0.0, 0.0], [0.0, x.1, -x.0], [0.0, x.0, x.1]];
        let about_y = [[y.1, 0.0, y.0], [0.0, 1.0, 0.0], [-y.0, 0.0, y.1]];
        let about_z = [[z.1, -z.0, 0.0], [z.0, z.1, 0.0], [0.0, 0.0, 1.0]];
        let linear = multiply(about_z, multiply(about_y, about_x));
        let turned_pivot = apply_linear(linear, pivot);
        Self { linear, offset: [0, 1, 2].map(|axis| pivot[axis] - turned_pivot[axis]) }
    }

    pub fn scaling(factors: [f64; 3]) -> Self {
        Self { linear: [[factors[0], 0.0, 0.0], [0.0, factors[1], 0.0], [0.0, 0.0, factors[2]]], offset: [0.0; 3] }
    }

    /// Reflection across the plane through the origin with this normal.
    pub fn mirroring(normal: [f64; 3]) -> Self {
        let length = normal.iter().map(|value| value * value).sum::<f64>().sqrt();
        let unit = normal.map(|value| value / length);
        let linear =
            [0, 1, 2].map(|row| [0, 1, 2].map(|column| IDENTITY[row][column] - 2.0 * unit[row] * unit[column]));
        Self { linear, offset: [0.0; 3] }
    }

    /// `self` after `inner`: first `inner`, then `self`.
    pub fn after(&self, inner: &Affine) -> Self {
        let offset = apply_linear(self.linear, inner.offset);
        Self {
            linear: multiply(self.linear, inner.linear),
            offset: [0, 1, 2].map(|axis| offset[axis] + self.offset[axis]),
        }
    }

    pub fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        let turned = apply_linear(self.linear, point);
        [0, 1, 2].map(|axis| turned[axis] + self.offset[axis])
    }

    /// Where the local axis `index` points, scaled.
    pub fn column(&self, index: usize) -> [f64; 3] {
        [0, 1, 2].map(|row| self.linear[row][index])
    }

    pub fn determinant(&self) -> f64 {
        let [a, b, c] = self.linear;
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    }
}

fn multiply(left: [[f64; 3]; 3], right: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [0, 1, 2].map(|row| [0, 1, 2].map(|column| (0..3).map(|k| left[row][k] * right[k][column]).sum()))
}

fn apply_linear(linear: [[f64; 3]; 3], point: [f64; 3]) -> [f64; 3] {
    linear.map(|row| row[0] * point[0] + row[1] * point[1] + row[2] * point[2])
}

/// Exact at multiples of 90°, like the kernel, so a quarter turn keeps a box's axes exactly square.
fn sin_degrees(degrees: f64) -> f64 {
    let turns = degrees / 90.0;
    if turns == turns.round() {
        return [0.0, 1.0, 0.0, -1.0][(turns.round() as i64).rem_euclid(4) as usize];
    }
    degrees.to_radians().sin()
}

fn cos_degrees(degrees: f64) -> f64 {
    sin_degrees(degrees + 90.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_about_a_pivot_keeps_the_pivot_and_turns_axes_like_the_kernel() {
        let turn = Affine::rotation([0.0, 0.0, 90.0], [10.0, 0.0, 0.0]);
        assert_eq!(turn.apply([10.0, 0.0, 0.0]), [10.0, 0.0, 0.0]);
        assert_eq!(turn.apply([11.0, 0.0, 0.0]), [10.0, 1.0, 0.0]);
        // X then Y: the X axis first stays, then Y=90 sends it to -Z.
        assert_eq!(Affine::rotation([90.0, 90.0, 0.0], [0.0; 3]).column(0), [0.0, 0.0, -1.0]);
    }

    #[test]
    fn composition_applies_the_inner_map_first() {
        let moved_then_scaled = Affine::scaling([2.0, 2.0, 2.0]).after(&Affine::translation([1.0, 0.0, 0.0]));
        assert_eq!(moved_then_scaled.apply([0.0; 3]), [2.0, 0.0, 0.0]);
        assert_eq!(Affine::mirroring([0.0, 0.0, 3.0]).apply([1.0, 2.0, 3.0]), [1.0, 2.0, -3.0]);
    }
}
