//! What the agent decided about a reference (view names, the known length, which art regions show
//! which part), saved next to the art as `<name>.cincel.json` so a later session reopens it ready.

use cincel_reference::art_pick::{ArtPick, parse_pick};
use cincel_reference::part_compare::PartAssignment;
use cincel_reference::pick_masks::view_assignments;
use cincel_reference::plane::parse_view;
use cincel_reference::sheet::Sheet;
use cincel_render::View;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReferenceSetup {
    pub views: Vec<String>,
    pub known: String,
    /// Part name → "front 2 3, right E3:H4": art regions or segmenter cells per view.
    #[serde(default)]
    pub parts: BTreeMap<String, String>,
}

pub fn setup_path(art: &Path) -> PathBuf {
    art.with_extension("cincel.json")
}

pub fn read_setup(art: &Path) -> Result<Option<ReferenceSetup>, String> {
    let path = setup_path(art);
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|error| format!("could not read {}: {error}", path.display()))?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("{} is not a valid reference setup: {error}", path.display()))
}

pub fn write_setup(art: &Path, setup: &ReferenceSetup) -> Result<(), String> {
    let path = setup_path(art);
    let text = serde_json::to_string_pretty(setup).map_err(|error| format!("could not encode the setup: {error}"))?;
    std::fs::write(&path, text).map_err(|error| format!("could not write {}: {error}", path.display()))
}

/// Parses "front 2 3, right E3:H4 -F4" and checks every view, region and cell exists on the sheet.
pub fn parse_parts(sheet: &Sheet, part: &str, text: &str) -> Result<Vec<(View, ArtPick)>, String> {
    text.split(',')
        .map(|entry| {
            let words: Vec<&str> = entry.split_whitespace().collect();
            let (view_name, picks) =
                words.split_first().ok_or_else(|| format!("part {part}: empty entry in `{text}`"))?;
            let view = parse_view(view_name)?;
            let pick =
                parse_pick(sheet.view(view)?, picks).map_err(|error| format!("part {part}, {view_name}: {error}"))?;
            Ok((view, pick))
        })
        .collect()
}

/// Every part's art in one view: painted regions as given, cells split along the drawing's lines.
pub fn assignments_for(sheet: &Sheet, setup: &ReferenceSetup, view: View) -> Result<Vec<PartAssignment>, String> {
    let Ok(reference_view) = sheet.view(view) else { return Ok(Vec::new()) };
    let mut picks = Vec::new();
    for (part, text) in &setup.parts {
        let entry = parse_parts(sheet, part, text)?.into_iter().find(|(entry_view, _)| *entry_view == view);
        if let Some((_, pick)) = entry {
            picks.push((part.clone(), pick));
        }
    }
    view_assignments(sheet, reference_view, &picks)
}
