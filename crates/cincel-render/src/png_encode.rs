//! PNG encoding of a rendered image with fast compression (fdeflate through the `png` crate).

use crate::error::RenderError;
use crate::image::RenderedImage;

const BYTES_PER_PIXEL: u64 = 4;

/// Encodes `image.rgba` as an 8-bit RGBA PNG.
pub fn encode_png(image: &RenderedImage) -> Result<Vec<u8>, RenderError> {
    let expected_len = u64::from(image.width) * u64::from(image.height) * BYTES_PER_PIXEL;
    if image.width == 0 || image.height == 0 || image.rgba.len() as u64 != expected_len {
        return Err(RenderError::ImageBufferMismatch {
            width: image.width,
            height: image.height,
            rgba_len: image.rgba.len(),
        });
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let encoding_error = |error: png::EncodingError| RenderError::PngEncoding { reason: error.to_string() };
    let mut writer = encoder.write_header().map_err(encoding_error)?;
    writer.write_image_data(&image.rgba).map_err(encoding_error)?;
    writer.finish().map_err(encoding_error)?;
    Ok(bytes)
}
