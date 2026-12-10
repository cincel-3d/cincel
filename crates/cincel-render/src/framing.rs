//! Turns a `Framing` into one camera per view: a shared scale for the axis-aligned views under
//! `Fit`, or the exact calibrated scale and center.

use crate::camera::Camera;
use crate::error::RenderError;
use crate::math::{Vector3, dot, midpoint, subtract};
use crate::options::Framing;
use crate::prepare::{Bounds, PreparedScene};
use crate::view::View;

/// Floor for a projected half extent, so a scene collapsed to a point or a line still gets a
/// finite scale instead of dividing by zero.
const MINIMUM_HALF_EXTENT: f64 = 1e-9;

pub(crate) fn cameras(
    views: &[View],
    framing: &Framing,
    size_px: u32,
    scene: &PreparedScene,
) -> Result<Vec<Camera>, RenderError> {
    match *framing {
        Framing::Calibrated { pixels_per_unit, center } => {
            Ok(views.iter().map(|&view| Camera::new(view, center, pixels_per_unit, size_px)).collect())
        }
        Framing::Fit { margin_fraction } => fit_cameras(views, margin_fraction, size_px, scene),
    }
}

fn fit_cameras(
    views: &[View],
    margin_fraction: f32,
    size_px: u32,
    scene: &PreparedScene,
) -> Result<Vec<Camera>, RenderError> {
    let bounds = scene.bounds.ok_or(RenderError::NothingToFit)?;
    let center = midpoint(bounds.0, bounds.1);
    let available_half_px = f64::from(size_px) * 0.5 * (1.0 - 2.0 * f64::from(margin_fraction));
    let fitted_scale = |view: View| available_half_px / projected_half_extent(view, scene, bounds, center);
    let shared_axis_scale =
        views.iter().filter(|view| view.is_axis_aligned()).map(|&view| fitted_scale(view)).reduce(f64::min);
    Ok(views
        .iter()
        .map(|&view| {
            let pixels_per_unit =
                shared_axis_scale.filter(|_| view.is_axis_aligned()).unwrap_or_else(|| fitted_scale(view));
            Camera::new(view, center, pixels_per_unit, size_px)
        })
        .collect())
}

/// Largest distance from `center` along the image axes. Axis-aligned views only need the bounding
/// box corners; the isometric view measures every vertex for a tight fit.
fn projected_half_extent(view: View, scene: &PreparedScene, bounds: Bounds, center: Vector3) -> f64 {
    let basis = view.basis();
    let extent_of = |point: Vector3| {
        let offset = subtract(point, center);
        dot(offset, basis.right).abs().max(dot(offset, basis.up).abs())
    };
    let largest = if view.is_axis_aligned() {
        corners(bounds).into_iter().map(extent_of).fold(0.0, f64::max)
    } else {
        let vertices = scene.parts.iter().flat_map(|part| part.mesh.positions.iter().copied());
        vertices.map(extent_of).fold(0.0, f64::max)
    };
    largest.max(MINIMUM_HALF_EXTENT)
}

fn corners((minimum, maximum): Bounds) -> [Vector3; 8] {
    std::array::from_fn(|corner| {
        let pick = |axis: usize| if corner >> axis & 1 == 0 { minimum[axis] } else { maximum[axis] };
        [pick(0), pick(1), pick(2)]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cincel_scene::{Material, Part, Scene, TriangleMesh};

    const SIZE_PX: u32 = 200;

    /// A single triangle spanning the box (0,0,0)–(100,50,20).
    fn spanning_scene() -> Scene {
        let mesh = TriangleMesh {
            positions: vec![[0.0, 0.0, 0.0], [100.0, 50.0, 0.0], [0.0, 50.0, 20.0]],
            triangles: vec![[0, 1, 2]],
            triangle_faces: vec![0],
        };
        let part = Part { name: "a".into(), mesh, faces: Vec::new(), material: Material::default() };
        Scene { parts: vec![part], ..Scene::default() }
    }

    fn fit(views: &[View], margin_fraction: f32) -> Vec<Camera> {
        let scene = spanning_scene();
        let prepared = PreparedScene::new(&scene, None);
        cameras(views, &Framing::Fit { margin_fraction }, SIZE_PX, &prepared).unwrap()
    }

    #[test]
    fn axis_views_share_the_tightest_scale() {
        // Half extents: front 50 (X), right 25 (Y), top 50 (X) → 100 px / 50 = 2 px per unit.
        let cameras = fit(&[View::Front, View::Right, View::Top], 0.0);
        for camera in &cameras {
            assert_eq!(camera.pixels_per_unit, 2.0, "{:?}", camera.view);
            assert_eq!(camera.center, [50.0, 25.0, 10.0]);
        }
    }

    #[test]
    fn margin_shrinks_the_scale() {
        let cameras = fit(&[View::Front], 0.25);
        assert_eq!(cameras[0].pixels_per_unit, 1.0);
    }

    #[test]
    fn isometric_view_fits_its_own_vertices_inside_the_tile() {
        let scene = spanning_scene();
        let cameras = fit(&[View::Front, View::Iso], 0.0);
        let iso = cameras[1];
        assert_ne!(iso.pixels_per_unit, cameras[0].pixels_per_unit);
        let mut touches_edge = false;
        for position in &scene.parts[0].mesh.positions {
            let [x, y, _] = iso.project(*position);
            assert!((-1e-9..=200.0 + 1e-9).contains(&x) && (-1e-9..=200.0 + 1e-9).contains(&y));
            touches_edge |= [x, y].iter().any(|c| c.abs() < 1e-9 || (c - 200.0).abs() < 1e-9);
        }
        assert!(touches_edge, "a tight fit puts some vertex on the tile border");
    }

    #[test]
    fn calibrated_framing_is_used_verbatim() {
        let scene = spanning_scene();
        let prepared = PreparedScene::new(&scene, None);
        let framing = Framing::Calibrated { pixels_per_unit: 3.5, center: [1.0, 2.0, 3.0] };
        let cameras = cameras(&[View::Iso, View::Top], &framing, SIZE_PX, &prepared).unwrap();
        assert!(cameras.iter().all(|c| c.pixels_per_unit == 3.5 && c.center == [1.0, 2.0, 3.0]));
    }

    #[test]
    fn fit_needs_geometry() {
        let empty = Scene::default();
        let prepared = PreparedScene::new(&empty, None);
        let framing = Framing::Fit { margin_fraction: 0.1 };
        assert_eq!(cameras(&[View::Top], &framing, SIZE_PX, &prepared), Err(RenderError::NothingToFit));
    }
}
