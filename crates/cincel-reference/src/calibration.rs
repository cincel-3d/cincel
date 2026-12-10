//! Turns pixels into millimetres. One known length fixes the scale of its view; every other view
//! inherits a scale through the axes it shares (front and side share Z, front and top share X…).
//! Views that disagree on a shared axis are reported: the art's proportions are inconsistent.

use crate::mask::PixelBox;
use crate::plane::{AXIS_NAMES, image_axes};
use cincel_render::View;

/// Shared-axis disagreements above this fraction are worth telling the agent about.
const PROPORTION_WARNING: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnownLength {
    pub view: View,
    pub axis: usize,
    pub length: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    /// Pixels per model unit for each view, in the order the views were given.
    pub pixels_per_unit: Vec<f64>,
    /// Size of the drawn object along X, Y, Z; `None` when no view shows that axis.
    pub size: [Option<f64>; 3],
    pub warnings: Vec<String>,
}

/// `regions[i]` is the silhouette box of `views[i]` in source pixels.
pub fn calibrate(views: &[View], regions: &[PixelBox], known: KnownLength) -> Result<Calibration, String> {
    let extents: Vec<[(usize, f64); 2]> = views
        .iter()
        .zip(regions)
        .map(|(view, region)| {
            let (right, up) = image_axes(*view).ok_or("the isometric view cannot be a reference view")?;
            Ok([(right.axis, region.width() as f64), (up.axis, region.height() as f64)])
        })
        .collect::<Result<_, String>>()?;
    let start = views
        .iter()
        .position(|view| *view == known.view)
        .ok_or_else(|| format!("no {:?} view in this reference", known.view))?;
    let Some(known_extent) = extents[start].iter().find(|(axis, _)| *axis == known.axis).map(|(_, extent)| *extent)
    else {
        return Err(format!("the {:?} view does not show the {} axis", known.view, AXIS_NAMES[known.axis]));
    };
    if !(known.length.is_finite() && known.length > 0.0) {
        return Err(format!("known length {} must be a positive number", known.length));
    }
    let mut pixels_per_unit: Vec<Option<f64>> = vec![None; views.len()];
    let mut size: [Option<f64>; 3] = [None; 3];
    let mut warnings = Vec::new();
    pixels_per_unit[start] = Some(known_extent / known.length);
    // Spread scales until no view can gain one; each pass calibrates at least one more view or stops.
    loop {
        let before = pixels_per_unit.iter().flatten().count();
        for index in 0..views.len() {
            if let Some(scale) = pixels_per_unit[index] {
                record_sizes(&extents[index], scale, views[index], &mut size, &mut warnings);
            } else if let Some((axis, extent)) = extents[index].iter().find(|(axis, _)| size[*axis].is_some()) {
                pixels_per_unit[index] = Some(extent / size[*axis].unwrap_or(1.0));
            }
        }
        if pixels_per_unit.iter().flatten().count() == before {
            break;
        }
    }
    let pixels_per_unit = pixels_per_unit
        .into_iter()
        .zip(views)
        .map(|(scale, view)| scale.ok_or_else(|| format!("the {view:?} view shares no axis with the calibrated views")))
        .collect::<Result<_, _>>()?;
    warnings.dedup();
    Ok(Calibration { pixels_per_unit, size, warnings })
}

fn record_sizes(
    extents: &[(usize, f64); 2],
    scale: f64,
    view: View,
    size: &mut [Option<f64>; 3],
    warnings: &mut Vec<String>,
) {
    for (axis, extent) in extents {
        let measured = extent / scale;
        match size[*axis] {
            None => size[*axis] = Some(measured),
            Some(existing) if ((measured - existing) / existing).abs() > PROPORTION_WARNING => warnings.push(format!(
                "{view:?} view says {} = {measured:.1} but another view says {existing:.1}: the art's proportions disagree",
                AXIS_NAMES[*axis]
            )),
            Some(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(width: usize, height: usize) -> PixelBox {
        PixelBox { left: 0, top: 0, right: width, bottom: height }
    }

    #[test]
    fn one_length_calibrates_every_view() {
        // Object 120 × 40 × 80; front drawn at 2 px/unit, side at 1 px/unit, top at 3 px/unit.
        let views = [View::Front, View::Right, View::Top];
        let regions = [region(240, 160), region(40, 80), region(360, 120)];
        let calibration =
            calibrate(&views, &regions, KnownLength { view: View::Front, axis: 0, length: 120.0 }).unwrap();
        assert_eq!(calibration.pixels_per_unit, vec![2.0, 1.0, 3.0]);
        assert_eq!(calibration.size, [Some(120.0), Some(40.0), Some(80.0)]);
        assert!(calibration.warnings.is_empty());
    }

    #[test]
    fn inconsistent_views_are_reported() {
        // Side says depth 40, top says depth 50: two views share Y but disagree.
        let views = [View::Front, View::Right, View::Top];
        let regions = [region(240, 160), region(40, 80), region(360, 150)];
        let calibration =
            calibrate(&views, &regions, KnownLength { view: View::Front, axis: 0, length: 120.0 }).unwrap();
        assert!(calibration.warnings.iter().any(|warning| warning.contains("y = ")), "{:?}", calibration.warnings);
    }
}
