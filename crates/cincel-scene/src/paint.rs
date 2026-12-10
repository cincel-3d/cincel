//! How a scene is painted for export beyond its flat part colors: texture coordinates, vertex
//! colors and the images they point into. Plain data, filled by the texturing code and read by
//! the exporters, so neither depends on the other.

/// An sRGB image with straight alpha, rows top to bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// Sampled without smoothing: palettes and pixel art must keep hard texel edges.
    pub is_pixel_art: bool,
}

/// Paint of one part, per triangle corner; an empty list means the part has none of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartPaint {
    /// Texture coordinates, 0..1 with v pointing up (exporters flip it where their format needs).
    pub corner_uvs: Vec<[[f32; 2]; 3]>,
    /// sRGB colors with straight alpha, 0..1.
    pub corner_colors: Vec<[[f32; 4]; 3]>,
    /// Index into [`ScenePaint::textures`] of the image `corner_uvs` point into.
    pub texture: Option<usize>,
}

/// Paint for every part of a scene, in the scene's part order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScenePaint {
    pub parts: Vec<PartPaint>,
    pub textures: Vec<Texture>,
}
