//! Renders the hand-built sample assembly to `examples/out/` for visual checks:
//! `sample.png` (default quad sheet with part labels), `sample_all_views.png` (the six axis
//! views in one row) and `sample_highlight.png` (barrel highlighted).

mod scene_kit;

use cincel_render::{Framing, RenderOptions, View, encode_png, render};
use std::error::Error;
use std::path::Path;

const ALL_VIEWS_SIZE_PX: u32 = 256;

fn main() -> Result<(), Box<dyn Error>> {
    let scene = scene_kit::sample_scene(scene_kit::PREVIEW_DETAIL);
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("out");
    std::fs::create_dir_all(&output)?;

    let mut labelled = RenderOptions::default();
    labelled.overlays.part_labels = true;
    let all_views = RenderOptions {
        views: vec![View::Front, View::Back, View::Left, View::Right, View::Top, View::Bottom],
        view_size_px: ALL_VIEWS_SIZE_PX,
        ..RenderOptions::default()
    };
    let highlight = RenderOptions {
        highlight_part: Some("barrel".into()),
        framing: Framing::Fit { margin_fraction: 0.15 },
        ..RenderOptions::default()
    };
    for (name, options) in [("sample", labelled), ("sample_all_views", all_views), ("sample_highlight", highlight)] {
        let image = render(&scene, &options)?;
        let path = output.join(format!("{name}.png"));
        std::fs::write(&path, encode_png(&image)?)?;
        println!("wrote {} ({}x{})", path.display(), image.width, image.height);
    }
    Ok(())
}
