//! Guesses the profile from the project folder, so the user rarely has to say it: the nearest
//! folder (the working one or a parent) holding an engine's own project file wins.

use crate::profile::{Profile, is_game_version};
use std::path::{Path, PathBuf};

/// A guessed profile and the file that gave it away, for the agent's report.
#[derive(Debug, Clone, PartialEq)]
pub struct Detection {
    pub profile: Profile,
    pub evidence: PathBuf,
}

const FABRIC_MANIFESTS: [&str; 2] = ["src/main/resources/fabric.mod.json", "fabric.mod.json"];
const NEOFORGE_MANIFEST: &str = "src/main/resources/META-INF/neoforge.mods.toml";
const GRADLE_PROPERTIES: &str = "gradle.properties";
/// Rojo's project file (Roblox).
const ROJO_PROJECT: &str = "default.project.json";
const GODOT_PROJECT: &str = "project.godot";
const UNITY_VERSION: &str = "ProjectSettings/ProjectVersion.txt";

/// The profile of the project around `folder`, looking at it and then at each parent.
pub fn detect(folder: &Path) -> Option<Detection> {
    folder.ancestors().find_map(detect_here)
}

fn detect_here(folder: &Path) -> Option<Detection> {
    let found = |relative: &str| Some(folder.join(relative)).filter(|path| path.is_file());
    if let Some(detection) = minecraft(folder) {
        return Some(detection);
    }
    let engines = [(ROJO_PROJECT, Profile::Roblox), (GODOT_PROJECT, Profile::Godot), (UNITY_VERSION, Profile::Unity)];
    engines.into_iter().find_map(|(marker, profile)| found(marker).map(|evidence| Detection { profile, evidence }))
}

/// A Fabric or NeoForge mod; the game version comes from `minecraft_version` in gradle.properties
/// (both loaders' templates set it), else from Fabric's `depends.minecraft`.
fn minecraft(folder: &Path) -> Option<Detection> {
    let fabric = FABRIC_MANIFESTS.iter().map(|relative| folder.join(relative)).find(|path| path.is_file());
    let neoforge = Some(folder.join(NEOFORGE_MANIFEST)).filter(|path| path.is_file());
    let evidence = fabric.clone().or(neoforge)?;
    let from_gradle =
        std::fs::read_to_string(folder.join(GRADLE_PROPERTIES)).ok().and_then(|text| gradle_version(&text));
    let from_fabric = fabric.and_then(|path| std::fs::read_to_string(path).ok()).and_then(|text| fabric_version(&text));
    let version = from_gradle.or(from_fabric)?;
    Some(Detection { profile: Profile::MinecraftJava { version }, evidence })
}

fn gradle_version(properties: &str) -> Option<String> {
    properties.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "minecraft_version").then(|| value.trim().to_owned()).filter(|version| is_game_version(version))
    })
}

/// The first version-looking token of `"minecraft": "~1.21.4"` (or `">=1.21"`).
fn fabric_version(manifest: &str) -> Option<String> {
    let after_key = &manifest[manifest.find("\"minecraft\"")? + "\"minecraft\"".len()..];
    let value = after_key.split('"').nth(1)?;
    let version: String = value
        .chars()
        .skip_while(|character| !character.is_ascii_digit())
        .take_while(|character| character.is_ascii_digit() || *character == '.')
        .collect();
    Some(version.trim_end_matches('.').to_owned()).filter(|version| is_game_version(version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_come_from_gradle_or_fabric() {
        assert_eq!(gradle_version("org.gradle.jvmargs=-Xmx1G\nminecraft_version=1.21.4\n").as_deref(), Some("1.21.4"));
        assert_eq!(
            fabric_version(r#"{"depends": {"fabricloader": ">=0.16", "minecraft": "~1.21.4"}}"#).as_deref(),
            Some("1.21.4")
        );
        assert_eq!(fabric_version(r#"{"depends": {"minecraft": ">=1.20"}}"#).as_deref(), Some("1.20"));
        assert_eq!(fabric_version(r#"{"depends": {"minecraft": "*"}}"#), None);
    }
}
