//! The model's texture as PNG bytes.

use crate::model::Model;

pub fn texture_png(model: &Model) -> Result<Vec<u8>, String> {
    let failed = |error: png::EncodingError| format!("cannot encode the model texture: {error}");
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, model.texture_side, model.texture_side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(&model.rgba).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(bytes)
}
