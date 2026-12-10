//! The profile this server works for: read from cincel.toml, else guessed from the project folder
//! and saved there. Its briefing goes out once, in the first reply after it turns on, so the
//! fixed server instructions (and the client's prompt cache) never change.

use cincel_profile::{Profile, check, detect, save_profile, saved_profile};
use cincel_scene::Scene;
use std::path::{Path, PathBuf};

pub struct ActiveProfile {
    pub profile: Profile,
    folder: PathBuf,
    /// Why this profile is on, for the `profile` tool's answer.
    origin: String,
    pending_briefing: Option<String>,
}

impl ActiveProfile {
    /// The project's profile; a guessed one is saved so the next session starts with it.
    pub fn for_folder(folder: PathBuf) -> Self {
        let (profile, origin) = match saved_profile(&folder) {
            Ok(Some((profile, path))) => (profile, format!("from {}", path.display())),
            Ok(None) => guessed(&folder),
            Err(error) => (Profile::General, format!("default; {error}")),
        };
        let pending_briefing = (profile != Profile::General).then(|| format!("{} ({origin})", profile.briefing()));
        Self { profile, folder, origin, pending_briefing }
    }

    /// The briefing not yet shown, if any; shown once.
    pub fn take_briefing(&mut self) -> Option<String> {
        self.pending_briefing.take()
    }

    /// Lines the current profile adds to a run report from the meshes alone.
    pub fn mesh_lines(&self, scene: &Scene) -> Vec<String> {
        check(&self.profile, scene)
    }

    /// The profile, why it is on, and its briefing (which then needs no separate showing).
    pub fn describe(&mut self) -> String {
        self.pending_briefing = None;
        format!("profile {} ({})\n{}", self.profile, self.origin, self.profile.briefing())
    }

    /// Turns `name` on and saves it; answers with the new profile's description.
    pub fn switch(&mut self, name: &str) -> Result<String, String> {
        let profile = Profile::parse(name)?;
        let path = save_profile(&self.folder, &profile)?;
        self.origin = format!("saved in {}", path.display());
        self.profile = profile;
        Ok(self.describe())
    }
}

fn guessed(folder: &Path) -> (Profile, String) {
    let Some(detection) = detect(folder) else { return (Profile::General, "default; no engine project found".into()) };
    let saved = match save_profile(folder, &detection.profile) {
        Ok(path) => format!("saved in {}", path.display()),
        Err(error) => format!("not saved: {error}"),
    };
    (detection.profile, format!("found {}; {saved}", detection.evidence.display()))
}
