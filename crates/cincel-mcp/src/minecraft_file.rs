//! Writes a Minecraft model by file name: `.json` a Java block or item model, `.geo.json` Bedrock
//! geometry (GeckoLib reads it too), `.bbmodel` a Blockbench project. Inside a resource pack
//! (`assets/<namespace>/models/<kind>/<name>.json`) the texture and item definition go where the
//! game looks for them; elsewhere the texture lands next to the model.

use crate::export_paint::PaintKind;
use crate::minecraft_parts::MinecraftParts;
use crate::reference::ReferenceDesk;
use cincel_minecraft::{Model, bedrock_geometry, blockbench_project, build, item_definition, java_model, texture_png};
use cincel_scene::Scene;
use cincel_texture::Projector;
use std::path::{Path, PathBuf};

const FALLBACK_NAMESPACE: &str = "cincel";

pub fn export_minecraft(
    found: MinecraftParts,
    scene: &Scene,
    reference: &ReferenceDesk,
    path: &Path,
    paint: PaintKind,
) -> Result<String, String> {
    if found.parts.iter().all(|part| part.elements.is_empty()) {
        return Err("nothing to export: run a script with parts first".into());
    }
    if !found.problems.is_empty() {
        return Err(format!("the model does not fit a Minecraft model yet:\n{}", found.problems.join("\n")));
    }
    let model = match paint {
        PaintKind::Flat => build(&found.parts, None)?,
        PaintKind::Art => {
            let projector = Projector::new(scene, reference.art_views()?);
            let painter = |part: usize, point: [f64; 3], normal: [f64; 3]| {
                projector
                    .color(&scene.parts[part].name, point, normal)
                    .0
                    .map(|color| color.map(|channel| (channel * 255.0).round() as u8))
            };
            build(&found.parts, Some(&painter))?
        }
        PaintKind::Palette | PaintKind::Vertex => {
            return Err("Minecraft models take paint `flat` (part colors) or `art`".into());
        }
    };
    let names: Vec<String> = found.parts.iter().map(|part| part.name.clone()).collect();
    let png = texture_png(&model)?;
    let file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_ascii_lowercase();
    let stem =
        file_name.trim_end_matches(".geo.json").trim_end_matches(".bbmodel").trim_end_matches(".json").to_owned();
    let mut written = Vec::new();
    if file_name.ends_with(".geo.json") {
        write_json(path, &bedrock_geometry(&model, &names, &stem), &mut written)?;
        write_bytes(&path.with_file_name(format!("{stem}.png")), &png, &mut written)?;
    } else if file_name.ends_with(".bbmodel") {
        write_json(path, &blockbench_project(&model, &names, &stem, &png), &mut written)?;
    } else {
        write_java(path, &model, &names, &stem, &png, &mut written)?;
    }
    let faces: usize = model.elements.iter().map(|element| element.faces.len()).sum();
    let mut lines = vec![format!(
        "wrote {} ({} elements, {faces} faces, {2}x{2} px texture)",
        written.join(", "),
        model.elements.len(),
        model.texture_side
    )];
    let turns_freely = model
        .elements
        .iter()
        .any(|element| element.element.rotation.is_some_and(|rotation| rotation.single_axis().is_none()));
    if turns_freely
        && !file_name.ends_with(".geo.json")
        && !file_name.ends_with(".bbmodel")
        && PackLayout::of(path, &stem).kind == "item"
    {
        lines.push("note: x/y/z element rotations are documented for block models only; check the item in game".into());
    }
    Ok(lines.join("\n"))
}

fn write_java(
    path: &Path,
    model: &Model,
    names: &[String],
    stem: &str,
    png: &[u8],
    written: &mut Vec<String>,
) -> Result<(), String> {
    let layout = PackLayout::of(path, stem);
    let is_block = layout.kind != "item";
    write_json(path, &java_model(model, names, &layout.texture_id, is_block), written)?;
    write_bytes(&layout.texture_path, png, written)?;
    if let Some(definition) = &layout.item_definition {
        write_json(definition, &item_definition(&layout.model_id), written)?;
    }
    Ok(())
}

/// Where a Java model's texture and item definition belong, read from the model's own path.
struct PackLayout {
    kind: String,
    texture_id: String,
    model_id: String,
    texture_path: PathBuf,
    item_definition: Option<PathBuf>,
}

impl PackLayout {
    fn of(path: &Path, stem: &str) -> Self {
        let parts: Vec<String> = path.iter().map(|part| part.to_string_lossy().into_owned()).collect();
        let pack = parts
            .iter()
            .rposition(|part| part == "assets")
            .filter(|at| parts.get(at + 2).is_some_and(|folder| folder == "models"));
        let Some(at) = pack.filter(|at| parts.len() > at + 4) else {
            return Self {
                kind: "block".into(),
                texture_id: format!("{FALLBACK_NAMESPACE}:block/{stem}"),
                model_id: format!("{FALLBACK_NAMESPACE}:block/{stem}"),
                texture_path: path.with_file_name(format!("{stem}.png")),
                item_definition: None,
            };
        };
        let namespace = &parts[at + 1];
        let kind = parts[at + 3].clone();
        // Subfolders under models/<kind>/ carry over to the texture and model ids.
        let inner: Vec<&str> = parts[at + 4..parts.len() - 1].iter().map(String::as_str).chain([stem]).collect();
        let relative = inner.join("/");
        let root: PathBuf = parts[..=at + 1].iter().collect();
        let texture_path = root.join("textures").join(&kind).join(format!("{relative}.png"));
        let item_definition = (kind == "item").then(|| root.join("items").join(format!("{relative}.json")));
        Self {
            texture_id: format!("{namespace}:{kind}/{relative}"),
            model_id: format!("{namespace}:{kind}/{relative}"),
            kind,
            texture_path,
            item_definition,
        }
    }
}

fn write_json(path: &Path, value: &serde_json::Value, written: &mut Vec<String>) -> Result<(), String> {
    let text =
        serde_json::to_string_pretty(value).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    write_bytes(path, text.as_bytes(), written)
}

fn write_bytes(path: &Path, bytes: &[u8], written: &mut Vec<String>) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(path, bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    written.push(path.display().to_string());
    Ok(())
}
