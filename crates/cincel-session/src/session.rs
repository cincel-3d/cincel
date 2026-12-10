//! Orchestrates a run: evaluate parts, measure what changed, find placement problems and silent
//! mistakes, store the version and answer with the delta report.

use crate::checks::{Check, Lookup, failure_of};
use crate::contact_cache::ContactCache;
use crate::delta::{PartChange, diff, is_changed};
use crate::error::SessionError;
use crate::history::{History, PartState, VersionId};
use crate::warnings::{Warning, collect};
use crate::{measure, placement, report};
use cincel_collision::{ColliderKind, part_collider};
use cincel_graph::{EvaluationError, Evaluator, Graph, NodeId};
use cincel_kernel::{Resolution, Solid};
use cincel_scene::{BodyMotion, Material, Scene, SceneColliders, Units};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use web_time::Instant;

/// Script line that created each node, so errors and warnings point at source.
pub type SourceLines = HashMap<NodeId, u32>;

#[derive(Debug, Clone)]
pub struct PartDeclaration {
    pub name: String,
    pub node: NodeId,
    pub material: Material,
}

pub struct Session {
    pub(crate) graph: Graph,
    pub(crate) evaluator: Evaluator,
    pub(crate) history: History,
    checked_nodes: HashMap<NodeId, Vec<Warning>>,
    contacts: ContactCache,
    lines: SourceLines,
    pub(crate) units: Units,
}

impl Session {
    pub fn new(units: Units, resolution: Resolution) -> Self {
        Self {
            graph: Graph::default(),
            evaluator: Evaluator::new(resolution),
            history: History::default(),
            checked_nodes: HashMap::new(),
            contacts: ContactCache::default(),
            lines: SourceLines::new(),
            units,
        }
    }

    /// Scripts add their nodes here before calling `run`.
    pub fn graph_mut(&mut self) -> &mut Graph {
        &mut self.graph
    }

    pub fn units(&self) -> Units {
        self.units
    }

    /// The modeling graph, for exporters that read a part's construction rather than its mesh.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The script line that created `node`, if a script did.
    pub fn source_line(&self, node: NodeId) -> Option<u32> {
        self.lines.get(&node).copied()
    }

    /// The current version's parts: name, graph root and material, in declaration order.
    pub fn part_roots(&self) -> Vec<(String, NodeId, Material)> {
        let parts = self.history.head().map(|version| version.parts.as_slice()).unwrap_or_default();
        parts.iter().map(|part| (part.name.clone(), part.node, part.material)).collect()
    }

    pub fn run(
        &mut self,
        declarations: Vec<PartDeclaration>,
        lines: SourceLines,
        checks: Vec<Check>,
    ) -> Result<String, SessionError> {
        let started = Instant::now();
        self.lines.extend(lines);
        require_unique_names(&declarations)?;
        let (parts, solids) = self.evaluate_parts(declarations)?;
        let roots: Vec<NodeId> = parts.iter().map(|part| part.node).collect();
        let warnings = collect(&self.graph, &mut self.evaluator, &roots, &mut self.checked_nodes)
            .map_err(|error| self.located(error))?;
        let previous =
            self.history.head().map(|version| (version.parts.clone(), version.warnings.clone())).unwrap_or_default();
        let changed: Vec<bool> = parts.iter().map(|part| is_changed(&previous.0, part)).collect();
        let relations = placement::relations(&parts, &solids, &changed, &mut self.contacts)
            .map_err(|error| SessionError::new(error.to_string()))?;
        let (new_warnings, old_warning_count) = self.split_warnings(&warnings, &previous.1);
        let check_failures = failed_checks(&checks, &parts, &solids, &mut self.contacts)?;
        self.contacts.keep_only(&parts.iter().map(|part| part.node).collect());
        let version = self.history.push(parts, warnings);
        let after = &self.history.head().expect("a version was just pushed").parts;
        let changes = diff(&previous.0, after);
        let kept = changes.iter().filter(|change| !matches!(change, PartChange::Removed(_))).count();
        let summary = report::RunSummary {
            version: version.0,
            milliseconds: started.elapsed().as_millis(),
            units: self.units.symbol(),
            triangles: after.iter().map(|part| part.facts.triangles).sum(),
            unchanged: after.len() - kept,
            changes,
            relations,
            new_warnings,
            old_warning_count,
            checks_total: checks.len(),
            check_failures,
        };
        Ok(report::render(&summary))
    }

    fn evaluate_parts(
        &mut self,
        declarations: Vec<PartDeclaration>,
    ) -> Result<(Vec<PartState>, Vec<Arc<Solid>>), SessionError> {
        let mut parts = Vec::with_capacity(declarations.len());
        let mut solids = Vec::with_capacity(declarations.len());
        for declaration in declarations {
            let solid = self.evaluate(declaration.node)?;
            parts.push(PartState {
                name: declaration.name,
                node: declaration.node,
                material: declaration.material,
                facts: solid.facts(),
            });
            solids.push(solid);
        }
        Ok((parts, solids))
    }

    /// The version that edits, measurements and exports currently refer to.
    pub fn head_version(&self) -> Option<VersionId> {
        self.history.head().map(|version| version.id)
    }

    pub fn undo(&mut self) -> Result<String, SessionError> {
        let parent = self
            .history
            .head()
            .and_then(|version| version.parent)
            .ok_or_else(|| SessionError::new("nothing to undo"))?;
        self.checkout(parent)
    }

    pub fn checkout(&mut self, id: VersionId) -> Result<String, SessionError> {
        let version = self.history.checkout(id)?;
        let names: Vec<&str> = version.parts.iter().map(|part| part.name.as_str()).collect();
        Ok(format!("at v{}: {}", id.0, names.join(", ")))
    }

    pub fn checkout_label(&mut self, label: &str) -> Result<String, SessionError> {
        let id = self
            .history
            .find_label(label)
            .ok_or_else(|| SessionError::new(format!("no checkpoint named `{label}`")))?;
        self.checkout(id)
    }

    pub fn checkpoint(&mut self, label: &str) -> Result<String, SessionError> {
        let id = self.history.label_head(label)?;
        Ok(format!("v{} saved as `{label}`", id.0))
    }

    /// One line per version: `v3<-v2 [label] 4 parts 1 warn`, `*` marks the current one.
    pub fn history_text(&self) -> String {
        self.history
            .versions()
            .iter()
            .map(|version| {
                let parent = version.parent.map(|parent| format!("<-v{}", parent.0)).unwrap_or_default();
                let label = version.label.as_ref().map(|label| format!(" [{label}]")).unwrap_or_default();
                let marker = if self.history.is_head(version.id) { "*" } else { "" };
                format!(
                    "{marker}v{}{parent}{label} {} parts {} warn",
                    version.id.0,
                    version.parts.len(),
                    version.warnings.len()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn measure(&mut self, first: &str, second: Option<&str>) -> Result<String, SessionError> {
        let first_solid = self.part_solid(first)?;
        let Some(second) = second else {
            return Ok(measure::part(first, &first_solid));
        };
        let second_solid = self.part_solid(second)?;
        measure::between(first, &first_solid, second, &second_solid)
            .map_err(|error| SessionError::new(error.to_string()))
    }

    /// The current version as a scene for rendering and export.
    pub fn scene(&mut self) -> Result<Scene, SessionError> {
        let parts = self.history.head().map(|version| version.parts.clone()).unwrap_or_default();
        let mut scene = Scene { units: self.units, parts: Vec::with_capacity(parts.len()) };
        for part in parts {
            scene.parts.push(self.evaluate(part.node)?.to_part(&part.name, part.material));
        }
        Ok(scene)
    }

    /// Collision shapes of the current version's parts, in the same order as [`Session::scene`].
    pub fn colliders(&mut self, kind: ColliderKind, motion: BodyMotion) -> Result<SceneColliders, SessionError> {
        let parts = self.history.head().map(|version| version.parts.clone()).unwrap_or_default();
        let mut colliders = SceneColliders { motion, parts: Vec::with_capacity(parts.len()) };
        for part in parts {
            let collider = part_collider(&self.graph, &mut self.evaluator, part.node, kind);
            colliders.parts.push(collider.map_err(|error| self.located(error))?);
        }
        Ok(colliders)
    }

    fn part_solid(&mut self, name: &str) -> Result<Arc<Solid>, SessionError> {
        let parts = self.history.head().map(|version| version.parts.as_slice()).unwrap_or_default();
        let Some(part) = parts.iter().find(|part| part.name == name) else {
            let known: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
            return Err(SessionError::new(format!("no part `{name}`; parts: {}", known.join(", "))));
        };
        let node = part.node;
        self.evaluate(node)
    }

    fn evaluate(&mut self, node: NodeId) -> Result<Arc<Solid>, SessionError> {
        self.evaluator.evaluate(&self.graph, node).map_err(|error| self.located(error))
    }

    pub(crate) fn located(&self, error: EvaluationError) -> SessionError {
        SessionError::at(error.error.to_string(), self.lines.get(&error.node).copied())
    }

    fn split_warnings(&self, warnings: &[Warning], previous: &[Warning]) -> (Vec<String>, usize) {
        let mut new = Vec::new();
        let mut old = 0;
        for warning in warnings {
            if previous.contains(warning) {
                old += 1;
                continue;
            }
            let line = self.lines.get(&warning.node).map(|line| format!("L{line}: ")).unwrap_or_default();
            new.push(format!("{line}{}", warning.message));
        }
        (new, old)
    }
}

fn failed_checks(
    checks: &[Check],
    parts: &[PartState],
    solids: &[Arc<Solid>],
    contacts: &mut ContactCache,
) -> Result<Vec<String>, SessionError> {
    let lookup = Lookup { parts, solids };
    let mut failures = Vec::new();
    for check in checks {
        let failure =
            failure_of(check, &lookup, contacts).map_err(|error| SessionError::at(error.to_string(), check.line))?;
        if let Some(why) = failure {
            let line = check.line.map(|line| format!("L{line}: ")).unwrap_or_default();
            failures.push(format!("{line}{why}"));
        }
    }
    Ok(failures)
}

fn require_unique_names(declarations: &[PartDeclaration]) -> Result<(), SessionError> {
    let mut seen = HashSet::new();
    for declaration in declarations {
        if declaration.name.trim().is_empty() {
            return Err(SessionError::new("a part has an empty name"));
        }
        if !seen.insert(declaration.name.as_str()) {
            return Err(SessionError::new(format!("two parts are named `{}`; names must be unique", declaration.name)));
        }
    }
    Ok(())
}
