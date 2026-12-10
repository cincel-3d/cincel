//! Measures the drawn silhouette inside a cell range, in model units, so the agent reads sizes
//! and positions off the art instead of estimating them from the picture.

use crate::plane::AXIS_NAMES;
use crate::sheet::{ReferenceView, Sheet};

pub fn measure(sheet: &Sheet, view: &ReferenceView, cells: Option<&str>) -> Result<String, String> {
    let mask = &view.mask;
    let area = match cells {
        Some(text) => view.grid.parse_range(text, mask.width, mask.height)?,
        None => crate::mask::PixelBox { left: 0, top: 0, right: mask.width, bottom: mask.height },
    };
    let inside = mask.crop(area);
    let label = cells.map_or_else(|| "whole view".to_string(), str::to_uppercase);
    let Some(bounds) = inside.bounds() else {
        return Ok(format!("{label}: no drawing there"));
    };
    let center = sheet.frame_center();
    let low = view.to_model(center, (area.left + bounds.left) as f64, (area.top + bounds.bottom) as f64);
    let high = view.to_model(center, (area.left + bounds.right) as f64, (area.top + bounds.top) as f64);
    let filled = inside.count() as f64 / (bounds.width() * bounds.height()) as f64;
    let spans: Vec<String> = low
        .iter()
        .zip(&high)
        .map(|((axis, first), (_, second))| {
            let (from, to) = (first.min(*second), first.max(*second));
            format!("{} {}..{} ({})", AXIS_NAMES[*axis], number(from), number(to), number(to - from))
        })
        .collect();
    Ok(format!("{label}: {}, filled {:.0}%", spans.join(", "), filled * 100.0))
}

/// One decimal, without a trailing `.0` and without `-0`.
pub fn number(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    let text = format!("{:.1}", if rounded == 0.0 { 0.0 } else { rounded });
    text.strip_suffix(".0").map_or(text.clone(), str::to_string)
}
