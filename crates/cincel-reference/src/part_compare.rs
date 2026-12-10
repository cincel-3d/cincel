//! Part against its own piece of the art. A silhouette can match while a part sits in the wrong
//! place (the roof too low, hidden by the body); comparing each assigned part alone exposes that.

use crate::canvas::WorkingCanvas;
use crate::mask::Mask;
use crate::plane::{AXIS_NAMES, image_axes};
use crate::ruler::number;
use crate::sheet::ReferenceView;
use cincel_scene::Scene;

/// Offsets and size changes under this fraction of the part's art size are reported as ok.
const PART_TOLERANCE_FRACTION: f64 = 0.03;
/// Overlap below which a part is reported even when its box looks right (a wrong shape inside).
const MIN_PART_MATCH: f64 = 0.8;

/// A part name and where it shows in one view: a mask over the view's region pixels, from painted
/// regions or from a segmentation the agent pointed at.
pub struct PartAssignment {
    pub part: String,
    pub mask: Mask,
}

/// One line per assigned part with a problem, then one line naming the parts that match.
pub fn part_lines(
    canvas: &WorkingCanvas,
    reference_view: &ReferenceView,
    aligned_ids: &[u16],
    scene: &Scene,
    assignments: &[PartAssignment],
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut fine = Vec::new();
    for assignment in assignments {
        let Some(index) = scene.parts.iter().position(|part| part.name == assignment.part) else {
            problems.push(format!("  {}: not in the model", assignment.part));
            continue;
        };
        let art = art_part_mask(canvas, reference_view, &assignment.mask);
        let model = Mask::from_fn(canvas.side, canvas.side, |column, row| {
            aligned_ids[row * canvas.side + column] as usize == index + 1
        });
        match part_issue(canvas, &art, &model) {
            Some(issue) => problems.push(format!("  {}: {issue}", assignment.part)),
            None => fine.push(assignment.part.clone()),
        }
    }
    if !fine.is_empty() {
        problems.push(format!("  parts ok: {}", fine.join(", ")));
    }
    problems
}

/// The part's art, scaled and placed like the art silhouette on the canvas.
fn art_part_mask(canvas: &WorkingCanvas, reference_view: &ReferenceView, part: &Mask) -> Mask {
    let factor = canvas.region.width() as f64 / reference_view.mask.width as f64;
    let scaled = part.resample(factor);
    let mut placed = Mask::new(canvas.side, canvas.side);
    placed.paste(&scaled, [canvas.region.left as i64, canvas.region.top as i64]);
    placed
}

fn part_issue(canvas: &WorkingCanvas, art: &Mask, model: &Mask) -> Option<String> {
    let Some(art_box) = art.bounds() else { return Some("its art is empty in this view".into()) };
    let Some(model_box) = model.bounds() else { return Some("not visible in this view".into()) };
    let (right, up) = image_axes(canvas.view)?;
    let per_px = 1.0 / canvas.pixels_per_unit;
    let intersection = art.combine(model, |a, b| a && b).count();
    let union = art.combine(model, |a, b| a || b).count();
    let iou = intersection as f64 / union.max(1) as f64;
    let (art_center, model_center) = (art_box.center(), model_box.center());
    let tolerance = PART_TOLERANCE_FRACTION * art_box.width().max(art_box.height()) as f64;
    let mut notes = Vec::new();
    let offsets = [
        (right, (model_center[0] - art_center[0]) * right.sign()),
        (up, (art_center[1] - model_center[1]) * up.sign()),
    ];
    for (axis, pixels) in offsets {
        if pixels.abs() > tolerance.max(1.0) {
            notes.push(format!("off {} {:+}", AXIS_NAMES[axis.axis], number(pixels * per_px)));
        }
    }
    let sizes = [(right.axis, model_box.width(), art_box.width()), (up.axis, model_box.height(), art_box.height())];
    for (axis, model_px, art_px) in sizes {
        if (model_px as f64 - art_px as f64).abs() > tolerance.max(1.0) {
            notes.push(format!(
                "{} {} vs art {}",
                AXIS_NAMES[axis],
                number(model_px as f64 * per_px),
                number(art_px as f64 * per_px)
            ));
        }
    }
    if notes.is_empty() && iou >= MIN_PART_MATCH {
        return None;
    }
    Some(format!("match {iou:.2}{}{}", if notes.is_empty() { "" } else { " | " }, notes.join(", ")))
}
