//! Preview lighting: soft hemisphere ambient, one key light from the upper left and a little rim
//! light on grazing surfaces. Lights follow the camera, so every view reads equally well and the
//! three visible faces of a box in the isometric view get three distinct tones.

use crate::math::{dot_f32, lerp_f32};

/// Unit vector toward the key light in view space `[right, up, toward viewer]`.
const KEY_DIRECTION: [f32; 3] = [-0.36, 0.48, 0.80];
const KEY_COLOR: [f32; 3] = [0.62, 0.60, 0.56];
const SKY_COLOR: [f32; 3] = [0.50, 0.52, 0.56];
const GROUND_COLOR: [f32; 3] = [0.25, 0.24, 0.23];
const RIM_STRENGTH: f32 = 0.3;

/// Light arriving at each sample of a row from its quantized view-space normal, per RGB channel.
/// Branch-free so the loop vectorizes.
pub(crate) fn irradiance_row(normals: [&[i16]; 3], light: &mut [Vec<f32>; 3]) {
    let count = normals[0].len();
    let [right, up, toward] = normals.map(|axis| &axis[..count]);
    let [red, green, blue] = light.each_mut().map(|channel| &mut channel[..count]);
    for index in 0..count {
        let normal = [right[index], up[index], toward[index]].map(f32::from);
        [red[index], green[index], blue[index]] = irradiance(normal);
    }
}

/// Light arriving at a surface with view-space `normal` (any length), per RGB channel. A zero
/// normal, which only degenerate triangles produce, is lit like a surface seen edge-on.
#[inline(always)]
fn irradiance(normal: [f32; 3]) -> [f32; 3] {
    let length_squared = dot_f32(normal, normal);
    let inverse_length = if length_squared > 0.0 { 1.0 / length_squared.sqrt() } else { 0.0 };
    let unit = normal.map(|component| component * inverse_length);
    let sky_amount = 0.5 + 0.5 * unit[1];
    let key_amount = dot_f32(unit, KEY_DIRECTION).max(0.0);
    let grazing = 1.0 - unit[2].max(0.0);
    let rim = grazing * grazing * grazing * RIM_STRENGTH;
    std::array::from_fn(|channel| {
        lerp_f32(GROUND_COLOR[channel], SKY_COLOR[channel], sky_amount) + KEY_COLOR[channel] * key_amount + rim
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brightness(normal: [f32; 3]) -> f32 {
        irradiance(normal).iter().sum()
    }

    #[test]
    fn key_direction_is_unit_length() {
        assert!((dot_f32(KEY_DIRECTION, KEY_DIRECTION) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn isometric_box_faces_get_distinct_tones() {
        // View-space normals of a box's top, front (-Y) and right (+X) faces in the iso view.
        let top = brightness([0.0, 0.816, 0.577]);
        let front = brightness([-0.707, -0.408, 0.577]);
        let right = brightness([0.707, -0.408, 0.577]);
        assert!(top > front + 0.3 && front > right + 0.3, "{top} {front} {right}");
    }
}
