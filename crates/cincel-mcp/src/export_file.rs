//! Writes the current scene to a file following an export plan (paint, units, origin, levels,
//! colliders) and reports what went in, in a few short lines.

use crate::export_paint::{PaintKind, paint_for};
use crate::export_plan::ExportPlan;
use crate::reference::ReferenceDesk;
use cincel_export::{Glb, GlbOptions, write_glb, write_stl};
use cincel_profile::roblox_fidelity;
use cincel_scene::{CollisionShape, Scene, SceneColliders};
use std::path::{Path, PathBuf};

/// Stands for each part's name in an STL path that asks for one file per part.
const PART_PLACEHOLDER: &str = "{part}";

// No doc comment: the schema would repeat the field's own description in every tool listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CollisionChoice {
    Pieces,
    Hull,
    Mesh,
}

// No doc comment: the schema would repeat the field's own description in every tool listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum BodyChoice {
    Static,
    Kinematic,
    Dynamic,
}

/// The scene as it goes into the file and what export learned on the way.
pub struct Prepared {
    pub scene: Scene,
    pub colliders: Option<SceneColliders>,
    /// Colliders computed only to name each part's Roblox CollisionFidelity.
    pub fidelity_source: Option<SceneColliders>,
}

pub fn export_scene(
    prepared: Prepared,
    reference: &ReferenceDesk,
    path: &Path,
    plan: &ExportPlan,
) -> Result<String, String> {
    let Prepared { scene, mut colliders, fidelity_source } = prepared;
    let is_stl = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("stl"));
    if is_stl {
        refuse_for_stl(plan, colliders.is_some())?;
    }
    // Paint is projected in the reference frame, so it is computed before the scene moves.
    let (paint, paint_note) = if is_stl {
        (None, None)
    } else {
        paint_for(plan.paint, &scene, reference, plan.resolution, plan.max_texture_side)?
    };
    let mut notes: Vec<String> = paint_note.into_iter().collect();
    let mut scene = scene;
    if plan.origin_at_base
        && let Some(base) = scene.base_center()
    {
        let offset = base.map(|value| -value);
        scene = scene.shifted(offset);
        colliders = colliders.map(|colliders| colliders.shifted(offset));
        notes.push("origin: middle of the model's base".into());
    }
    if is_stl && path.to_string_lossy().contains(PART_PLACEHOLDER) {
        return write_stl_per_part(&scene, path, notes);
    }
    let bytes = if is_stl {
        write_stl(&scene).map_err(|error| error.to_string())?
    } else {
        notes.extend(colliders.as_ref().map(collision_note));
        notes.extend(fidelity_source.as_ref().map(|source| fidelity_note(&scene, source, plan)));
        if let Some(meters) = plan.file_unit_meters {
            notes.push(format!("units: 1 file unit = {meters} m (import with Scale Unit = Studs)"));
        }
        let options = GlbOptions {
            paint,
            lod_ratios: plan.lod_ratios.clone(),
            colliders,
            file_unit_meters: plan.file_unit_meters,
            triangle_limit: plan.triangle_limit,
            ..Default::default()
        };
        let glb = write_glb(&scene, &options).map_err(|error| error.to_string())?;
        notes.extend(levels_note(&glb, &scene));
        glb.bytes
    };
    write_file(path, &bytes)?;
    let triangles: usize = scene.parts.iter().map(|part| part.mesh.triangles.len()).sum();
    let written =
        format!("wrote {} ({} bytes, {} parts, {triangles} tris)", path.display(), bytes.len(), scene.parts.len());
    Ok(std::iter::once(written).chain(notes).collect::<Vec<_>>().join("\n"))
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// One STL per part, the part's name in place of `{part}`: separate prints, or graders that check
/// each part on its own.
fn write_stl_per_part(scene: &Scene, path: &Path, notes: Vec<String>) -> Result<String, String> {
    let pattern = path.to_string_lossy();
    let mut written = Vec::new();
    for part in &scene.parts {
        let single = Scene { units: scene.units, parts: vec![part.clone()] };
        let bytes = write_stl(&single).map_err(|error| error.to_string())?;
        let file = PathBuf::from(pattern.replace(PART_PLACEHOLDER, &part.name));
        write_file(&file, &bytes)?;
        written.push(format!("{} ({} tris)", file.display(), part.mesh.triangles.len()));
    }
    let summary = format!("wrote {} files: {}", written.len(), written.join(", "));
    Ok(std::iter::once(summary).chain(notes).collect::<Vec<_>>().join(
        "
",
    ))
}

fn refuse_for_stl(plan: &ExportPlan, has_colliders: bool) -> Result<(), String> {
    if !plan.lod_ratios.is_empty() {
        return Err("STL holds one mesh; lods need .glb".into());
    }
    if has_colliders {
        return Err("STL has no physics; collision needs .glb".into());
    }
    if !matches!(plan.paint, PaintKind::Flat) {
        return Err("STL has no color; paint needs .glb".into());
    }
    Ok(())
}

/// "CollisionFidelity: Box: base, lid; Hull: knob; PreciseConvexDecomposition: handle" — Roblox
/// builds colliders itself, so the agent gets the setting to choose per MeshPart.
fn fidelity_note(scene: &Scene, source: &SceneColliders, plan: &ExportPlan) -> String {
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for (part, collider) in scene.parts.iter().zip(&source.parts) {
        let fidelity = roblox_fidelity(collider);
        match groups.iter_mut().find(|(name, _)| *name == fidelity) {
            Some((_, parts)) => parts.push(&part.name),
            None => groups.push((fidelity, vec![&part.name])),
        }
    }
    let listed: Vec<String> =
        groups.iter().map(|(fidelity, parts)| format!("{fidelity}: {}", parts.join(", "))).collect();
    let split = plan.triangle_limit.filter(|limit| scene.parts.iter().any(|part| part.mesh.triangles.len() > *limit));
    let split_note = if split.is_some() { " (on every MeshPart of a split part)" } else { "" };
    format!("CollisionFidelity{split_note}: {}", listed.join("; "))
}

/// "lods (MSFT_lod): 4032 > 2016 > 1008 tris; one level only: crate, handle" — parts with
/// nothing to drop (boxes) are named so the agent knows the ratio was not ignored by mistake.
fn levels_note(glb: &Glb, scene: &Scene) -> Option<String> {
    let deepest = glb.level_triangles.iter().map(Vec::len).max()?;
    if deepest <= 1 {
        return None;
    }
    let totals: Vec<String> = (0..deepest)
        .map(|level| {
            let sum: usize = glb
                .level_triangles
                .iter()
                .map(|levels| levels.get(level).or(levels.last()).copied().unwrap_or(0))
                .sum();
            sum.to_string()
        })
        .collect();
    let single: Vec<&str> = glb
        .level_triangles
        .iter()
        .zip(&scene.parts)
        .filter(|(levels, _)| levels.len() == 1)
        .map(|(_, part)| part.name.as_str())
        .collect();
    let single_note =
        if single.is_empty() { String::new() } else { format!("; one level only (too simple): {}", single.join(", ")) };
    Some(format!("lods (MSFT_lod): {} tris{single_note}", totals.join(" > ")))
}

/// "collision (OMI_physics_body, static): 7 shapes: 2 box, 1 cylinder, 4 hull" so the agent sees
/// how exact the colliders came out.
fn collision_note(colliders: &SceneColliders) -> String {
    let mut counts = [("box", 0), ("sphere", 0), ("cylinder", 0), ("hull", 0), ("own triangles", 0)];
    for shape in colliders.parts.iter().flat_map(|part| &part.shapes) {
        let slot = match shape {
            CollisionShape::Box { .. } => 0,
            CollisionShape::Sphere { .. } => 1,
            CollisionShape::Cylinder { .. } => 2,
            CollisionShape::Convex { .. } => 3,
            CollisionShape::PartMesh => 4,
        };
        counts[slot].1 += 1;
    }
    let total: usize = counts.iter().map(|(_, count)| count).sum();
    let kinds: Vec<String> =
        counts.iter().filter(|(_, count)| *count > 0).map(|(name, count)| format!("{count} {name}")).collect();
    let motion = format!("{:?}", colliders.motion).to_lowercase();
    format!("collision (OMI_physics_body, {motion}): {total} shapes: {}", kinds.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cincel_scene::{FaceGroup, Material, Part, TriangleMesh, Units};

    fn tetrahedron(name: &str, offset: f64) -> Part {
        let positions = vec![[offset, 0.0, 0.0], [offset + 1.0, 0.0, 0.0], [offset, 1.0, 0.0], [offset, 0.0, 1.0]];
        let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
        Part {
            name: name.into(),
            mesh: TriangleMesh { positions, triangles, triangle_faces: vec![0; 4] },
            faces: vec![FaceGroup { label: format!("{name}.side"), smooth: false }],
            material: Material::default(),
        }
    }

    #[test]
    fn part_placeholder_writes_one_stl_per_part() {
        let folder = std::env::temp_dir().join(format!("cincel-per-part-{}", std::process::id()));
        let scene = Scene { units: Units::Millimeter, parts: vec![tetrahedron("body", 0.0), tetrahedron("lid", 2.0)] };
        let report = write_stl_per_part(&scene, &folder.join("parts/{part}.stl"), Vec::new()).unwrap();
        assert!(report.starts_with("wrote 2 files"), "{report}");
        // Header, triangle count, then four 50-byte facets.
        for name in ["body", "lid"] {
            assert_eq!(std::fs::metadata(folder.join(format!("parts/{name}.stl"))).unwrap().len(), 84 + 4 * 50);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
