//! The part spec: each assigned part's box in model units, joined from every view that shows it
//! (front gives x and z, right y and z, top x and y). Views that agree are averaged, which cancels
//! how each one split an ink line between neighbours. Views that disagree are named and their union
//! kept: a view can hide part of a part behind another, but cannot show more than is there.

use crate::part_color::ColorSamples;
use crate::part_compare::PartAssignment;
use crate::plane::AXIS_NAMES;
use crate::ruler::number;
use crate::sheet::Sheet;
use cincel_render::View;
use cincel_scene::{PartSpec, Spec};

/// Views disagreeing by more than this share of the part's size are reported…
const DISAGREEMENT_FRACTION: f64 = 0.03;
/// …and by more than this many art pixels, so antialiasing never counts.
const MIN_DISAGREEMENT_PX: f64 = 2.0;
/// Two boxes overlapping by less than this share of the thinner one, along one axis, are neighbours
/// that both claimed the ink line between them, not parts that really interpenetrate.
const SLIVER_FRACTION: f64 = 0.1;

pub struct MeasuredSpec {
    pub spec: Spec,
    pub warnings: Vec<String>,
}

/// One view's extent of one part along one axis.
struct Extent {
    view: View,
    low: f64,
    high: f64,
    pixel: f64,
}

pub fn measure_parts(sheet: &Sheet, assignments: &[(View, Vec<PartAssignment>)]) -> Result<MeasuredSpec, String> {
    let mut extents: std::collections::BTreeMap<&str, [Vec<Extent>; 3]> = Default::default();
    let mut colors = ColorSamples::default();
    for (view, parts) in assignments {
        let reference_view = sheet.view(*view)?;
        for assignment in parts {
            colors.add(sheet, reference_view, assignment);
            let Some(bounds) = assignment.mask.bounds() else { continue };
            let corners = [(bounds.left, bounds.bottom), (bounds.right, bounds.top)]
                .map(|(column, row)| reference_view.to_model(sheet.frame_center(), column as f64, row as f64));
            let part = extents.entry(assignment.part.as_str()).or_default();
            let pixel = 1.0 / reference_view.pixels_per_unit;
            for ((axis, first), (_, second)) in corners[0].into_iter().zip(corners[1]) {
                part[axis].push(Extent { view: *view, low: first.min(second), high: first.max(second), pixel });
            }
        }
    }
    let mut measured = MeasuredSpec { spec: Spec::new(), warnings: Vec::new() };
    for (part, axes) in extents {
        let mut spec = PartSpec { min: [None; 3], max: [None; 3], color: colors.median(part) };
        for (axis, views) in axes.iter().enumerate() {
            let Some((low, high)) = union(views) else { continue };
            let warning = disagreement(part, axis, views, high - low);
            let (low, high) = if warning.is_some() { (low, high) } else { average(views) };
            (spec.min[axis], spec.max[axis]) = (Some(low), Some(high));
            measured.warnings.extend(warning);
        }
        measured.spec.insert(part.to_string(), spec);
    }
    separate_neighbours(&mut measured.spec);
    Ok(measured)
}

/// Where two parts overlap by a sliver along one axis, both edges move to the sliver's middle, so
/// parts that touch in the art touch in the spec instead of overlapping by an ink line's width.
fn separate_neighbours(spec: &mut Spec) {
    let names: Vec<String> = spec.keys().cloned().collect();
    for (index, first) in names.iter().enumerate() {
        for second in &names[index + 1..] {
            let (a, b) = (spec[first], spec[second]);
            let Some((axis, a_is_below)) = sliver_axis(&a, &b) else { continue };
            let (low_part, high_part) = if a_is_below { (first, second) } else { (second, first) };
            let middle = (spec[low_part].max[axis].unwrap_or(0.0) + spec[high_part].min[axis].unwrap_or(0.0)) / 2.0;
            if let Some(part) = spec.get_mut(low_part) {
                part.max[axis] = Some(middle);
            }
            if let Some(part) = spec.get_mut(high_part) {
                part.min[axis] = Some(middle);
            }
        }
    }
}

/// The one axis along which two overlapping boxes overlap only by a sliver, and whether `first`
/// is the lower of the two there; `None` when they are apart, unknown, or truly interpenetrate.
fn sliver_axis(first: &PartSpec, second: &PartSpec) -> Option<(usize, bool)> {
    let mut sliver = None;
    for axis in 0..3 {
        let (first_low, first_high) = (first.min[axis]?, first.max[axis]?);
        let (second_low, second_high) = (second.min[axis]?, second.max[axis]?);
        let overlap = first_high.min(second_high) - first_low.max(second_low);
        if overlap <= 0.0 {
            return None;
        }
        let thinner = (first_high - first_low).min(second_high - second_low);
        if overlap < thinner * SLIVER_FRACTION {
            if sliver.is_some() {
                return None; // slivers on two axes: an edge contact, leave it alone
            }
            sliver = Some((axis, first_low < second_low));
        }
    }
    sliver
}

fn union(views: &[Extent]) -> Option<(f64, f64)> {
    let low = views.iter().map(|extent| extent.low).reduce(f64::min)?;
    let high = views.iter().map(|extent| extent.high).reduce(f64::max)?;
    Some((low, high))
}

fn average(views: &[Extent]) -> (f64, f64) {
    let count = views.len() as f64;
    let low = views.iter().map(|extent| extent.low).sum::<f64>() / count;
    let high = views.iter().map(|extent| extent.high).sum::<f64>() / count;
    (low, high)
}

fn disagreement(part: &str, axis: usize, views: &[Extent], size: f64) -> Option<String> {
    let coarsest_pixel = views.iter().map(|extent| extent.pixel).reduce(f64::max)?;
    let tolerance = (size * DISAGREEMENT_FRACTION).max(MIN_DISAGREEMENT_PX * coarsest_pixel);
    let spread = |value: fn(&Extent) -> f64| {
        let values = views.iter().map(value);
        values.clone().reduce(f64::max).unwrap_or(0.0) - values.reduce(f64::min).unwrap_or(0.0)
    };
    if spread(|extent| extent.low) <= tolerance && spread(|extent| extent.high) <= tolerance {
        return None;
    }
    let listed: Vec<String> = views
        .iter()
        .map(|extent| format!("{} {}..{}", view_word(extent.view), number(extent.low), number(extent.high)))
        .collect();
    Some(format!(
        "{part} {}: views disagree ({}); kept the union, check whether a view hides part of it or a region is wrong",
        AXIS_NAMES[axis],
        listed.join(", ")
    ))
}

fn view_word(view: View) -> String {
    format!("{view:?}").to_lowercase()
}

/// "base 80x80x10 at [0,0,5]", like run reports, with `?` where no view shows an axis.
pub fn spec_line(part: &str, spec: &PartSpec) -> String {
    let show = |value: Option<f64>| value.map_or_else(|| "?".to_string(), number);
    let size: Vec<String> = spec.size().into_iter().map(show).collect();
    let center: Vec<String> = spec.center().into_iter().map(show).collect();
    let color = spec.color_hex().map(|hex| format!(" color {hex}")).unwrap_or_default();
    format!("{part} {} at [{}]{color}", size.join("x"), center.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(min: [f64; 3], max: [f64; 3]) -> PartSpec {
        PartSpec { min: min.map(Some), max: max.map(Some), color: None }
    }

    #[test]
    fn neighbours_sharing_an_ink_line_meet_in_its_middle_and_real_overlaps_stay() {
        let mut spec = Spec::from([
            ("base".to_string(), boxed([-40.0, -40.0, 0.0], [40.0, 40.0, 10.6])),
            ("glass".to_string(), boxed([-30.0, -30.0, 10.0], [30.0, 30.0, 80.0])),
            ("pin".to_string(), boxed([-2.0, -2.0, 5.0], [2.0, 2.0, 40.0])),
        ]);
        separate_neighbours(&mut spec);
        assert_eq!(spec["base"].max[2], Some(10.3));
        assert_eq!(spec["glass"].min[2], Some(10.3));
        // The pin runs deep into both: a real overlap, not an ink line.
        assert_eq!(spec["pin"], boxed([-2.0, -2.0, 5.0], [2.0, 2.0, 40.0]));
    }
}
