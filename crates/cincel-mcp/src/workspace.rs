//! The server's mutable state: one modeling session plus the last script, which edits apply to.

use crate::active_profile::ActiveProfile;
use crate::edits::{ScriptEdit, apply_edits};
use crate::export_file::{Prepared, export_scene};
use crate::export_plan::{ExportChoices, is_step, plan};
use crate::look::{LookOptions, look};
use crate::minecraft_file::export_minecraft;
use crate::minecraft_parts::minecraft_parts;
use crate::reference::{Answer, ReferenceDesk};
use cincel_kernel::Resolution;
use cincel_profile::{OutputFormat, Profile};
use cincel_render::Picture;
use cincel_scene::{BodyMotion, Units};
use cincel_script::run_script_with_spec;
use cincel_session::{ColliderKind, Session, VersionId};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Workspace {
    session: Session,
    /// Script of every version, so edits after an undo or checkout apply to the current one.
    scripts: HashMap<VersionId, String>,
    pub reference: ReferenceDesk,
    pub profile: ActiveProfile,
}

impl Workspace {
    /// A workspace for the project in `folder`, whose profile it reads or guesses.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            session: Session::new(Units::Millimeter, Resolution::default()),
            scripts: HashMap::new(),
            reference: ReferenceDesk::default(),
            profile: ActiveProfile::for_folder(folder),
        }
    }

    /// Switches profile and lists what the current model would have to change for it.
    pub fn switch_profile(&mut self, name: &str) -> Result<String, String> {
        let description = self.profile.switch(name)?;
        if self.session.head_version().is_none() {
            return Ok(format!("{description}\nno model yet"));
        }
        let lines = self.profile_lines()?;
        let fit = if lines.is_empty() {
            "the current model fits this target".to_owned()
        } else {
            format!("does not fit yet:\n{}", lines.join("\n"))
        };
        Ok(format!("{description}\n{fit}"))
    }

    /// What the active profile says about the current model, one problem per line.
    fn profile_lines(&mut self) -> Result<Vec<String>, String> {
        if let Profile::MinecraftJava { version } = &self.profile.profile {
            return Ok(minecraft_parts(&self.session, version)?.problems);
        }
        let scene = self.session.scene().map_err(|error| error.to_string())?;
        Ok(self.profile.mesh_lines(&scene))
    }
}

pub enum HistoryAction<'a> {
    List,
    Undo,
    Checkout(&'a str),
    Checkpoint(&'a str),
}

impl Workspace {
    pub fn run(&mut self, script: Option<String>, edits: &[ScriptEdit]) -> Result<String, String> {
        let source = match (script, edits.is_empty()) {
            (Some(script), true) => script,
            (Some(_), false) => return Err("give either `script` or `edits`, not both".into()),
            (None, false) => {
                let previous = self.current_script().ok_or("no previous script to edit; send `script` first")?;
                apply_edits(previous, edits)?
            }
            (None, true) => return Err("nothing to run: send `script` or `edits`".into()),
        };
        let mut report = run_script_with_spec(&mut self.session, &source, &self.reference.spec())
            .map_err(|error| error.to_string())?;
        for line in self.profile_lines()? {
            report.push('\n');
            report.push_str(&line);
        }
        // Only a script that ran becomes the base for later edits, so a broken edit never sticks.
        if let Some(version) = self.session.head_version() {
            self.scripts.insert(version, source);
        }
        Ok(report)
    }

    fn current_script(&self) -> Option<&str> {
        self.session.head_version().and_then(|version| self.scripts.get(&version)).map(String::as_str)
    }

    pub fn look(&mut self, options: &LookOptions) -> Result<Picture, String> {
        let scene = self.session.scene().map_err(|error| error.to_string())?;
        if scene.parts.is_empty() {
            return Err("nothing to look at yet: run a script first".into());
        }
        look(&scene, options)
    }

    pub fn compare(&mut self) -> Result<Answer, String> {
        let scene = self.session.scene().map_err(|error| error.to_string())?;
        self.reference.compare(&scene)
    }

    pub fn measure(&mut self, part: &str, other: Option<&str>) -> Result<String, String> {
        self.session.measure(part, other).map_err(|error| error.to_string())
    }

    pub fn history(&mut self, action: HistoryAction) -> Result<String, String> {
        let result = match action {
            HistoryAction::List => return Ok(self.session.history_text()),
            HistoryAction::Undo => self.session.undo(),
            HistoryAction::Checkpoint(label) => self.session.checkpoint(label),
            HistoryAction::Checkout(target) => match parse_version(target) {
                Some(id) => self.session.checkout(id),
                None => self.session.checkout_label(target),
            },
        };
        result.map_err(|error| error.to_string())
    }

    pub fn export(&mut self, path: &Path, choices: ExportChoices) -> Result<String, String> {
        let plan = plan(&self.profile.profile, path, choices)?;
        if is_step(path) {
            return self.export_step(path);
        }
        let scene = self.session.scene().map_err(|error| error.to_string())?;
        if let (OutputFormat::MinecraftModel, Profile::MinecraftJava { version }) = (plan.format, &self.profile.profile)
        {
            let found = minecraft_parts(&self.session, version)?;
            return export_minecraft(found, &scene, &self.reference, path, plan.paint);
        }
        let mut colliders_for = |collision: Option<(ColliderKind, BodyMotion)>| {
            collision
                .map(|(kind, motion)| self.session.colliders(kind, motion))
                .transpose()
                .map_err(|error| error.to_string())
        };
        let colliders = colliders_for(plan.collision)?;
        let wants_fidelity = plan.suggests_collision_fidelity && colliders.is_none();
        let fidelity_source = colliders_for(wants_fidelity.then_some((ColliderKind::Pieces, BodyMotion::Static)))?;
        export_scene(Prepared { scene, colliders, fidelity_source }, &self.reference, path, &plan)
    }
}

impl Workspace {
    fn export_step(&mut self, path: &Path) -> Result<String, String> {
        let text = self.session.step().map_err(|error| error.to_string())?;
        std::fs::write(path, &text).map_err(|error| format!("cannot write `{}`: {error}", path.display()))?;
        let parts = self.session.scene().map_err(|error| error.to_string())?.parts.len();
        Ok(format!(
            "wrote {} ({} bytes, {parts} parts, exact surfaces in {})",
            path.display(),
            text.len(),
            self.session.units().symbol()
        ))
    }
}

/// `v3` or `3` selects a version; anything else is a checkpoint label.
fn parse_version(target: &str) -> Option<VersionId> {
    target.strip_prefix('v').unwrap_or(target).parse().ok().map(VersionId)
}
