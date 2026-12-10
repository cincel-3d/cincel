//! Turns the agent's export request and the active profile into one plan: the request wins where
//! it speaks, the profile fills the rest (units, origin, triangle limit, levels, colliders).

use crate::export_paint::PaintKind;
use cincel_profile::{ExportRules, OutputFormat, Profile};
use cincel_scene::BodyMotion;
use cincel_session::ColliderKind;
use std::path::Path;

/// What the agent asked for; `None` leaves the choice to the profile.
pub struct ExportChoices {
    pub paint: PaintKind,
    pub resolution: Option<u32>,
    pub lod_ratios: Option<Vec<f32>>,
    pub collision: Option<(ColliderKind, BodyMotion)>,
}

/// Everything the file writer needs, already merged.
pub struct ExportPlan {
    pub format: OutputFormat,
    pub paint: PaintKind,
    pub resolution: Option<u32>,
    pub max_texture_side: Option<u32>,
    pub lod_ratios: Vec<f32>,
    pub collision: Option<(ColliderKind, BodyMotion)>,
    pub file_unit_meters: Option<f64>,
    pub triangle_limit: Option<usize>,
    pub origin_at_base: bool,
    pub suggests_collision_fidelity: bool,
}

pub fn plan(profile: &Profile, path: &Path, choices: ExportChoices) -> Result<ExportPlan, String> {
    let rules: ExportRules = profile.export_rules();
    check_format(profile, &rules, path)?;
    Ok(ExportPlan {
        format: rules.format,
        paint: choices.paint,
        resolution: choices.resolution,
        max_texture_side: rules.max_texture_side,
        lod_ratios: choices.lod_ratios.unwrap_or(rules.lod_ratios),
        collision: choices.collision.or(rules.collision),
        file_unit_meters: rules.file_unit_meters,
        triangle_limit: rules.triangle_limit,
        origin_at_base: rules.origin_at_base,
        suggests_collision_fidelity: rules.suggests_collision_fidelity,
    })
}

/// STEP carries the exact (B-rep) parts for CAD tools instead of a mesh.
pub fn is_step(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("step") || extension.eq_ignore_ascii_case("stp"))
}

/// A profile writes only what its target reads; `general` takes GLB and STL.
fn check_format(profile: &Profile, rules: &ExportRules, path: &Path) -> Result<(), String> {
    let extension = path.extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase);
    let wanted: &[&str] = match rules.format {
        OutputFormat::Glb if *profile == Profile::General => &["glb", "stl", "step", "stp"],
        OutputFormat::Glb => &["glb"],
        OutputFormat::Stl => &["stl", "step", "stp"],
        OutputFormat::MinecraftModel => &["json", "bbmodel"],
    };
    if extension.as_deref().is_some_and(|extension| wanted.contains(&extension)) {
        return Ok(());
    }
    let listed: Vec<String> = wanted.iter().map(|extension| format!(".{extension}")).collect();
    Err(format!(
        "profile {profile} exports {}, not `{}`; change the path or switch with the profile tool",
        listed.join(" or "),
        path.display()
    ))
}
