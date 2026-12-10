//! The project's `cincel.toml`: where the chosen profile is kept so the next session starts with it.
//! Other keys in the file are left as they are.

use crate::profile::Profile;
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE: &str = "cincel.toml";
const PROFILE_KEY: &str = "profile";

/// The nearest `cincel.toml` at or above `folder`.
pub fn settings_path(folder: &Path) -> Option<PathBuf> {
    folder.ancestors().map(|ancestor| ancestor.join(SETTINGS_FILE)).find(|path| path.is_file())
}

/// The profile saved in the nearest `cincel.toml`, if any.
pub fn saved_profile(folder: &Path) -> Result<Option<(Profile, PathBuf)>, String> {
    let Some(path) = settings_path(folder) else { return Ok(None) };
    let table = read_table(&path)?;
    let Some(value) = table.get(PROFILE_KEY) else { return Ok(None) };
    let name = value.as_str().ok_or_else(|| format!("{}: `{PROFILE_KEY}` must be a string", path.display()))?;
    let profile = Profile::parse(name).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Some((profile, path)))
}

/// Writes `profile` into the nearest `cincel.toml`, or a new one in `folder`. Returns the file.
pub fn save_profile(folder: &Path, profile: &Profile) -> Result<PathBuf, String> {
    let path = settings_path(folder).unwrap_or_else(|| folder.join(SETTINGS_FILE));
    let mut table = if path.is_file() { read_table(&path)? } else { toml::Table::new() };
    table.insert(PROFILE_KEY.into(), toml::Value::String(profile.to_string()));
    let text = toml::to_string(&table).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    std::fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(path)
}

fn read_table(path: &Path) -> Result<toml::Table, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    text.parse::<toml::Table>().map_err(|error| format!("{} is not valid TOML: {error}", path.display()))
}
