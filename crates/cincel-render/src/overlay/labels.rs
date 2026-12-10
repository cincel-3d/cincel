//! The view name in the upper-left corner and part names at their projected centers. Part labels
//! that would cover an earlier one slide vertically and keep a leader line to their anchor.

use super::canvas::{Canvas, PixelRect};
use super::text::{draw_label, padded, text_size};
use crate::camera::Camera;
use crate::math::midpoint;
use crate::prepare::PreparedScene;
use crate::style;
use crate::view::View;

/// Vertical slots tried for a colliding label: 0, +1, -1, +2, -2, ... label heights away.
const PLACEMENT_SLOTS: i64 = 9;
const ANCHOR_RADIUS_FONT_PIXELS: f64 = 1.5;
const LEADER_WIDTH_FONT_PIXELS: f64 = 0.5;

pub(super) fn draw_view_label(canvas: &mut Canvas, view: View, scale: i64, inset: i64) {
    draw_label(canvas, view.label(), [inset, inset], scale);
}

/// Each part's name centered on its bounding-box center; parts without geometry get none.
pub(super) fn draw_part_labels(canvas: &mut Canvas, camera: &Camera, scene: &PreparedScene, scale: i64) {
    let mut placed: Vec<PixelRect> = Vec::new();
    for part in &scene.parts {
        let Some((minimum, maximum)) = part.bounds else {
            continue;
        };
        let [x, y, _depth] = camera.project(midpoint(minimum, maximum));
        let anchor = [x, y];
        let size = text_size(part.name, scale);
        let centered = [x.round() as i64 - size[0] / 2, y.round() as i64 - size[1] / 2];
        let top_left = free_position(centered, size, scale, &placed);
        if top_left != centered {
            draw_leader(canvas, anchor, top_left, size, scale);
        }
        draw_label(canvas, part.name, top_left, scale);
        placed.push(padded(top_left, size, scale));
    }
}

/// First vertical slot whose backdrop overlaps no placed label; the centered spot if none is free.
fn free_position(centered: [i64; 2], size: [i64; 2], scale: i64, placed: &[PixelRect]) -> [i64; 2] {
    let step = padded(centered, size, scale).height + 1;
    (0..PLACEMENT_SLOTS)
        .map(|slot| {
            let distance = (slot + 1) / 2;
            let direction = if slot % 2 == 1 { 1 } else { -1 };
            [centered[0], centered[1] + direction * distance * step]
        })
        .find(|&top_left| {
            let backdrop = padded(top_left, size, scale);
            placed.iter().all(|other| !overlaps(backdrop, *other))
        })
        .unwrap_or(centered)
}

fn draw_leader(canvas: &mut Canvas, anchor: [f64; 2], top_left: [i64; 2], size: [i64; 2], scale: i64) {
    let font_pixel = scale as f64;
    let label_center_x = (top_left[0] + size[0] / 2) as f64;
    let is_below = top_left[1] as f64 > anchor[1];
    let near_edge = if is_below { top_left[1] } else { top_left[1] + size[1] } as f64;
    canvas.stroke_segment(anchor, [label_center_x, near_edge], LEADER_WIDTH_FONT_PIXELS * font_pixel, style::TEXT, 1.0);
    canvas.fill_circle(anchor, ANCHOR_RADIUS_FONT_PIXELS * font_pixel, style::TEXT);
}

fn overlaps(a: PixelRect, b: PixelRect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}
