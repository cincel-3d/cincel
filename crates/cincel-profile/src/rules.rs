//! What each profile changes at export, and the one-time briefing the agent gets when the profile
//! turns on. Numbers come from each engine's documentation (see the constants).

use crate::profile::Profile;
use cincel_collision::ColliderKind;
use cincel_minecraft::{TurnSupport, turn_support};
use cincel_scene::BodyMotion;

/// Roblox's stud is 28 cm (create.roblox.com/docs/physics/units); its importer reads studs by default.
pub const ROBLOX_STUD_METERS: f64 = 0.28;
/// Roblox rejects meshes over 20,000 triangles; its glTF import makes one MeshPart per primitive.
pub const ROBLOX_TRIANGLE_LIMIT: usize = 20_000;
/// Largest texture Roblox keeps at full size.
pub const ROBLOX_TEXTURE_SIDE: u32 = 1024;
/// Unity levels of detail: half and a quarter of the triangles.
const UNITY_LOD_RATIOS: [f32; 2] = [0.5, 0.25];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Glb,
    Stl,
    /// Minecraft block/item model JSON built from the graph's boxes.
    MinecraftModel,
}

/// How a profile exports when the agent does not say otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportRules {
    pub format: OutputFormat,
    /// Meters per file unit; `None` keeps the format's own unit (GLB meters, STL scene units).
    pub file_unit_meters: Option<f64>,
    /// Move the model so the middle of its base sits on the file's origin.
    pub origin_at_base: bool,
    pub triangle_limit: Option<usize>,
    pub max_texture_side: Option<u32>,
    pub lod_ratios: Vec<f32>,
    pub collision: Option<(ColliderKind, BodyMotion)>,
    /// The engine reads no collider from files, so export suggests its own setting per part.
    pub suggests_collision_fidelity: bool,
}

impl Profile {
    pub fn export_rules(&self) -> ExportRules {
        let glb = ExportRules {
            format: OutputFormat::Glb,
            file_unit_meters: None,
            origin_at_base: true,
            triangle_limit: None,
            max_texture_side: None,
            lod_ratios: Vec::new(),
            collision: None,
            suggests_collision_fidelity: false,
        };
        match self {
            Self::General => ExportRules { origin_at_base: false, ..glb },
            Self::Roblox => ExportRules {
                file_unit_meters: Some(ROBLOX_STUD_METERS),
                triangle_limit: Some(ROBLOX_TRIANGLE_LIMIT),
                max_texture_side: Some(ROBLOX_TEXTURE_SIDE),
                suggests_collision_fidelity: true,
                ..glb
            },
            Self::Godot => ExportRules { collision: Some((ColliderKind::Pieces, BodyMotion::Static)), ..glb },
            Self::Unity => ExportRules { lod_ratios: UNITY_LOD_RATIOS.to_vec(), ..glb },
            Self::Print => ExportRules { format: OutputFormat::Stl, ..glb },
            Self::MinecraftJava { .. } => {
                ExportRules { format: OutputFormat::MinecraftModel, origin_at_base: false, ..glb }
            }
        }
    }

    /// Told to the agent once, when the profile turns on: what export will do and what to avoid.
    pub fn briefing(&self) -> String {
        match self {
            Self::General => "profile general: export writes GLB (meters, as modeled) or STL; nothing is adapted.".into(),
            Self::Roblox => format!(
                "profile roblox: export writes GLB in studs (1 stud = {ROBLOX_STUD_METERS} m) with the origin at the model's base; \
                 import with the 3D Importer, Scale Unit = Studs. Parts over {ROBLOX_TRIANGLE_LIMIT} triangles are split into \
                 several MeshParts; textures stay within {ROBLOX_TEXTURE_SIDE} px. Roblox reads no colliders from files: export \
                 names each part's CollisionFidelity. Runs flag parts over the triangle limit."
            ),
            Self::Godot => "profile godot: export writes GLB in meters with the origin at the model's base and colliders as \
                 OMI_physics_body (Godot imports them as bodies): exact boxes, spheres and cylinders plus convex pieces. Godot \
                 generates LODs on import, so none are written."
                .into(),
            Self::Unity => "profile unity: export writes GLB in meters with the origin at the model's base and MSFT_lod levels \
                 at 50% and 25% (UnityGLTF builds a LODGroup; glTFast shows the full mesh). Unity's glTF importers read no \
                 colliders: add a convex MeshCollider per moving part."
                .into(),
            Self::Print => "profile impresion-3d: export writes STL in millimeters standing on z = 0. Paint, LODs and colliders \
                 do not apply."
                .into(),
            Self::MinecraftJava { version } => format!(
                "profile minecraft-java-{version}: build in pixels, 16 per block: x and y run -8..8 across the block, z 0..16 \
                 up, the front (-y) faces north; elements may reach x, y -24..24 and z -16..32. Models hold only boxes: \
                 box, move, scale, mirror, and cuts or intersections of boxes square to each other; {}. Export .json \
                 (Java block or item model; under assets/<namespace>/models/ the texture and item definition go where the \
                 game reads them), .geo.json (Bedrock, GeckoLib) or .bbmodel (Blockbench), paint flat or art. Runs flag, \
                 by script line, anything a model cannot hold.",
                turn_rule(version)
            ),
        }
    }
}

/// How a version lets elements turn, in the agent's terms.
fn turn_rule(version: &str) -> &'static str {
    match turn_support(version) {
        Some(TurnSupport::SingleAxisSteps) | None => "rotate a box about one axis by ±22.5° or ±45°",
        Some(TurnSupport::SingleAxis) => "rotate a box about one axis, any angle",
        Some(TurnSupport::AnyAxes) => "rotate boxes freely",
    }
}
