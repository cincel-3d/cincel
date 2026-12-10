//! Profiles found from real project layouts in a temporary folder, and kept in cincel.toml.

use cincel_profile::{Profile, detect, save_profile, saved_profile};
use std::path::{Path, PathBuf};

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("cincel-profile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (relative, text) in files {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    std::fs::create_dir_all(root.join("models")).unwrap();
    root
}

/// A project name, its files (path, text) and the profile they should give.
type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], Profile);

fn detected(root: &Path) -> Option<Profile> {
    detect(&root.join("models")).map(|detection| detection.profile)
}

#[test]
fn engine_project_files_name_the_profile_from_a_subfolder() {
    let cases: [Case; 5] = [
        ("rojo", &[("default.project.json", "{}")], Profile::Roblox),
        ("godot", &[("project.godot", "config_version=5")], Profile::Godot),
        ("unity", &[("ProjectSettings/ProjectVersion.txt", "m_EditorVersion: 6000.3.1f1")], Profile::Unity),
        (
            "fabric",
            &[
                ("src/main/resources/fabric.mod.json", r#"{"depends": {"minecraft": "~1.21.4"}}"#),
                ("gradle.properties", "minecraft_version=1.21.5"),
            ],
            Profile::MinecraftJava { version: "1.21.5".into() },
        ),
        (
            "neoforge",
            &[
                ("src/main/resources/META-INF/neoforge.mods.toml", "modLoader=\"javafml\""),
                ("gradle.properties", "minecraft_version=1.21.1"),
            ],
            Profile::MinecraftJava { version: "1.21.1".into() },
        ),
    ];
    for (name, files, expected) in cases {
        let root = project(name, files);
        assert_eq!(detected(&root), Some(expected), "{name}");
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn the_saved_profile_survives_and_keeps_other_settings() {
    let root = project("saved", &[("cincel.toml", "# mine\nother = 3\n")]);
    let models = root.join("models");
    assert_eq!(saved_profile(&models).unwrap(), None);
    let path = save_profile(&models, &Profile::Roblox).unwrap();
    assert_eq!(path, root.join("cincel.toml"), "the existing file is reused");
    let (profile, _) = saved_profile(&models).unwrap().unwrap();
    assert_eq!(profile, Profile::Roblox);
    assert!(std::fs::read_to_string(&path).unwrap().contains("other = 3"));
    std::fs::write(&path, "profile = \"unreal\"\n").unwrap();
    assert!(saved_profile(&models).unwrap_err().contains("unknown profile"));
    std::fs::remove_dir_all(root).unwrap();
}
