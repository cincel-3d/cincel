//! Shades one row of samples: lighting from the normals (vectorized), then base color, highlight
//! fading, outlines and x-ray, all as table lookups and blends without branches.

use super::Layer;
use super::palette::{Palette, mix};
use crate::outline::Line;
use crate::shading::irradiance_row;
use crate::style;
use std::ops::Range;

/// Linear colors of one sample row, with working space for its lighting.
pub(super) struct SampleRow {
    pub colors: [Vec<f32>; 3],
    light: [Vec<f32>; 3],
    xray_light: [Vec<f32>; 3],
}

/// One layer's samples on the row being shaded.
struct LayerRow<'a> {
    parts: &'a [u16],
    lines: &'a [Line],
}

impl<'a> LayerRow<'a> {
    /// Lights `columns` of row `y` of `layer` into `light` and returns their other inputs.
    fn lit(layer: Layer<'a>, y: usize, columns: &Range<usize>, light: &mut [Vec<f32>; 3]) -> Self {
        let first = y * layer.gbuffer.width;
        let range = first + columns.start..first + columns.end;
        irradiance_row(layer.gbuffer.normals.each_ref().map(|axis| &axis[range.clone()]), light);
        Self { parts: &layer.gbuffer.part_ids[range.clone()], lines: &layer.lines[range] }
    }
}

impl SampleRow {
    pub fn new(samples_wide: usize) -> Self {
        let channels = || std::array::from_fn(|_| vec![0.0; samples_wide]);
        Self { colors: channels(), light: channels(), xray_light: channels() }
    }

    /// Shades `columns` of sample row `y` into the first `columns.len()` entries of `colors`.
    pub fn shade(&mut self, visible: Layer, xray: Option<Layer>, palette: &Palette, y: usize, columns: &Range<usize>) {
        let width = columns.len();
        let row = LayerRow::lit(visible, y, columns, &mut self.light);
        let light = self.light.each_ref().map(|channel| &channel[..width]);
        let [red, green, blue] = self.colors.each_mut().map(|channel| &mut channel[..width]);
        for x in 0..width {
            let sample_light = [light[0][x], light[1][x], light[2][x]];
            [red[x], green[x], blue[x]] = surface_color(palette, row.parts[x], row.lines[x], sample_light);
        }
        if let Some(xray) = xray {
            self.blend_hidden_highlight(row.parts, xray, palette, y, columns);
        }
    }

    /// Mixes in highlighted surfaces that other parts hide.
    fn blend_hidden_highlight(
        &mut self,
        visible_parts: &[u16],
        xray: Layer,
        palette: &Palette,
        y: usize,
        columns: &Range<usize>,
    ) {
        let width = visible_parts.len();
        let row = LayerRow::lit(xray, y, columns, &mut self.xray_light);
        let light = self.xray_light.each_ref().map(|channel| &channel[..width]);
        let [red, green, blue] = self.colors.each_mut().map(|channel| &mut channel[..width]);
        for x in 0..width {
            let hidden_part = row.parts[x];
            if hidden_part == 0 || hidden_part == visible_parts[x] {
                continue;
            }
            let hidden = surface_color(palette, hidden_part, row.lines[x], [light[0][x], light[1][x], light[2][x]]);
            [red[x], green[x], blue[x]] = mix([red[x], green[x], blue[x]], hidden, style::XRAY_OPACITY);
        }
    }
}

/// Lit, faded and outlined color of a sample of `part` with outline `line`.
#[inline(always)]
fn surface_color(palette: &Palette, part: u16, line: Line, light: [f32; 3]) -> [f32; 3] {
    let part = usize::from(part);
    let base = palette.part_colors[part];
    let lit = std::array::from_fn(|channel| base[channel] * light[channel]);
    let surface = mix(lit, palette.background, palette.part_fades[part]);
    let line = usize::from(line.strength());
    mix(surface, palette.line_colors[line], palette.line_opacities[line])
}
