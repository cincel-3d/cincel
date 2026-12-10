//! Chooses how an exported GLB is colored and reports what the painting did, in one line the
//! agent can act on (how much of the model the art never shows, for instance).

use crate::reference::ReferenceDesk;
use cincel_scene::{Scene, ScenePaint};
use cincel_texture::{Projector, Tally, auto_resolution, bake, palette, vertex_colors};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PaintKind {
    Flat,
    Palette,
    Art,
    Vertex,
}

/// Surface painted from guesses above this share earns a hint to draw the missing views.
const BORROWED_WARNING: f64 = 0.05;

pub fn paint_for(
    kind: PaintKind,
    scene: &Scene,
    reference: &ReferenceDesk,
    resolution: Option<u32>,
    max_side: Option<u32>,
) -> Result<(Option<ScenePaint>, Option<String>), String> {
    match kind {
        PaintKind::Flat => Ok((None, None)),
        PaintKind::Palette => {
            let paint = palette(scene);
            let side = paint.textures[0].width;
            Ok((Some(paint), Some(format!("paint palette: one material, {side}x{side} px palette"))))
        }
        PaintKind::Art => {
            if let Some(side) = resolution.filter(|side| !side.is_power_of_two() || !(16..=8192).contains(side)) {
                return Err(format!("resolution {side} must be a power of two from 16 to 8192"));
            }
            let projector = Projector::new(scene, reference.art_views()?);
            // An explicit resolution wins over the target's cap; the note says the engine will shrink it.
            let capped = match (resolution, max_side) {
                (None, Some(cap)) => Some(auto_resolution(scene, &projector).min(cap)),
                _ => resolution,
            };
            let oversize = match (resolution, max_side) {
                (Some(side), Some(cap)) if side > cap => format!("; the target shrinks textures over {cap} px"),
                _ => String::new(),
            };
            let baked = bake(scene, &projector, capped);
            let note = format!(
                "paint art: {0}x{0} px texture, {1} charts, {2:.0}% of the atlas used{3}{oversize}",
                baked.resolution,
                baked.charts,
                baked.fill * 100.0,
                sources_note(&baked.sources)
            );
            Ok((Some(baked.paint), Some(note)))
        }
        PaintKind::Vertex => {
            let projector = Projector::new(scene, reference.art_views()?);
            let (paint, sources) = vertex_colors(scene, &projector);
            Ok((Some(paint), Some(format!("paint vertex: art as vertex colors{}", sources_note(&sources)))))
        }
    }
}

/// Hidden faces (inside the model) need no paint, so only guessed paint is worth a line.
fn sources_note(sources: &Tally) -> String {
    let borrowed = sources.borrowed_share();
    if borrowed <= BORROWED_WARNING {
        return String::new();
    }
    format!(
        "; {:.0}% of the visible surface copied the opposite view (add back, left or bottom views for exact paint)",
        borrowed * 100.0
    )
}
