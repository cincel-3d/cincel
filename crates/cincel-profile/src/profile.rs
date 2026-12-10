//! The target a model is made for. The core never changes with it; it changes what the agent is
//! told, what each run checks and how export writes the file.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Profile {
    /// Any GLB or STL consumer; nothing is adapted.
    #[default]
    General,
    Roblox,
    Unity,
    Godot,
    /// FDM/SLA printing: STL in millimeters, standing on the bed.
    Print,
    /// Minecraft Java Edition at a game version such as `1.21.4`: block and item models of boxes.
    MinecraftJava {
        version: String,
    },
}

const MINECRAFT_JAVA_PREFIX: &str = "minecraft-java-";
const NAMES: &str = "general, roblox, unity, godot, impresion-3d, minecraft-java-<version>";

impl Profile {
    /// Reads a profile name: `general`, `roblox`, `unity`, `godot`, `impresion-3d` or
    /// `minecraft-java-<version>` (e.g. `minecraft-java-1.21.4`).
    pub fn parse(name: &str) -> Result<Self, String> {
        let name = name.trim().to_ascii_lowercase();
        match name.as_str() {
            "general" => Ok(Self::General),
            "roblox" => Ok(Self::Roblox),
            "unity" => Ok(Self::Unity),
            "godot" => Ok(Self::Godot),
            "impresion-3d" | "print" => Ok(Self::Print),
            _ => match name.strip_prefix(MINECRAFT_JAVA_PREFIX) {
                Some(version) if is_game_version(version) => Ok(Self::MinecraftJava { version: version.to_owned() }),
                Some(version) => Err(format!("`{version}` is not a Minecraft version like 1.21.4")),
                None => Err(format!("unknown profile `{name}`; profiles: {NAMES}")),
            },
        }
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::General => write!(formatter, "general"),
            Self::Roblox => write!(formatter, "roblox"),
            Self::Unity => write!(formatter, "unity"),
            Self::Godot => write!(formatter, "godot"),
            Self::Print => write!(formatter, "impresion-3d"),
            Self::MinecraftJava { version } => write!(formatter, "{MINECRAFT_JAVA_PREFIX}{version}"),
        }
    }
}

/// `1.21`, `1.21.4`: numbers joined by dots, at least two of them.
pub(crate) fn is_game_version(text: &str) -> bool {
    let numbers: Vec<&str> = text.split('.').collect();
    numbers.len() >= 2
        && numbers.iter().all(|number| !number.is_empty() && number.chars().all(|character| character.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_bad_ones_list_the_choices() {
        for name in ["general", "roblox", "unity", "godot", "impresion-3d", "minecraft-java-1.21.4"] {
            assert_eq!(Profile::parse(name).unwrap().to_string(), name);
        }
        assert!(Profile::parse("unreal").unwrap_err().contains("minecraft-java-<version>"));
        assert!(Profile::parse("minecraft-java-latest").is_err());
    }
}
