//! Paint from the art baked into one texture for the whole model: all parts are unwrapped into a
//! single atlas, then every texel a triangle covers is traced back to its surface point and painted
//! from the views that see it. Texel density follows the art: the texture is sized so one texel
//! is about one art pixel, as a power of two between 256 and 2048.

use crate::bleed::bleed;
use crate::projector::Projector;
use crate::surface::{blend, corner_normals, normalized};
use crate::tally::Tally;
use cincel_scene::{PartPaint, Scene, ScenePaint, Texture, TriangleMesh};
use cincel_uv::{UnwrapOptions, unwrap};

const MIN_RESOLUTION: u32 = 256;
const MAX_RESOLUTION: u32 = 2048;
/// Charts fill about this share of the atlas; used to size the texture before unwrapping.
const EXPECTED_FILL: f64 = 0.6;
const PADDING_PIXELS: u32 = 4;
/// Texels whose center lies this far (in texels) outside a triangle still take its paint, so the
/// edges of charts have no unpainted gaps.
const EDGE_REACH: f64 = 0.75;

pub struct Baked {
    pub paint: ScenePaint,
    pub resolution: u32,
    pub charts: usize,
    pub fill: f64,
    pub sources: Tally,
}

pub fn bake(scene: &Scene, projector: &Projector, resolution: Option<u32>) -> Baked {
    let (merged, owners) = merged_mesh(scene);
    let resolution = resolution.unwrap_or_else(|| resolution_for(&merged, projector.largest_pixels_per_unit()));
    let unwrapped = unwrap(&merged, UnwrapOptions { resolution, padding_pixels: PADDING_PIXELS });
    let side = resolution as usize;
    let mut canvas = Canvas { rgba: vec![0; side * side * 4], closeness: vec![f64::NEG_INFINITY; side * side], side };
    let mut sources = Tally::default();
    let mut parts: Vec<PartPaint> =
        scene.parts.iter().map(|_| PartPaint { texture: Some(0), ..Default::default() }).collect();
    for (part_index, part) in scene.parts.iter().enumerate() {
        let normals = corner_normals(part);
        let first = owners[part_index];
        for (local, triangle) in part.mesh.triangles.iter().enumerate() {
            let uvs = unwrapped.corner_uvs[first + local];
            parts[part_index].corner_uvs.push(uvs);
            let points = triangle.map(|vertex| part.mesh.positions[vertex as usize]);
            canvas.fill_triangle(uvs, |weights| {
                let point = blend(points, weights);
                let (color, source) = projector.color(&part.name, point, normalized(blend(normals[local], weights)));
                sources.add(source);
                let [red, green, blue, _] = part.material.base_color;
                color.unwrap_or([red, green, blue])
            });
        }
    }
    let covered: Vec<bool> = canvas.closeness.iter().map(|value| value.is_finite()).collect();
    bleed(&mut canvas.rgba, &covered, side);
    let texture = Texture { width: side, height: side, rgba: canvas.rgba, is_pixel_art: false };
    Baked {
        paint: ScenePaint { parts, textures: vec![texture] },
        resolution,
        charts: unwrapped.chart_count,
        fill: unwrapped.fill,
        sources,
    }
}

/// All parts in one mesh (face ids kept apart per part, so no chart spans two parts), and the
/// first merged triangle of each part.
fn merged_mesh(scene: &Scene) -> (TriangleMesh, Vec<usize>) {
    let mut merged = TriangleMesh::default();
    let mut owners = Vec::with_capacity(scene.parts.len());
    let mut face_offset = 0u32;
    for part in &scene.parts {
        owners.push(merged.triangles.len());
        let vertex_offset = merged.positions.len() as u32;
        merged.positions.extend_from_slice(&part.mesh.positions);
        merged.triangles.extend(part.mesh.triangles.iter().map(|t| t.map(|vertex| vertex + vertex_offset)));
        let faces =
            (0..part.mesh.triangles.len()).map(|t| face_offset + part.mesh.triangle_faces.get(t).copied().unwrap_or(0));
        merged.triangle_faces.extend(faces);
        face_offset += part.faces.len().max(1) as u32;
    }
    (merged, owners)
}

/// The side [`bake`] picks when none is asked for: about one art pixel per texel.
pub fn auto_resolution(scene: &Scene, projector: &Projector) -> u32 {
    resolution_for(&merged_mesh(scene).0, projector.largest_pixels_per_unit())
}

fn resolution_for(mesh: &TriangleMesh, pixels_per_unit: f64) -> u32 {
    let area: f64 = mesh
        .triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|vertex| mesh.positions[vertex as usize]);
            let (ab, ac) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
            let cross = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]];
            (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt() / 2.0
        })
        .sum();
    let texels = ((area / EXPECTED_FILL).sqrt() * pixels_per_unit).ceil().max(1.0) as u32;
    texels.next_power_of_two().clamp(MIN_RESOLUTION, MAX_RESOLUTION)
}

struct Canvas {
    rgba: Vec<u8>,
    /// How far inside its triangle each texel's center lies (texels); −∞ where unpainted.
    closeness: Vec<f64>,
    side: usize,
}

impl Canvas {
    /// Paints the texels of one triangle given by its texture coordinates; `paint` receives the
    /// barycentric weights (clamped into the triangle) of each texel center.
    fn fill_triangle(&mut self, uvs: [[f32; 2]; 3], mut paint: impl FnMut([f64; 3]) -> [f32; 3]) {
        let side = self.side as f64;
        // Texel space: x right, y down (image rows).
        let points = uvs.map(|[u, v]| [f64::from(u) * side, (1.0 - f64::from(v)) * side]);
        let doubled = cross_2d(points[0], points[1], points[2]);
        if doubled.abs() < f64::MIN_POSITIVE {
            return;
        }
        let heights: [f64; 3] = std::array::from_fn(|corner| {
            let (a, b) = (points[(corner + 1) % 3], points[(corner + 2) % 3]);
            doubled.abs() / (b[0] - a[0]).hypot(b[1] - a[1]).max(f64::MIN_POSITIVE)
        });
        let low = [0, 1]
            .map(|axis| (points.iter().map(|p| p[axis]).fold(f64::MAX, f64::min) - 1.0).floor().max(0.0) as usize);
        let high = [0, 1]
            .map(|axis| (points.iter().map(|p| p[axis]).fold(f64::MIN, f64::max) + 1.0).ceil().min(side) as usize);
        for row in low[1]..high[1] {
            for column in low[0]..high[0] {
                let center = [column as f64 + 0.5, row as f64 + 0.5];
                let weights: [f64; 3] = std::array::from_fn(|corner| {
                    cross_2d(center, points[(corner + 1) % 3], points[(corner + 2) % 3]) / doubled
                });
                let closeness = (0..3).map(|corner| weights[corner] * heights[corner]).fold(f64::MAX, f64::min);
                let index = row * self.side + column;
                if closeness < -EDGE_REACH || closeness <= self.closeness[index] {
                    continue;
                }
                self.closeness[index] = closeness;
                let clamped = weights.map(|weight| weight.max(0.0));
                let total: f64 = clamped.iter().sum();
                let color = paint(clamped.map(|weight| weight / total));
                let bytes = color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
                self.rgba[index * 4..index * 4 + 4].copy_from_slice(&[bytes[0], bytes[1], bytes[2], u8::MAX]);
            }
        }
    }
}

fn cross_2d(origin: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - origin[0]) * (b[1] - origin[1]) - (b[0] - origin[0]) * (a[1] - origin[1])
}
