//! The solidcore 1.0.1 adapter (a pure-Rust port of NVIDIA's SMLib): builds every suite case
//! through solidcore's public API and reports its own volume and validity checks.

mod blends;
mod booleans;
mod contacts;
mod evidence;
mod geometry;
mod motion;
mod parts;
mod select;
mod sweeps;

use super::cases::CaseId;
use super::kernel::{BrepKernel, Evidence, Failure};
use solidcore::{Brep, Kernel, SolidError};
use std::cell::RefCell;

/// What every builder returns: the bodies of the case, or why there are none.
type Built<T> = Result<T, Failure>;

#[derive(Debug, Clone, Copy)]
pub struct Solidcore;

/// A built case: the kernel whose caches its geometry uses, and every body of the result.
pub struct SolidcorePart {
    kernel: RefCell<Kernel>,
    bodies: RefCell<Vec<Brep>>,
}

impl BrepKernel for Solidcore {
    type Part = SolidcorePart;

    fn name(self) -> &'static str {
        "solidcore"
    }

    fn build(self, case: CaseId) -> Result<SolidcorePart, Failure> {
        let mut kernel = Kernel::default();
        let bodies = build_case(&mut kernel, case)?;
        Ok(SolidcorePart { kernel: RefCell::new(kernel), bodies: RefCell::new(bodies) })
    }

    fn evidence(self, part: &SolidcorePart) -> Evidence {
        evidence::gather(&mut part.kernel.borrow_mut(), &mut part.bodies.borrow_mut())
    }
}

fn build_case(k: &mut Kernel, case: CaseId) -> Built<Vec<Brep>> {
    let single = match case {
        CaseId::Box
        | CaseId::Cylinder
        | CaseId::ThroughHole
        | CaseId::BlindHole
        | CaseId::BoltPattern
        | CaseId::BossFuse
        | CaseId::Common
        | CaseId::CrossCylinderCut
        | CaseId::PipeTee => booleans::build(k, case),
        CaseId::FilletEdge
        | CaseId::FilletTopChain
        | CaseId::FilletHoleRim
        | CaseId::ChamferEdge
        | CaseId::ShellOpenBox
        | CaseId::ShellAfterFillet
        | CaseId::OffsetFaces => blends::build(k, case),
        CaseId::ExtrudeL
        | CaseId::RevolveBowl
        | CaseId::SweepLine
        | CaseId::SweepArc
        | CaseId::SweepHelix
        | CaseId::LoftRuled
        | CaseId::LoftSmooth => sweeps::build(k, case),
        CaseId::MirrorFuse | CaseId::Transform => motion::build(k, case),
        CaseId::SplitPlane => return motion::split(),
        CaseId::MotorBracket | CaseId::HexNut | CaseId::Flange => parts::build(k, case),
        CaseId::RotatedCut
        | CaseId::TurnedSquareFuse
        | CaseId::CoplanarFuse
        | CaseId::EdgeTouchFuse
        | CaseId::TangentCylinderFuse
        | CaseId::FlushPocketCut => contacts::build(k, case),
    };
    single.map(|body| vec![body])
}

/// Sorts a solidcore error: a missing port is an absent operation, an invariant breach or
/// lost entity a fault, anything else the kernel's typed refusal.
fn failure(error: SolidError) -> Failure {
    match error {
        SolidError::Unported { .. } => Failure::Unavailable(error.to_string()),
        SolidError::PortInvariant { .. } | SolidError::NotFound { .. } => Failure::Error(error.to_string()),
        _ => Failure::Refused(error.to_string()),
    }
}
