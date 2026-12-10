//! Orthographic camera of one view tile: maps scene points to tile pixels and depth, and scene
//! directions to view space.

use crate::math::{Vector3, dot, dot_f32, subtract};
use crate::view::{View, ViewBasis};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Camera {
    pub view: View,
    pub basis: ViewBasis,
    /// Scene point projected to the tile's geometric center.
    pub center: Vector3,
    pub pixels_per_unit: f64,
    pub size_px: u32,
}

impl Camera {
    pub fn new(view: View, center: Vector3, pixels_per_unit: f64, size_px: u32) -> Self {
        Self { view, basis: view.basis(), center, pixels_per_unit, size_px }
    }

    /// Returns `[x, y, depth]`: pixel coordinates (x right, y down, pixel (i, j) covering
    /// [i, i+1) × [j, j+1)) and the distance along the view direction from the center's plane.
    pub fn project(&self, point: Vector3) -> Vector3 {
        let offset = subtract(point, self.center);
        let half_size = f64::from(self.size_px) * 0.5;
        [
            half_size + dot(offset, self.basis.right) * self.pixels_per_unit,
            half_size - dot(offset, self.basis.up) * self.pixels_per_unit,
            dot(offset, self.basis.forward),
        ]
    }

    /// Scene direction in view space: `[right, up, toward the viewer]`.
    pub fn view_direction(&self, direction: [f32; 3]) -> [f32; 3] {
        let axis = |vector: Vector3| vector.map(|component| component as f32);
        let along = |basis_axis: Vector3| dot_f32(direction, axis(basis_axis));
        [along(self.basis.right), along(self.basis.up), -along(self.basis.forward)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE_PX: u32 = 100;
    const HALF: f64 = 50.0;

    fn camera(view: View) -> Camera {
        Camera::new(view, [0.0; 3], 10.0, SIZE_PX)
    }

    /// Pixel offset from the tile center: (right, up) as a viewer reads the image.
    fn screen_offset(view: View, point: Vector3) -> (f64, f64) {
        let projected = camera(view).project(point);
        (projected[0] - HALF, HALF - projected[1])
    }

    #[test]
    fn front_view_has_x_right_and_z_up() {
        assert_eq!(screen_offset(View::Front, [1.0, 0.0, 0.0]), (10.0, 0.0));
        assert_eq!(screen_offset(View::Front, [0.0, 0.0, 1.0]), (0.0, 10.0));
        assert!(camera(View::Front).project([0.0, 1.0, 0.0])[2] > 0.0, "+Y must be farther");
    }

    #[test]
    fn right_view_has_y_right_and_z_up() {
        assert_eq!(screen_offset(View::Right, [0.0, 1.0, 0.0]), (10.0, 0.0));
        assert_eq!(screen_offset(View::Right, [0.0, 0.0, 1.0]), (0.0, 10.0));
        assert!(camera(View::Right).project([1.0, 0.0, 0.0])[2] < 0.0, "+X must be nearer");
    }

    #[test]
    fn top_view_has_x_right_and_y_up() {
        assert_eq!(screen_offset(View::Top, [1.0, 0.0, 0.0]), (10.0, 0.0));
        assert_eq!(screen_offset(View::Top, [0.0, 1.0, 0.0]), (0.0, 10.0));
        assert!(camera(View::Top).project([0.0, 0.0, 1.0])[2] < 0.0, "+Z must be nearer");
    }

    #[test]
    fn back_left_and_bottom_mirror_their_opposites() {
        assert_eq!(screen_offset(View::Back, [1.0, 0.0, 0.0]), (-10.0, 0.0));
        assert_eq!(screen_offset(View::Left, [0.0, 1.0, 0.0]), (-10.0, 0.0));
        assert_eq!(screen_offset(View::Bottom, [0.0, -1.0, 0.0]), (0.0, 10.0));
    }

    #[test]
    fn isometric_view_shows_z_up_x_lower_right_y_upper_right() {
        let (x_right, x_up) = screen_offset(View::Iso, [1.0, 0.0, 0.0]);
        let (y_right, y_up) = screen_offset(View::Iso, [0.0, 1.0, 0.0]);
        let (z_right, z_up) = screen_offset(View::Iso, [0.0, 0.0, 1.0]);
        assert!(x_right > 0.0 && x_up < 0.0);
        assert!(y_right > 0.0 && y_up > 0.0);
        assert!(z_right.abs() < 1e-12 && z_up > 0.0);
    }

    #[test]
    fn center_projects_to_the_tile_center() {
        let camera = Camera::new(View::Front, [3.0, -2.0, 7.0], 4.0, SIZE_PX);
        assert_eq!(camera.project([3.0, -2.0, 7.0]), [HALF, HALF, 0.0]);
    }

    #[test]
    fn normals_map_to_view_space() {
        assert_eq!(camera(View::Front).view_direction([0.0, -1.0, 0.0]), [0.0, 0.0, 1.0]);
        assert_eq!(camera(View::Top).view_direction([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]);
        assert_eq!(camera(View::Right).view_direction([0.0, 1.0, 0.0]), [1.0, 0.0, 0.0]);
    }
}
