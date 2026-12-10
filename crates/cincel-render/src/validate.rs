//! Boundary checks: rejects bad options and malformed meshes before any work starts, naming the
//! offending value.

use crate::error::RenderError;
use crate::options::{Framing, RenderOptions};
use cincel_scene::{Part, Scene};

pub(crate) const MINIMUM_VIEW_SIZE_PX: u32 = 32;
pub(crate) const MAXIMUM_VIEW_SIZE_PX: u32 = 4096;
pub(crate) const MAXIMUM_VIEWS: usize = 16;
/// A margin of half the tile on each side would leave no room for the model.
pub(crate) const MAXIMUM_MARGIN_FRACTION: f32 = 0.45;
/// Part ids are `u16` and 0 is the background.
pub(crate) const MAXIMUM_PARTS: usize = u16::MAX as usize;

pub(crate) fn check(scene: &Scene, options: &RenderOptions) -> Result<(), RenderError> {
    check_views(options)?;
    check_framing(&options.framing)?;
    check_scene(scene)?;
    check_highlight(scene, options.highlight_part.as_deref())
}

fn check_views(options: &RenderOptions) -> Result<(), RenderError> {
    let count = options.views.len();
    if count == 0 {
        return Err(RenderError::NoViews);
    }
    if count > MAXIMUM_VIEWS {
        return Err(RenderError::TooManyViews { count, maximum: MAXIMUM_VIEWS });
    }
    let size_px = options.view_size_px;
    if !(MINIMUM_VIEW_SIZE_PX..=MAXIMUM_VIEW_SIZE_PX).contains(&size_px) {
        return Err(RenderError::ViewSizeOutOfRange {
            size_px,
            minimum: MINIMUM_VIEW_SIZE_PX,
            maximum: MAXIMUM_VIEW_SIZE_PX,
        });
    }
    Ok(())
}

fn check_framing(framing: &Framing) -> Result<(), RenderError> {
    match *framing {
        Framing::Fit { margin_fraction } => {
            let is_valid = margin_fraction.is_finite() && (0.0..MAXIMUM_MARGIN_FRACTION).contains(&margin_fraction);
            if !is_valid {
                return Err(RenderError::InvalidMargin { margin_fraction, maximum: MAXIMUM_MARGIN_FRACTION });
            }
        }
        Framing::Calibrated { pixels_per_unit, center } => {
            if !(pixels_per_unit.is_finite() && pixels_per_unit > 0.0) {
                return Err(RenderError::InvalidPixelsPerUnit { pixels_per_unit });
            }
            if !center.iter().all(|coordinate| coordinate.is_finite()) {
                return Err(RenderError::InvalidCenter { center });
            }
        }
    }
    Ok(())
}

fn check_scene(scene: &Scene) -> Result<(), RenderError> {
    let count = scene.parts.len();
    if count > MAXIMUM_PARTS {
        return Err(RenderError::TooManyParts { count, maximum: MAXIMUM_PARTS });
    }
    scene.parts.iter().try_for_each(check_part)
}

fn check_part(part: &Part) -> Result<(), RenderError> {
    let positions = &part.mesh.positions;
    if let Some(vertex) = positions.iter().position(|p| !p.iter().all(|c| c.is_finite())) {
        return Err(RenderError::NonFinitePosition { part: part.name.clone(), vertex, position: positions[vertex] });
    }
    for (triangle, corners) in part.mesh.triangles.iter().enumerate() {
        if let Some(&index) = corners.iter().find(|&&index| index as usize >= positions.len()) {
            return Err(RenderError::TriangleIndexOutOfRange {
                part: part.name.clone(),
                triangle,
                index,
                vertex_count: positions.len(),
            });
        }
    }
    Ok(())
}

fn check_highlight(scene: &Scene, highlight: Option<&str>) -> Result<(), RenderError> {
    let Some(name) = highlight else {
        return Ok(());
    };
    if scene.parts.iter().any(|part| part.name == name) {
        return Ok(());
    }
    Err(RenderError::UnknownHighlightPart {
        name: name.to_owned(),
        available: scene.parts.iter().map(|part| part.name.clone()).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::View;
    use cincel_scene::{Material, TriangleMesh};

    fn one_triangle_scene(index: u32) -> Scene {
        let mesh = TriangleMesh {
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            triangles: vec![[0, 1, index]],
            triangle_faces: vec![0],
        };
        let part = Part { name: "plate".into(), mesh, faces: Vec::new(), material: Material::default() };
        Scene { parts: vec![part], ..Scene::default() }
    }

    #[test]
    fn accepts_the_defaults() {
        assert_eq!(check(&one_triangle_scene(2), &RenderOptions::default()), Ok(()));
    }

    #[test]
    fn names_the_out_of_range_vertex() {
        let error = check(&one_triangle_scene(9), &RenderOptions::default()).unwrap_err();
        assert_eq!(
            error,
            RenderError::TriangleIndexOutOfRange { part: "plate".into(), triangle: 0, index: 9, vertex_count: 3 }
        );
    }

    #[test]
    fn rejects_bad_options_with_their_values() {
        let scene = one_triangle_scene(2);
        let tiny = RenderOptions { view_size_px: 8, ..RenderOptions::default() };
        assert!(matches!(check(&scene, &tiny), Err(RenderError::ViewSizeOutOfRange { size_px: 8, .. })));
        let no_views = RenderOptions { views: Vec::new(), ..RenderOptions::default() };
        assert_eq!(check(&scene, &no_views), Err(RenderError::NoViews));
        let zero_scale = RenderOptions {
            framing: Framing::Calibrated { pixels_per_unit: 0.0, center: [0.0; 3] },
            views: vec![View::Front],
            ..RenderOptions::default()
        };
        assert_eq!(check(&scene, &zero_scale), Err(RenderError::InvalidPixelsPerUnit { pixels_per_unit: 0.0 }));
        let unknown = RenderOptions { highlight_part: Some("lid".into()), ..RenderOptions::default() };
        assert!(matches!(check(&scene, &unknown), Err(RenderError::UnknownHighlightPart { .. })));
    }
}
