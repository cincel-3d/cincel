//! Every run becomes a version with a parent, so undo is a checkout of the parent and trying an
//! alternative after an undo naturally forms a branch without losing the first attempt.

use crate::error::SessionError;
use crate::warnings::Warning;
use cincel_graph::NodeId;
use cincel_kernel::SolidFacts;
use cincel_scene::Material;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VersionId(pub u32);

#[derive(Debug, Clone)]
pub(crate) struct PartState {
    pub name: String,
    pub node: NodeId,
    pub material: Material,
    pub facts: SolidFacts,
}

#[derive(Debug, Clone)]
pub(crate) struct Version {
    pub id: VersionId,
    pub parent: Option<VersionId>,
    pub label: Option<String>,
    pub parts: Vec<PartState>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    versions: Vec<Version>,
    head: Option<VersionId>,
}

impl History {
    pub fn head(&self) -> Option<&Version> {
        self.head.map(|id| &self.versions[id.0 as usize])
    }

    pub fn versions(&self) -> &[Version] {
        &self.versions
    }

    pub fn is_head(&self, id: VersionId) -> bool {
        self.head == Some(id)
    }

    pub fn push(&mut self, parts: Vec<PartState>, warnings: Vec<Warning>) -> VersionId {
        let id = VersionId(self.versions.len() as u32);
        self.versions.push(Version { id, parent: self.head, label: None, parts, warnings });
        self.head = Some(id);
        id
    }

    pub fn checkout(&mut self, id: VersionId) -> Result<&Version, SessionError> {
        if id.0 as usize >= self.versions.len() {
            return Err(SessionError::new(format!(
                "no version v{}; latest is v{}",
                id.0,
                self.versions.len().saturating_sub(1)
            )));
        }
        self.head = Some(id);
        Ok(&self.versions[id.0 as usize])
    }

    pub fn find_label(&self, label: &str) -> Option<VersionId> {
        self.versions.iter().rev().find(|version| version.label.as_deref() == Some(label)).map(|version| version.id)
    }

    pub fn label_head(&mut self, label: &str) -> Result<VersionId, SessionError> {
        let id = self.head.ok_or_else(|| SessionError::new("nothing to checkpoint yet: run a script first"))?;
        self.versions[id.0 as usize].label = Some(label.to_string());
        Ok(id)
    }
}
