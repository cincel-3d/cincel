//! Writes the part spec next to the art as `<name>.spec.json`: sizes, centers and boxes a person
//! or another tool can read without Cincel. Derived from the setup, so it is rewritten, never read.

use cincel_reference::part_spec::MeasuredSpec;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
struct SpecFile<'a> {
    units: &'a str,
    /// Model frame: centered on x and y, bottom at z 0; `null` where no view shows an axis.
    parts: BTreeMap<&'a str, PartEntry>,
    warnings: &'a [String],
}

#[derive(Serialize)]
struct PartEntry {
    size: [Option<f64>; 3],
    center: [Option<f64>; 3],
    min: [Option<f64>; 3],
    max: [Option<f64>; 3],
    /// `#rrggbb`, or `null` when the art shows no paint of the part.
    color: Option<String>,
}

pub fn spec_path(art: &Path) -> PathBuf {
    art.with_extension("spec.json")
}

pub fn write_spec(art: &Path, units: &str, measured: &MeasuredSpec) -> Result<(), String> {
    let parts = measured
        .spec
        .iter()
        .map(|(name, spec)| {
            let entry = PartEntry {
                size: spec.size(),
                center: spec.center(),
                min: spec.min,
                max: spec.max,
                color: spec.color_hex(),
            };
            (name.as_str(), entry)
        })
        .collect();
    let file = SpecFile { units, parts, warnings: &measured.warnings };
    let text = serde_json::to_string_pretty(&file).map_err(|error| format!("could not encode the spec: {error}"))?;
    let path = spec_path(art);
    std::fs::write(&path, text).map_err(|error| format!("could not write {}: {error}", path.display()))
}
