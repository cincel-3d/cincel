//! Compares a model against the reference art, view by view, and reports what to fix in the
//! agent's terms: grid cells, part names and model units.

use crate::align::{best_shift, shifted};
use crate::canvas::{WorkingCanvas, build};
use crate::line_compare::{LineComparison, compare_lines};
use crate::mask::Mask;
use crate::metrics::{EdgeDistances, SilhouetteMetrics, compare as silhouette_metrics};
use crate::part_compare::{PartAssignment, part_lines};
use crate::plane::{AXIS_NAMES, image_axes};
use crate::sheet::Sheet;
use crate::zones::{PartOutside, Zone, error_zones, parts_outside, shifted_ids};
use cincel_render::View;
use cincel_scene::Scene;

/// Placement search range, as a fraction of the art's long side.
const MAX_SHIFT_FRACTION: f64 = 0.1;
/// Contour tolerance: 1% of the art's long side, never under 1.5 working pixels.
const TOLERANCE_FRACTION: f64 = 0.01;
const MIN_TOLERANCE_PX: f64 = 1.5;
/// Zones smaller than a quarter of a cell are noise along the contour, not a fix to make.
const MIN_ZONE_CELL_FRACTION: f64 = 0.04;
const ZONES_REPORTED: usize = 3;
/// Parts with less of their silhouette outside the art than this are fine.
const MIN_OUTSIDE_FRACTION: f64 = 0.03;

pub struct ViewComparison {
    pub canvas: WorkingCanvas,
    /// Model silhouette and part ids after the best-overlap shift.
    pub aligned_model: Mask,
    pub aligned_ids: Vec<u16>,
    pub shift_px: [i64; 2],
    pub tolerance_px: f64,
    pub metrics: SilhouetteMetrics,
    pub zones: Vec<Zone>,
    pub outside: Vec<PartOutside>,
    /// Per-part lines for the parts the agent assigned to art regions in this view.
    pub part_lines: Vec<String>,
    pub lines: Option<LineComparison>,
}

pub fn compare_view(
    sheet: &Sheet,
    view: View,
    scene: &Scene,
    assignments: &[PartAssignment],
) -> Result<ViewComparison, String> {
    let reference_view = sheet.view(view)?;
    let canvas = build(sheet, reference_view, scene)?;
    let art_long_side = canvas.region.width().max(canvas.region.height()) as f64;
    let shift_px = if canvas.model.count() == 0 {
        [0, 0]
    } else {
        best_shift(&canvas.reference, &canvas.model, (art_long_side * MAX_SHIFT_FRACTION).ceil() as i64)
    };
    let aligned_model = shifted(&canvas.model, shift_px);
    let aligned_ids = shifted_ids(&canvas.part_ids, canvas.side, shift_px);
    let tolerance_px = (art_long_side * TOLERANCE_FRACTION).max(MIN_TOLERANCE_PX);
    let edges = EdgeDistances::new(&canvas.reference, &aligned_model);
    let metrics = silhouette_metrics(&canvas.reference, &aligned_model, &edges, tolerance_px);
    let min_zone_px = (canvas.cell_px * canvas.cell_px * MIN_ZONE_CELL_FRACTION) as usize;
    let mut zones = error_zones(&canvas, &aligned_model, &aligned_ids, &reference_view.grid, &edges, tolerance_px);
    zones.retain(|zone| zone.missing_px + zone.extra_px >= min_zone_px.max(1));
    zones.truncate(ZONES_REPORTED);
    let mut outside = parts_outside(&canvas, &aligned_ids, scene.parts.len(), &edges, tolerance_px);
    outside.retain(|part| part.outside_fraction >= MIN_OUTSIDE_FRACTION);
    let part_lines = part_lines(&canvas, reference_view, &aligned_ids, scene, assignments);
    let lines =
        compare_lines(&canvas, reference_view, &aligned_model, &shifted(&canvas.model_lines, shift_px), tolerance_px);
    Ok(ViewComparison {
        canvas,
        aligned_model,
        aligned_ids,
        shift_px,
        tolerance_px,
        metrics,
        zones,
        outside,
        part_lines,
        lines,
    })
}

impl ViewComparison {
    /// Compact report: score line, sizes, placement, the worst cells and parts.
    pub fn report(&self, scene: &Scene) -> String {
        let units = scene.units.symbol();
        let per_px = 1.0 / self.canvas.pixels_per_unit;
        let metrics = &self.metrics;
        let mut lines = vec![format!(
            "{}: match {:.2} | contour {:.0}% within {}{units} | mean {} worst {}",
            view_name(self.canvas.view),
            metrics.iou,
            metrics.contour_score * 100.0,
            number(self.tolerance_px * per_px),
            number(metrics.mean_distance * per_px),
            number(metrics.worst_distance * per_px),
        )];
        if let Some(sizes) = self.size_line() {
            lines.push(format!("  size {sizes}"));
        }
        if let Some(placement) = self.placement_line(per_px) {
            lines.push(format!("  {placement}"));
        }
        let area_per_px = per_px * per_px;
        let zones: Vec<String> = self.zones.iter().map(|zone| zone_text(zone, area_per_px, units, scene)).collect();
        if !zones.is_empty() {
            lines.push(format!("  fix: {}", zones.join(" | ")));
        }
        let outside: Vec<String> = self
            .outside
            .iter()
            .map(|part| format!("{} {:.0}%", scene.parts[part.part].name, part.outside_fraction * 100.0))
            .collect();
        if !outside.is_empty() {
            lines.push(format!("  outside art: {}", outside.join(", ")));
        }
        lines.extend(self.part_lines.iter().cloned());
        if let Some(comparison) = &self.lines {
            lines.push(comparison.line(units));
        }
        lines.join("\n")
    }

    fn size_line(&self) -> Option<String> {
        let (art, model) = (self.canvas.reference.bounds()?, self.aligned_model.bounds()?);
        let (right, up) = image_axes(self.canvas.view)?;
        let per_px = 1.0 / self.canvas.pixels_per_unit;
        let describe = |axis: usize, model_px: usize, art_px: usize| {
            let (model_size, art_size) = (model_px as f64 * per_px, art_px as f64 * per_px);
            let change = (model_size - art_size) / art_size * 100.0;
            if change.abs() < 1.0 {
                format!("{} {} ok", AXIS_NAMES[axis], number(model_size))
            } else {
                format!("{} {} vs art {} ({:+.0}%)", AXIS_NAMES[axis], number(model_size), number(art_size), change)
            }
        };
        Some(format!(
            "{} | {}",
            describe(right.axis, model.width(), art.width()),
            describe(up.axis, model.height(), art.height())
        ))
    }

    /// Where the model sits relative to the art's frame, when it is off by more than the tolerance.
    fn placement_line(&self, per_px: f64) -> Option<String> {
        let (right, up) = image_axes(self.canvas.view)?;
        // The model was moved by shift_px to fit the art, so it sits at minus that shift.
        let offsets = [(right, -self.shift_px[0] as f64 * right.sign()), (up, self.shift_px[1] as f64 * up.sign())];
        let off: Vec<String> = offsets
            .iter()
            .filter(|(_, pixels)| pixels.abs() > self.tolerance_px)
            .map(|(axis, pixels)| format!("{} {:+}", AXIS_NAMES[axis.axis], number(pixels * per_px)))
            .collect();
        (!off.is_empty()).then(|| format!("model sits {} from the art (compared after aligning)", off.join(" ")))
    }
}

fn zone_text(zone: &Zone, area_per_px: f64, units: &str, scene: &Scene) -> String {
    let mut parts = Vec::new();
    if zone.missing_px > 0 {
        parts.push(format!("missing {}{units}²", number(zone.missing_px as f64 * area_per_px)));
    }
    if zone.extra_px > 0 {
        let owner = zone.extra_part.map(|part| format!(" ({})", scene.parts[part].name)).unwrap_or_default();
        parts.push(format!("extra {}{units}²{owner}", number(zone.extra_px as f64 * area_per_px)));
    }
    format!("{} {}", zone.cells, parts.join(" "))
}

pub fn view_name(view: View) -> String {
    format!("{view:?}").to_lowercase()
}

fn number(value: f64) -> String {
    crate::ruler::number(value)
}
