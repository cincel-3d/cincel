//! Linear-light colors of one render, laid out as lookup tables indexed by part id and outline
//! strength so that per-sample shading needs no branches.

use crate::color::srgb8_to_linear;
use crate::math::lerp_f32;
use crate::outline::Line;
use crate::prepare::PreparedScene;
use crate::style;

pub(crate) struct Palette {
    pub background: [f32; 3],
    /// Indexed by part id; entry 0 (background) is black, so lighting it yields nothing.
    pub part_colors: Vec<[f32; 3]>,
    /// How far each part id moves toward the background: 1 for the background itself, the ghost
    /// fade for parts faded by a highlight, 0 otherwise.
    pub part_fades: Vec<f32>,
    /// Indexed by `Line::strength`.
    pub line_colors: [[f32; 3]; Line::LEVELS],
    pub line_opacities: [f32; Line::LEVELS],
}

impl Palette {
    pub fn new(scene: &PreparedScene) -> Self {
        let background = srgb8_to_linear(style::BACKGROUND);
        let strong_line = srgb8_to_linear(style::OUTLINE);
        let faint_line = mix(strong_line, background, style::FAINT_OUTLINE_FADE);
        let part_colors =
            std::iter::once([0.0; 3]).chain(scene.parts.iter().map(|part| part.base_color_linear)).collect();
        let part_fades = std::iter::once(1.0)
            .chain(scene.parts.iter().map(|part| if part.is_emphasized { 0.0 } else { style::GHOST_FADE }))
            .collect();
        Self {
            background,
            part_colors,
            part_fades,
            line_colors: [background, faint_line, strong_line],
            line_opacities: [0.0, style::OUTLINE_OPACITY, style::OUTLINE_OPACITY],
        }
    }
}

pub(crate) fn mix(from: [f32; 3], to: [f32; 3], amount: f32) -> [f32; 3] {
    std::array::from_fn(|channel| lerp_f32(from[channel], to[channel], amount))
}
