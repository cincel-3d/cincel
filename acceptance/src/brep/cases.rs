//! The fixed list of parts and operations every kernel is asked to build. Each variant's
//! geometry is fixed by `spec`; its closed-form volume lives in `analytic`.

use super::analytic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseId {
    /// The plate as a box primitive.
    Box,
    /// Cylinder primitive, axis +z from the origin.
    Cylinder,
    /// Plate minus a z cylinder through its centre.
    ThroughHole,
    /// Plate minus a z cylinder from z = 4 to 11 (6 deep).
    BlindHole,
    /// Pattern plate minus 16 holes in one multi-tool cut where the kernel has one.
    BoltPattern,
    /// Plate plus a z cylinder from z = 5 to 20.
    BossFuse,
    /// Common box ∩ cylinder.
    Common,
    /// Solid main cylinder minus the perpendicular cutter.
    CrossCylinderCut,
    /// Outer main and branch fused, then both bores cut.
    PipeTee,
    /// Cube with its vertical edge at x = y = 20 filleted.
    FilletEdge,
    /// Plate with all four top edges filleted.
    FilletTopChain,
    /// Through-hole plate with the hole's top rim filleted.
    FilletHoleRim,
    /// Cube with its vertical edge at x = y = 20 chamfered.
    ChamferEdge,
    /// Enclosure box shelled inward, open at the top.
    ShellOpenBox,
    /// Enclosure box with its four vertical edges filleted, then shelled open at the top.
    ShellAfterFillet,
    /// The L profile extruded along +y.
    ExtrudeL,
    /// The bowl profile revolved a full turn about z.
    RevolveBowl,
    /// Circle swept along a straight line.
    SweepLine,
    /// Circle swept along a quarter arc.
    SweepArc,
    /// Circle swept along a helix with a fixed binormal (a thread-like coil).
    SweepHelix,
    /// Ruled loft between two squares.
    LoftRuled,
    /// Smooth loft through three circles.
    LoftSmooth,
    /// The extruded L mirrored across x = 0 and fused with itself.
    MirrorFuse,
    /// The through-hole plate moved by the rigid motion.
    Transform,
    /// The through-hole plate split by the oblique plane; both halves kept.
    SplitPlane,
    /// The through-hole plate with its top face and hole wall offset.
    OffsetFaces,
    /// The motor-mount bracket of the arris README.
    MotorBracket,
    /// Hexagon extruded, bore cut, both bore rims chamfered.
    HexNut,
    /// Disc and hub fused, bore and bolt circle cut, hub root and rim filleted.
    Flange,
    /// Cube minus cylinder, both moved by the rigid motion first.
    RotatedCut,
    /// A box fused with its copy turned 45° about z.
    TurnedSquareFuse,
    /// Two boxes sharing part of a face.
    CoplanarFuse,
    /// Two boxes touching along an edge only.
    EdgeTouchFuse,
    /// The plate plus a cylinder resting tangent on its top face.
    TangentCylinderFuse,
    /// The plate minus a pocket whose top is flush with the plate's top.
    FlushPocketCut,
}

#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub id: CaseId,
    /// File name stem for the exported STEP and STL.
    pub slug: &'static str,
    /// Spanish name printed in the summary table.
    pub label: &'static str,
    /// Closed-form volume of the correct result, where one exists.
    pub expected_volume: Option<f64>,
}

fn case(id: CaseId, slug: &'static str, label: &'static str) -> Case {
    Case { id, slug, label, expected_volume: analytic::volume(id) }
}

pub fn all() -> Vec<Case> {
    [primitive_and_boolean_cases(), blend_cases(), sweep_cases(), real_part_cases(), contact_cases()].concat()
}

fn primitive_and_boolean_cases() -> Vec<Case> {
    vec![
        case(CaseId::Box, "box", "caja"),
        case(CaseId::Cylinder, "cylinder", "cilindro"),
        case(CaseId::ThroughHole, "through_hole", "agujero pasante"),
        case(CaseId::BlindHole, "blind_hole", "agujero ciego"),
        case(CaseId::BoltPattern, "bolt_pattern_4x4", "patrón 4x4 (corte múltiple)"),
        case(CaseId::BossFuse, "boss_fuse", "unión de saliente"),
        case(CaseId::Common, "common", "intersección caja∩cilindro"),
        case(CaseId::CrossCylinderCut, "cross_cylinder_cut", "corte cilindro⊥cilindro"),
        case(CaseId::PipeTee, "pipe_tee", "te de tubería"),
    ]
}

fn blend_cases() -> Vec<Case> {
    vec![
        case(CaseId::FilletEdge, "fillet_edge", "redondeo de una arista"),
        case(CaseId::FilletTopChain, "fillet_top_chain", "redondeo cadena superior"),
        case(CaseId::FilletHoleRim, "fillet_hole_rim", "redondeo borde de agujero"),
        case(CaseId::ChamferEdge, "chamfer_edge", "chaflán de una arista"),
        case(CaseId::ShellOpenBox, "shell_open_box", "vaciado caja abierta"),
        case(CaseId::ShellAfterFillet, "shell_after_fillet", "vaciado tras redondeo"),
        case(CaseId::OffsetFaces, "offset_faces", "desplazar caras"),
    ]
}

fn sweep_cases() -> Vec<Case> {
    vec![
        case(CaseId::ExtrudeL, "extrude_l", "extrusión perfil L"),
        case(CaseId::RevolveBowl, "revolve_bowl", "revolución cuenco (arcos)"),
        case(CaseId::SweepLine, "sweep_line", "barrido por recta"),
        case(CaseId::SweepArc, "sweep_arc", "barrido por arco"),
        case(CaseId::SweepHelix, "sweep_helix", "barrido por hélice"),
        case(CaseId::LoftRuled, "loft_ruled", "transición reglada"),
        case(CaseId::LoftSmooth, "loft_smooth", "transición suave"),
        case(CaseId::MirrorFuse, "mirror_fuse", "simetría + unión"),
        case(CaseId::Transform, "transform", "movimiento rígido"),
        case(CaseId::SplitPlane, "split_plane", "partir por plano"),
    ]
}

fn real_part_cases() -> Vec<Case> {
    vec![
        case(CaseId::MotorBracket, "motor_bracket", "soporte de motor"),
        case(CaseId::HexNut, "hex_nut", "tuerca hexagonal"),
        case(CaseId::Flange, "flange", "brida"),
    ]
}

fn contact_cases() -> Vec<Case> {
    vec![
        case(CaseId::RotatedCut, "rotated_cut", "corte con operandos girados"),
        case(CaseId::TurnedSquareFuse, "turned_square_fuse", "unión caja girada 45°"),
        case(CaseId::CoplanarFuse, "coplanar_fuse", "unión caras coplanares"),
        case(CaseId::EdgeTouchFuse, "edge_touch_fuse", "unión tocando en arista"),
        case(CaseId::TangentCylinderFuse, "tangent_cylinder_fuse", "unión cilindro tangente"),
        case(CaseId::FlushPocketCut, "flush_pocket_cut", "bolsillo enrasado"),
    ]
}
