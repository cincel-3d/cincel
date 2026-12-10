//! Material options from scripts: hex sRGB colors plus PBR factors in 0..1.

use cincel_scene::Material;

pub(crate) fn parse_material(
    color: Option<&str>,
    metallic: Option<f64>,
    roughness: Option<f64>,
) -> Result<Material, String> {
    let mut material = Material::default();
    if let Some(color) = color {
        material.base_color = parse_hex(color)?;
    }
    if let Some(metallic) = metallic {
        material.metallic = unit_factor("metallic", metallic)?;
    }
    if let Some(roughness) = roughness {
        material.roughness = unit_factor("roughness", roughness)?;
    }
    Ok(material)
}

fn unit_factor(name: &str, value: f64) -> Result<f32, String> {
    if (0.0..=1.0).contains(&value) {
        return Ok(value as f32);
    }
    Err(format!("{name} = {value} must be between 0 and 1"))
}

fn parse_hex(text: &str) -> Result<[f32; 4], String> {
    let invalid = || format!("color \"{text}\" is not valid; use \"#rgb\", \"#rrggbb\" or \"#rrggbbaa\"");
    let digits = text.strip_prefix('#').ok_or_else(invalid)?;
    let expanded: String = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => digits.to_string(),
        _ => return Err(invalid()),
    };
    let channel = |index: usize| {
        expanded
            .get(index * 2..index * 2 + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .map(|value| f32::from(value) / 255.0)
    };
    let alpha = if expanded.len() == 8 { channel(3).ok_or_else(invalid)? } else { 1.0 };
    Ok([channel(0).ok_or_else(invalid)?, channel(1).ok_or_else(invalid)?, channel(2).ok_or_else(invalid)?, alpha])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_long_hex_agree() {
        assert_eq!(parse_hex("#f80").unwrap(), parse_hex("#ff8800").unwrap());
        assert!(parse_hex("red").unwrap_err().contains("#rrggbb"));
    }
}
