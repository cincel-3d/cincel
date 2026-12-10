//! The arris 0.13 adapter: builds every suite case through arris's public operations.

mod booleans;
mod convert;
mod evidence;
mod features;
mod parts;
mod select;
mod shapes;

use super::cases::CaseId;
use super::kernel::{BrepKernel, Evidence, Failure};
use arris::topo::Model;
use evidence::ArrisPart;

#[derive(Debug, Clone, Copy)]
pub struct Arris;

impl BrepKernel for Arris {
    type Part = ArrisPart;

    fn name(self) -> &'static str {
        "arris"
    }

    fn build(self, case: CaseId) -> Result<ArrisPart, Failure> {
        let mut model = Model::default();
        let bodies = match case {
            CaseId::FilletEdge
            | CaseId::FilletTopChain
            | CaseId::FilletHoleRim
            | CaseId::ChamferEdge
            | CaseId::ShellOpenBox
            | CaseId::ShellAfterFillet
            | CaseId::OffsetFaces => vec![features::build(&mut model, case)?],
            CaseId::ExtrudeL
            | CaseId::RevolveBowl
            | CaseId::SweepLine
            | CaseId::SweepArc
            | CaseId::SweepHelix
            | CaseId::LoftRuled
            | CaseId::LoftSmooth
            | CaseId::MirrorFuse
            | CaseId::Transform
            | CaseId::SplitPlane => shapes::build(&mut model, case)?,
            CaseId::MotorBracket | CaseId::HexNut | CaseId::Flange => {
                vec![parts::build(&mut model, case)?]
            }
            _ => vec![booleans::build(&mut model, case)?],
        };
        Ok(ArrisPart { model, bodies })
    }

    fn evidence(self, part: &ArrisPart) -> Evidence {
        evidence::gather(part)
    }
}
