//! How each orthographic view's image axes map to model axes (same conventions as the renderer:
//! +X width, +Y depth, +Z up; the front view looks along +Y).

use cincel_render::View;

/// A model axis with a direction: `axis` 0 = X, 1 = Y, 2 = Z.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedAxis {
    pub axis: usize,
    pub positive: bool,
}

impl SignedAxis {
    pub fn sign(self) -> f64 {
        if self.positive { 1.0 } else { -1.0 }
    }
}

const fn signed(axis: usize, positive: bool) -> SignedAxis {
    SignedAxis { axis, positive }
}

/// Model directions of the image's right and up for an orthographic view; `None` for the isometric view.
pub fn image_axes(view: View) -> Option<(SignedAxis, SignedAxis)> {
    Some(match view {
        View::Front => (signed(0, true), signed(2, true)),
        View::Back => (signed(0, false), signed(2, true)),
        View::Left => (signed(1, false), signed(2, true)),
        View::Right => (signed(1, true), signed(2, true)),
        View::Top => (signed(0, true), signed(1, true)),
        View::Bottom => (signed(0, true), signed(1, false)),
        View::Iso => return None,
    })
}

pub const AXIS_NAMES: [&str; 3] = ["x", "y", "z"];

pub fn parse_view(name: &str) -> Result<View, String> {
    Ok(match name.to_ascii_lowercase().as_str() {
        "front" => View::Front,
        "back" => View::Back,
        "left" => View::Left,
        "right" | "side" => View::Right,
        "top" => View::Top,
        "bottom" => View::Bottom,
        other => return Err(format!("unknown view `{other}`; use front, back, left, right, top or bottom")),
    })
}

pub fn parse_axis(name: &str) -> Result<usize, String> {
    AXIS_NAMES
        .iter()
        .position(|axis| axis.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("unknown axis `{name}`; use x, y or z"))
}
