//! Paint as vertex colors: each triangle corner samples the art a little inside its triangle (on
//! the corner itself it would often land on an ink outline), with the part's own color where no
//! view sees it. No texture, no UVs: the cheapest painted look an engine can draw.

use crate::projector::Projector;
use crate::surface::{blend, corner_normals, normalized};
use crate::tally::Tally;
use cincel_scene::{PartPaint, Scene, ScenePaint};

/// How far each corner's sample moves toward its triangle's center.
const INSET: f64 = 0.15;

/// Vertex colors for every part, and where their paint came from.
pub fn vertex_colors(scene: &Scene, projector: &Projector) -> (ScenePaint, Tally) {
    let mut tally = Tally::default();
    let parts = scene
        .parts
        .iter()
        .map(|part| {
            let normals = corner_normals(part);
            let fallback = part.material.base_color;
            let corner_colors = part
                .mesh
                .triangles
                .iter()
                .zip(&normals)
                .map(|(triangle, corner_normal)| {
                    let points = triangle.map(|vertex| part.mesh.positions[vertex as usize]);
                    std::array::from_fn(|corner| {
                        let mut weights = [INSET / 3.0; 3];
                        weights[corner] += 1.0 - INSET;
                        let point = blend(points, weights);
                        let (color, source) = projector.color(&part.name, point, normalized(corner_normal[corner]));
                        tally.add(source);
                        let [red, green, blue] = color.unwrap_or([fallback[0], fallback[1], fallback[2]]);
                        [red, green, blue, 1.0]
                    })
                })
                .collect();
            PartPaint { corner_uvs: Vec::new(), corner_colors, texture: None }
        })
        .collect();
    (ScenePaint { parts, textures: Vec::new() }, tally)
}
