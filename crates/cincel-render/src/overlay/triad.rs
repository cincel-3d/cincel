//! Axis triad in the lower-right corner: X red, Y green, Z blue arrows as seen from the view.
//! An axis pointing straight at or away from the viewer is drawn end-on (⊙ toward, ⊗ away).

use super::canvas::Canvas;
use super::font::{CAP_HEIGHT, GLYPH_WIDTH};
use super::text::{draw_text, padded};
use crate::camera::Camera;
use crate::style::{self, Srgb};

const ARM_FONT_PIXELS: f64 = 12.0;
const STROKE_FONT_PIXELS: f64 = 1.0;
const ARROWHEAD_FONT_PIXELS: f64 = 3.5;
/// cos and sin of the 25° between an arrowhead barb and its shaft.
const ARROWHEAD_COSINE: f64 = 0.906_307_787;
const ARROWHEAD_SINE: f64 = 0.422_618_262;
/// Shorter on screen than this fraction of the arm, an axis reads as pointing at the viewer.
const END_ON_FRACTION: f64 = 0.2;
const MARKER_RADIUS_FONT_PIXELS: f64 = 3.0;
/// Room past an arm's tip for its letter.
const LABEL_ROOM_FONT_PIXELS: f64 = 7.0;

struct Axis {
    direction: [f32; 3],
    color: Srgb,
    name: &'static str,
}

const AXES: [Axis; 3] = [
    Axis { direction: [1.0, 0.0, 0.0], color: style::AXIS_X, name: "X" },
    Axis { direction: [0.0, 1.0, 0.0], color: style::AXIS_Y, name: "Y" },
    Axis { direction: [0.0, 0.0, 1.0], color: style::AXIS_Z, name: "Z" },
];

pub(super) fn draw(canvas: &mut Canvas, camera: &Camera, scale: i64, inset: i64) {
    let font_pixel = scale as f64;
    let reach = (ARM_FONT_PIXELS + LABEL_ROOM_FONT_PIXELS) * font_pixel;
    let origin = [canvas.width(), canvas.height()].map(|extent| extent as f64 - inset as f64 - reach);
    let corner = origin.map(|coordinate| (coordinate - reach) as i64);
    let span = (2.0 * reach) as i64;
    canvas.fill_rect(padded(corner, [span, span], 0), style::LABEL_BACKDROP, style::LABEL_BACKDROP_OPACITY);
    // Farthest axis first, so the axis nearest the viewer is drawn on top.
    let mut axes: Vec<(&Axis, [f32; 3])> =
        AXES.iter().map(|axis| (axis, camera.view_direction(axis.direction))).collect();
    axes.sort_by(|a, b| a.1[2].total_cmp(&b.1[2]));
    for (axis, view_direction) in axes {
        let screen = [f64::from(view_direction[0]), -f64::from(view_direction[1])];
        if screen[0].hypot(screen[1]) < END_ON_FRACTION {
            draw_end_on(canvas, axis, origin, view_direction[2] > 0.0, scale);
        } else {
            draw_arrow(canvas, axis, origin, screen, scale);
        }
    }
    canvas.fill_circle(origin, STROKE_FONT_PIXELS * font_pixel, style::TEXT);
}

fn draw_arrow(canvas: &mut Canvas, axis: &Axis, origin: [f64; 2], screen: [f64; 2], scale: i64) {
    let font_pixel = scale as f64;
    let arm = ARM_FONT_PIXELS * font_pixel;
    let tip = [origin[0] + screen[0] * arm, origin[1] + screen[1] * arm];
    let stroke = STROKE_FONT_PIXELS * font_pixel;
    canvas.stroke_segment(origin, tip, stroke, axis.color, 1.0);
    let length = screen[0].hypot(screen[1]);
    let back = [-screen[0] / length, -screen[1] / length];
    let barb_length = ARROWHEAD_FONT_PIXELS * font_pixel;
    for side in [-1.0, 1.0] {
        let barb = [
            back[0] * ARROWHEAD_COSINE - side * back[1] * ARROWHEAD_SINE,
            side * back[0] * ARROWHEAD_SINE + back[1] * ARROWHEAD_COSINE,
        ];
        let end = [tip[0] + barb[0] * barb_length, tip[1] + barb[1] * barb_length];
        canvas.stroke_segment(tip, end, stroke, axis.color, 1.0);
    }
    let label_distance = arm + LABEL_ROOM_FONT_PIXELS * font_pixel * 0.5;
    let label_center = [origin[0] - back[0] * label_distance, origin[1] - back[1] * label_distance];
    draw_letter(canvas, axis, label_center, scale);
}

fn draw_end_on(canvas: &mut Canvas, axis: &Axis, origin: [f64; 2], is_toward_viewer: bool, scale: i64) {
    let font_pixel = scale as f64;
    let radius = MARKER_RADIUS_FONT_PIXELS * font_pixel;
    let stroke = STROKE_FONT_PIXELS * font_pixel;
    canvas.stroke_circle(origin, radius, stroke, axis.color);
    if is_toward_viewer {
        canvas.fill_circle(origin, stroke, axis.color);
    } else {
        let arm = radius * std::f64::consts::FRAC_1_SQRT_2;
        for (from_x, to_x) in [(-arm, arm), (arm, -arm)] {
            let from = [origin[0] + from_x, origin[1] - arm];
            let to = [origin[0] + to_x, origin[1] + arm];
            canvas.stroke_segment(from, to, stroke, axis.color, 1.0);
        }
    }
    // Lower left of the marker, clear of arms that leave the origin rightward or upward.
    let offset = radius + LABEL_ROOM_FONT_PIXELS * font_pixel * 0.5;
    draw_letter(canvas, axis, [origin[0] - offset, origin[1] + offset], scale);
}

fn draw_letter(canvas: &mut Canvas, axis: &Axis, center: [f64; 2], scale: i64) {
    let half_width = (GLYPH_WIDTH as i64 * scale) as f64 * 0.5;
    let half_height = (CAP_HEIGHT as i64 * scale) as f64 * 0.5;
    let top_left = [(center[0] - half_width).round() as i64, (center[1] - half_height).round() as i64];
    draw_text(canvas, axis.name, top_left, scale, axis.color);
}
