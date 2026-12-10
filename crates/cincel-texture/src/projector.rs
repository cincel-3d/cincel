//! Paint for a surface point from every reference view that sees it, blended by how squarely each
//! view faces the surface, so color changes smoothly where a cylinder turns from the front view
//! to the side view. A missing view (the back, say) borrows its opposite's drawing seen through,
//! at half weight, and only for parts assigned in that drawing, so paint stays on its own part:
//! sheets rarely draw the back, most models mirror it, but a bottom never looks like a roof.

use crate::art_view::ArtView;
use crate::depth::{DepthMap, dot};
use cincel_scene::Scene;

/// Surfaces turned further than this from a view (cosine) take no paint from it: at grazing
/// angles one drawn pixel smears across a whole wall.
const FACING_FLOOR: f64 = 0.15;
/// Weight of a view borrowed for its opposite side.
const BORROWED_WEIGHT: f64 = 0.5;

/// Where a surface point's paint came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A drawing of the side the surface faces.
    Drawn,
    /// Only the drawing of the opposite side: a guess.
    Borrowed,
    /// No view sees it (inside the model or hidden): the part's own color.
    Hidden,
}

pub struct Projector {
    views: Vec<ArtView>,
    directions: Vec<Direction>,
}

struct Direction {
    view: usize,
    forward: [f64; 3],
    depth: DepthMap,
    weight: f64,
}

impl Projector {
    pub fn new(scene: &Scene, views: Vec<ArtView>) -> Self {
        let mut directions = Vec::new();
        for (index, view) in views.iter().enumerate() {
            directions.push(Direction {
                view: index,
                forward: view.forward,
                depth: DepthMap::new(scene, view, view.forward),
                weight: 1.0,
            });
            let opposite = view.forward.map(|component| -component);
            if !views.iter().any(|other| other.forward == opposite) {
                let depth = DepthMap::new(scene, view, opposite);
                directions.push(Direction { view: index, forward: opposite, depth, weight: BORROWED_WEIGHT });
            }
        }
        Self { views, directions }
    }

    pub fn largest_pixels_per_unit(&self) -> f64 {
        self.views.iter().map(ArtView::pixels_per_unit).fold(0.0, f64::max)
    }

    /// Blended sRGB paint at `point` (facing `normal`) of `part`, or `None` where no view sees it.
    pub fn color(&self, part: &str, point: [f64; 3], normal: [f64; 3]) -> (Option<[f32; 3]>, Source) {
        let mut sum = [0.0f64; 3];
        let mut total = 0.0;
        let mut source = Source::Hidden;
        for direction in &self.directions {
            let facing = -dot(normal, direction.forward);
            if facing <= FACING_FLOOR {
                continue;
            }
            let view = &self.views[direction.view];
            let is_borrowed = direction.weight < 1.0;
            if is_borrowed && !view.shows_part(part) {
                continue;
            }
            if !direction.depth.sees(view, point, direction.forward) {
                continue;
            }
            source = match (source, is_borrowed) {
                (_, false) | (Source::Drawn, _) => Source::Drawn,
                _ => Source::Borrowed,
            };
            let weight = (facing - FACING_FLOOR).powi(2) * direction.weight;
            let color = view.color_at(point, part);
            for channel in 0..3 {
                sum[channel] += weight * srgb_to_linear(color[channel]);
            }
            total += weight;
        }
        ((total > 0.0).then(|| sum.map(|channel| linear_to_srgb(channel / total))), source)
    }
}

/// Blending happens in linear light, as paint mixes, not in sRGB numbers.
fn srgb_to_linear(value: u8) -> f64 {
    let encoded = f64::from(value) / 255.0;
    if encoded <= 0.04045 { encoded / 12.92 } else { ((encoded + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(linear: f64) -> f32 {
    let encoded = if linear <= 0.0031308 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 };
    encoded.clamp(0.0, 1.0) as f32
}
