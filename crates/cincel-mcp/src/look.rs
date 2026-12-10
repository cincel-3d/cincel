//! The `look` tool's options: which views to tile into one PNG, at what size, and what to mark.
//! One composite image costs fewer tokens than separate ones.

use cincel_render::{Picture, PictureRequest, View, picture};
use cincel_scene::Scene;
use serde::Deserialize;

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct LookOptions {
    /// Views among front, back, left, right, top, bottom, iso. Default: front, right, top, iso.
    #[serde(default)]
    pub views: Vec<String>,
    /// Pixels per view tile (128–1024). Default 384.
    pub size: Option<u32>,
    /// Part to draw normally while fading the rest.
    pub highlight: Option<String>,
    /// Write each part's name on the image.
    #[serde(default)]
    pub labels: bool,
}

pub fn look(scene: &Scene, options: &LookOptions) -> Result<Picture, String> {
    let views = options.views.iter().map(|name| name.parse::<View>()).collect::<Result<_, _>>()?;
    picture(
        scene,
        &PictureRequest { views, size: options.size, highlight: options.highlight.clone(), labels: options.labels },
    )
}
