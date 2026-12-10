//! View-independent preparation done once per render: shading normals, linear base colors,
//! highlight emphasis and bounds.

use crate::color::srgb_to_linear;
use crate::math::Vector3;
use cincel_scene::{Part, Scene, ShadedMesh, Units, bounds, shade};

pub(crate) type Bounds = (Vector3, Vector3);

pub(crate) struct PreparedPart<'a> {
    pub name: &'a str,
    pub mesh: ShadedMesh,
    pub base_color_linear: [f32; 3],
    /// False for parts faded out because another part is highlighted.
    pub is_emphasized: bool,
    pub bounds: Option<Bounds>,
}

pub(crate) struct PreparedScene<'a> {
    pub parts: Vec<PreparedPart<'a>>,
    pub units: Units,
    pub bounds: Option<Bounds>,
    pub is_highlighting: bool,
}

impl<'a> PreparedScene<'a> {
    /// `highlight` must name an existing part (checked by validation).
    pub fn new(scene: &'a Scene, highlight: Option<&str>) -> Self {
        // Parts are prepared independently and collected in scene order, so threads change nothing.
        #[cfg(feature = "parallel")]
        let parts: Vec<PreparedPart<'a>> = {
            use rayon::prelude::*;
            scene.parts.par_iter().map(|part| prepare_part(part, highlight)).collect()
        };
        #[cfg(not(feature = "parallel"))]
        let parts: Vec<PreparedPart<'a>> = scene.parts.iter().map(|part| prepare_part(part, highlight)).collect();
        let bounds = parts.iter().filter_map(|part| part.bounds).reduce(union);
        Self { parts, units: scene.units, bounds, is_highlighting: highlight.is_some() }
    }

    /// Whether outlines touching `part_id` (0 = background) are drawn at full strength.
    pub fn is_emphasized(&self, part_id: u16) -> bool {
        match part_id {
            0 => !self.is_highlighting,
            id => self.parts[usize::from(id) - 1].is_emphasized,
        }
    }
}

fn prepare_part<'a>(part: &'a Part, highlight: Option<&str>) -> PreparedPart<'a> {
    let [red, green, blue, _alpha] = part.material.base_color;
    PreparedPart {
        name: &part.name,
        mesh: shade(&part.mesh, &part.faces),
        base_color_linear: [red, green, blue].map(|channel| srgb_to_linear(channel.clamp(0.0, 1.0))),
        is_emphasized: highlight.is_none_or(|name| name == part.name),
        bounds: bounds(&part.mesh.positions),
    }
}

fn union(a: Bounds, b: Bounds) -> Bounds {
    let minimum = [0, 1, 2].map(|axis| a.0[axis].min(b.0[axis]));
    let maximum = [0, 1, 2].map(|axis| a.1[axis].max(b.1[axis]));
    (minimum, maximum)
}
