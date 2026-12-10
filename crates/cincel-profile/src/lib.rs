//! Target profiles (Roblox, Godot, Unity, 3D printing, Minecraft): what each changes at export,
//! the briefing the agent gets, and how a project's profile is found (cincel.toml, then the
//! engine files in the project folder).

mod checks;
mod detect;
mod fidelity;
mod profile;
mod rules;
mod settings;

pub use checks::check;
pub use detect::{Detection, detect};
pub use fidelity::roblox_fidelity;
pub use profile::Profile;
pub use rules::{ExportRules, OutputFormat, ROBLOX_STUD_METERS, ROBLOX_TEXTURE_SIDE, ROBLOX_TRIANGLE_LIMIT};
pub use settings::{SETTINGS_FILE, save_profile, saved_profile};
