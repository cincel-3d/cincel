//! Scene textures as glTF images (PNG inside the GLB), samplers and textures, written the first
//! time a part uses them. Pixel art and palettes sample nearest so texel edges stay hard; painted
//! atlases sample with mipmaps.

use crate::ExportError;
use crate::binary_buffer::BinaryBuffer;
use crate::gltf_accessors::push_image_view;
use cincel_scene::Texture;
use gltf_json as json;
use json::texture::{MagFilter, MinFilter, Sampler, WrappingMode};
use json::validation::Checked::Valid;

const PNG_MIME_TYPE: &str = "image/png";

#[derive(Default)]
pub(crate) struct TextureTable {
    written: Vec<(usize, json::Index<json::Texture>)>,
}

impl TextureTable {
    /// The glTF texture for scene texture `index`, writing it on first use.
    pub fn index_for(
        &mut self,
        root: &mut json::Root,
        buffer: &mut BinaryBuffer,
        textures: &[Texture],
        index: usize,
    ) -> Result<json::Index<json::Texture>, ExportError> {
        if let Some((_, written)) = self.written.iter().find(|(seen, _)| *seen == index) {
            return Ok(*written);
        }
        let texture = &textures[index];
        let view = push_image_view(root, buffer, &encode_png(texture)?);
        let image = root.push(json::Image {
            buffer_view: Some(view),
            mime_type: Some(json::image::MimeType(PNG_MIME_TYPE.to_owned())),
            name: Some(format!("texture_{index}")),
            uri: None,
            extensions: None,
            extras: None,
        });
        let sampler = root.push(sampler_for(texture));
        let written = root.push(json::Texture {
            name: None,
            sampler: Some(sampler),
            source: image,
            extensions: None,
            extras: None,
        });
        self.written.push((index, written));
        Ok(written)
    }
}

fn sampler_for(texture: &Texture) -> Sampler {
    let (mag, min) = if texture.is_pixel_art {
        (MagFilter::Nearest, MinFilter::Nearest)
    } else {
        (MagFilter::Linear, MinFilter::LinearMipmapLinear)
    };
    Sampler {
        mag_filter: Some(Valid(mag)),
        min_filter: Some(Valid(min)),
        // Atlases and palettes never tile; clamping keeps edge texels from wrapping around.
        wrap_s: Valid(WrappingMode::ClampToEdge),
        wrap_t: Valid(WrappingMode::ClampToEdge),
        ..Default::default()
    }
}

fn encode_png(texture: &Texture) -> Result<Vec<u8>, ExportError> {
    let failed = |error: png::EncodingError| ExportError::TextureEncoding { message: error.to_string() };
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, texture.width as u32, texture.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(&texture.rgba).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(bytes)
}
