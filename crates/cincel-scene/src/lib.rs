//! Evaluated scene: named parts as plain triangle meshes. This is the hand-off format from the
//! modeling core to the renderer and the exporters, so it carries no kernel types.
//!
//! Axes: right-handed, Z up. +X is width (right), +Y is depth (away from the front view), +Z is height.
//! Exporters convert to their target convention (glTF is Y up).

mod collider;
mod paint;
mod shading;
mod shift;
mod spec;
mod vertex_lists;

pub use collider::{BodyMotion, CollisionShape, PartCollider, SceneColliders};
pub use paint::{PartPaint, ScenePaint, Texture};
pub use shading::{ShadedMesh, shade, shade_with_corner_keys};
pub use spec::{PartSpec, Spec};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Units {
    #[default]
    Millimeter,
    Centimeter,
    Meter,
    Inch,
}

impl Units {
    pub fn meters_per_unit(self) -> f64 {
        match self {
            Units::Millimeter => 0.001,
            Units::Centimeter => 0.01,
            Units::Meter => 1.0,
            Units::Inch => 0.0254,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Units::Millimeter => "mm",
            Units::Centimeter => "cm",
            Units::Meter => "m",
            Units::Inch => "in",
        }
    }

    pub fn parse(symbol: &str) -> Option<Self> {
        match symbol {
            "mm" => Some(Units::Millimeter),
            "cm" => Some(Units::Centimeter),
            "m" => Some(Units::Meter),
            "in" => Some(Units::Inch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub units: Units,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone)]
pub struct Part {
    pub name: String,
    pub mesh: TriangleMesh,
    /// Face groups referenced by `TriangleMesh::triangle_faces`.
    pub faces: Vec<FaceGroup>,
    pub material: Material,
}

/// Indexed triangles with counter-clockwise winding seen from outside the solid.
#[derive(Debug, Clone, Default)]
pub struct TriangleMesh {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// For each triangle, the index of its face group in `Part::faces`.
    pub triangle_faces: Vec<u32>,
}

/// A named region of a part's surface, such as `top` or `hole.wall`.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceGroup {
    pub label: String,
    /// Smooth groups (cylinder walls, spheres) share normals across their triangles;
    /// flat groups keep hard edges.
    pub smooth: bool,
}

/// Physically based material. `base_color` is sRGB with straight alpha, each channel in 0..=1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self { base_color: [0.8, 0.8, 0.8, 1.0], metallic: 0.0, roughness: 0.6 }
    }
}

/// Axis-aligned bounds of a set of positions; `None` when there are none.
pub fn bounds(positions: &[[f64; 3]]) -> Option<([f64; 3], [f64; 3])> {
    let first = *positions.first()?;
    let mut minimum = first;
    let mut maximum = first;
    for position in positions {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(position[axis]);
            maximum[axis] = maximum[axis].max(position[axis]);
        }
    }
    Some((minimum, maximum))
}

impl Scene {
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let all: Vec<[f64; 3]> = self.parts.iter().flat_map(|part| part.mesh.positions.iter().copied()).collect();
        bounds(&all)
    }
}
