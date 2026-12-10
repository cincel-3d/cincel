//! Judges a built part from its evidence alone: volume against the closed form, the kernel's
//! own checker, and the tessellation through our independent mesh validator.

use super::cases::Case;
use super::export::{self, OutputDirs};
use super::kernel::{Evidence, Probe};
use super::weld::weld_identical_positions;
use crate::mesh_check::{self, MeshReport, TriMesh};
use std::path::PathBuf;

/// Exact B-rep volume must match the closed form this closely (relative).
pub const EXACT_VOLUME_TOLERANCE: f64 = 1e-6;
/// A mesh at `MESH_CHORD` loses at most 4δ/3r of a round section; the suite's smallest radius
/// is 1 mm, so 1 % bounds every case.
pub const MESH_VOLUME_TOLERANCE: f64 = 1e-2;

/// Where the volume used against the closed form came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeSource {
    ExactBrep,
    Mesh,
}

pub struct MeshJudgement {
    pub report: MeshReport,
    /// Relative gap between the mesh volume and the exact B-rep volume, when both exist.
    pub gap_to_exact: Option<f64>,
}

pub struct Judgement {
    pub volume: Option<(f64, VolumeSource)>,
    /// Relative error of `volume` against the case's closed form.
    pub analytic_error: Option<f64>,
    pub self_check: Probe<()>,
    pub mesh: Probe<MeshJudgement>,
    pub step_file: Probe<PathBuf>,
    pub stl_file: Probe<PathBuf>,
}

impl Judgement {
    /// Every criterion the part fails, in Spanish; empty for a correct part.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if let (Some((_, source)), Some(error)) = (self.volume, self.analytic_error) {
            let tolerance =
                if source == VolumeSource::ExactBrep { EXACT_VOLUME_TOLERANCE } else { MESH_VOLUME_TOLERANCE };
            if error > tolerance {
                problems.push(format!("volumen con error relativo {error:.2e} (> {tolerance:.0e})"));
            }
        }
        if self.volume.is_none() {
            problems.push("sin volumen medible".to_owned());
        }
        if let Probe::Failed(reason) = &self.self_check {
            problems.push(format!("comprobador propio: {reason}"));
        }
        match &self.mesh {
            Probe::Done(mesh) => problems.extend(mesh_problems(mesh)),
            Probe::Failed(reason) => problems.push(format!("teselado: {reason}")),
            Probe::Unavailable => {}
        }
        if let Probe::Failed(reason) = &self.step_file {
            problems.push(format!("STEP: {reason}"));
        }
        // A failed tessellation already names itself; only a failed write of a good mesh is new.
        if let (Probe::Done(_), Probe::Failed(reason)) = (&self.mesh, &self.stl_file) {
            problems.push(format!("STL: {reason}"));
        }
        problems
    }
}

fn mesh_problems(mesh: &MeshJudgement) -> Vec<String> {
    let mut problems = Vec::new();
    if !mesh.report.is_valid_solid() {
        let (open, non_manifold) = (mesh.report.open_edges, mesh.report.non_manifold_edges);
        problems.push(format!("malla no estanca: {open} aristas abiertas, {non_manifold} no variedad"));
    }
    if let Some(gap) = mesh.gap_to_exact.filter(|gap| *gap > MESH_VOLUME_TOLERANCE) {
        problems.push(format!("volumen de malla difiere del B-rep en {gap:.2e}"));
    }
    problems
}

pub fn judge(case: &Case, evidence: Evidence, output: &OutputDirs) -> Judgement {
    let exact = match evidence.exact_volume {
        Probe::Done(volume) => Some(volume),
        _ => None,
    };
    let meshes = match evidence.mesh {
        Probe::Done(meshes) => Probe::Done(meshes.iter().map(weld_identical_positions).collect::<Vec<_>>()),
        Probe::Unavailable => Probe::Unavailable,
        Probe::Failed(reason) => Probe::Failed(reason),
    };
    let mesh_judgement = match &meshes {
        Probe::Done(welded) => Probe::Done(judge_meshes(welded, exact)),
        Probe::Unavailable => Probe::Unavailable,
        Probe::Failed(reason) => Probe::Failed(reason.clone()),
    };
    let mesh = match meshes {
        Probe::Done(welded) => Probe::Done(concatenate(welded)),
        Probe::Unavailable => Probe::Unavailable,
        Probe::Failed(reason) => Probe::Failed(reason),
    };
    let volume = exact.map(|volume| (volume, VolumeSource::ExactBrep)).or(match &mesh_judgement {
        Probe::Done(judged) => Some((judged.report.volume, VolumeSource::Mesh)),
        _ => None,
    });
    let analytic_error =
        case.expected_volume.zip(volume).map(|(expected, (measured, _))| relative_gap(measured, expected));
    let step_file = export::write_step(output, case.slug, evidence.step);
    let stl_file = export::write_stl(output, case.slug, &mesh);
    Judgement { volume, analytic_error, self_check: evidence.self_check, mesh: mesh_judgement, step_file, stl_file }
}

/// Each body's mesh is validated on its own; the counts and volumes are then summed.
fn judge_meshes(meshes: &[TriMesh], exact: Option<f64>) -> MeshJudgement {
    let mut report = MeshReport::default();
    for body_report in meshes.iter().map(mesh_check::inspect) {
        report.triangle_count += body_report.triangle_count;
        report.open_edges += body_report.open_edges;
        report.non_manifold_edges += body_report.non_manifold_edges;
        report.degenerate_triangles += body_report.degenerate_triangles;
        report.volume += body_report.volume;
    }
    let gap_to_exact = exact.map(|volume| relative_gap(report.volume, volume));
    MeshJudgement { report, gap_to_exact }
}

/// All bodies' meshes in one, indices shifted, for the STL file only.
fn concatenate(meshes: Vec<TriMesh>) -> TriMesh {
    let mut combined = TriMesh { positions: Vec::new(), triangles: Vec::new() };
    for mesh in meshes {
        let offset = combined.positions.len() as u32;
        combined.triangles.extend(mesh.triangles.iter().map(|triangle| triangle.map(|index| index + offset)));
        combined.positions.extend(mesh.positions);
    }
    combined
}

fn relative_gap(measured: f64, reference: f64) -> f64 {
    (measured - reference).abs() / reference.abs()
}
