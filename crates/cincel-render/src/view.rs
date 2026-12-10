//! The standard views and their orthonormal camera bases (right, up, forward) in scene axes.
//! Scene axes are right-handed and Z up: +X width, +Y depth (away in the front view), +Z height.

use crate::math::{Vector3, scale};

/// A standard orthographic view. Each is named after where the camera stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum View {
    /// From -Y looking toward +Y: +X right, +Z up.
    Front,
    /// From +Y looking toward -Y: -X right, +Z up.
    Back,
    /// From -X looking toward +X: -Y right, +Z up.
    Left,
    /// From +X looking toward -X: +Y right, +Z up.
    Right,
    /// From +Z looking down: +X right, +Y up.
    Top,
    /// From -Z looking up: +X right, -Y up (third-angle convention: the front edge is on top).
    Bottom,
    /// Isometric from the (+X, -Y, +Z) octant: +Z up, +X toward the lower right, +Y toward the
    /// upper right.
    Iso,
}

/// Camera axes: `right` and `up` span the image plane, `forward` points away from the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ViewBasis {
    pub right: Vector3,
    pub up: Vector3,
    pub forward: Vector3,
}

const X: Vector3 = [1.0, 0.0, 0.0];
const Y: Vector3 = [0.0, 1.0, 0.0];
const Z: Vector3 = [0.0, 0.0, 1.0];

impl std::str::FromStr for View {
    type Err = String;

    /// A view by its lowercase name, as tools and scripts spell it.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "front" => View::Front,
            "back" => View::Back,
            "left" => View::Left,
            "right" => View::Right,
            "top" => View::Top,
            "bottom" => View::Bottom,
            "iso" => View::Iso,
            other => return Err(format!("unknown view `{other}`; use front, back, left, right, top, bottom or iso")),
        })
    }
}

impl View {
    /// Short label drawn in the tile: the view name and the axis the camera looks from.
    pub fn label(self) -> &'static str {
        match self {
            View::Front => "FRONT -Y",
            View::Back => "BACK +Y",
            View::Left => "LEFT -X",
            View::Right => "RIGHT +X",
            View::Top => "TOP +Z",
            View::Bottom => "BOTTOM -Z",
            View::Iso => "ISO",
        }
    }

    /// Axis-aligned views share one scale under `Framing::Fit`, so they can be compared directly.
    pub(crate) fn is_axis_aligned(self) -> bool {
        self != View::Iso
    }

    pub(crate) fn basis(self) -> ViewBasis {
        let negate = |vector: Vector3| scale(vector, -1.0);
        match self {
            View::Front => ViewBasis { right: X, up: Z, forward: Y },
            View::Back => ViewBasis { right: negate(X), up: Z, forward: negate(Y) },
            View::Left => ViewBasis { right: negate(Y), up: Z, forward: X },
            View::Right => ViewBasis { right: Y, up: Z, forward: negate(X) },
            View::Top => ViewBasis { right: X, up: Y, forward: negate(Z) },
            View::Bottom => ViewBasis { right: X, up: negate(Y), forward: Z },
            View::Iso => isometric_basis(),
        }
    }
}

/// Looking along (-1, 1, -1); `up` is +Z projected onto the image plane. Only square roots are
/// used, which IEEE 754 rounds exactly, so the basis is identical on every platform.
fn isometric_basis() -> ViewBasis {
    let inverse_root_2 = 1.0 / 2.0_f64.sqrt();
    let inverse_root_3 = 1.0 / 3.0_f64.sqrt();
    let inverse_root_6 = 1.0 / 6.0_f64.sqrt();
    ViewBasis {
        right: scale([1.0, 1.0, 0.0], inverse_root_2),
        up: scale([-1.0, 1.0, 2.0], inverse_root_6),
        forward: scale([-1.0, 1.0, -1.0], inverse_root_3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::dot;

    const ALL_VIEWS: [View; 7] = [View::Front, View::Back, View::Left, View::Right, View::Top, View::Bottom, View::Iso];

    fn cross(a: Vector3, b: Vector3) -> Vector3 {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }

    #[test]
    fn every_basis_is_orthonormal_and_right_handed() {
        for view in ALL_VIEWS {
            let basis = view.basis();
            for axis in [basis.right, basis.up, basis.forward] {
                assert!((dot(axis, axis) - 1.0).abs() < 1e-12, "{view:?} axis {axis:?} not unit");
            }
            assert!(dot(basis.right, basis.up).abs() < 1e-12, "{view:?}");
            // The camera looks along `forward`, so right × up points back at the viewer.
            let toward_viewer = cross(basis.right, basis.up);
            assert!((dot(toward_viewer, basis.forward) + 1.0).abs() < 1e-12, "{view:?}");
        }
    }

    #[test]
    fn isometric_camera_sits_in_the_plus_x_minus_y_plus_z_octant() {
        let forward = View::Iso.basis().forward;
        assert!(forward[0] < 0.0 && forward[1] > 0.0 && forward[2] < 0.0);
    }
}
