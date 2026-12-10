//! Adapter that runs the B-rep suite through monstertruck 0.4.3 (the truck fork): its builder,
//! classic marching booleans, rolling-ball fillets, strict tessellator and STEP writer.

mod blends;
mod booleans;
mod booleans_cases;
mod evidence;
mod feature_cases;
mod part_cases;
mod shapes;

use super::cases::CaseId;
use super::kernel::{BrepKernel, Evidence, Failure};
use monstertruck::modeling::Solid;

#[derive(Debug, Clone, Copy)]
pub struct Monstertruck;

impl BrepKernel for Monstertruck {
    /// Every solid of the result: two for a split, one otherwise.
    type Part = Vec<Solid>;

    fn name(self) -> &'static str {
        "monstertruck"
    }

    fn build(self, case: CaseId) -> Result<Self::Part, Failure> {
        match case {
            CaseId::MotorBracket | CaseId::HexNut | CaseId::Flange => part_cases::build(case).map(|solid| vec![solid]),
            CaseId::Box
            | CaseId::Cylinder
            | CaseId::ThroughHole
            | CaseId::BlindHole
            | CaseId::BoltPattern
            | CaseId::BossFuse
            | CaseId::Common
            | CaseId::CrossCylinderCut
            | CaseId::PipeTee
            | CaseId::RotatedCut
            | CaseId::TurnedSquareFuse
            | CaseId::CoplanarFuse
            | CaseId::EdgeTouchFuse
            | CaseId::TangentCylinderFuse
            | CaseId::FlushPocketCut => booleans_cases::build(case).map(|solid| vec![solid]),
            _ => feature_cases::build(case),
        }
    }

    fn evidence(self, part: &Self::Part) -> Evidence {
        evidence::gather(part)
    }
}
