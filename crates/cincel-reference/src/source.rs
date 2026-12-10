//! Reads reference art from disk into RGBA pixels.

use std::path::Path;

pub struct SourceImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// Larger art is scaled down first: past this many pixels on a side, detail stops helping the
/// comparison and only costs time.
const MAX_SOURCE_SIDE: u32 = 4096;

pub fn read_image(path: &Path) -> Result<SourceImage, String> {
    let decoded = image::open(path).map_err(|error| format!("could not read the image {}: {error}", path.display()))?;
    let decoded = if decoded.width().max(decoded.height()) > MAX_SOURCE_SIDE {
        decoded.resize(MAX_SOURCE_SIDE, MAX_SOURCE_SIDE, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let rgba = decoded.to_rgba8();
    Ok(SourceImage { width: rgba.width() as usize, height: rgba.height() as usize, pixels: rgba.into_raw() })
}
