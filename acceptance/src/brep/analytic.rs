//! Closed-form volumes of the suite's parts, derived from `spec` alone (never from a kernel),
//! so every kernel's result is judged against the same independent number.

use super::cases::CaseId;
use super::sketch::{self, PlanarLoop, Segment};
use super::spec::*;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// Composite Simpson intervals: the integrands are smooth, so the error is far below 1e-12.
const SIMPSON_INTERVALS: usize = 4096;

pub fn volume(id: CaseId) -> Option<f64> {
    match id {
        CaseId::Box
        | CaseId::Cylinder
        | CaseId::ThroughHole
        | CaseId::BlindHole
        | CaseId::BoltPattern
        | CaseId::BossFuse
        | CaseId::Common
        | CaseId::CrossCylinderCut
        | CaseId::PipeTee => Some(boolean_volume(id)),
        CaseId::LoftSmooth => None,
        _ => Some(shaped_volume(id)),
    }
}

fn boolean_volume(id: CaseId) -> f64 {
    match id {
        CaseId::Box => plate(),
        CaseId::Cylinder => disc(CYLINDER_RADIUS) * CYLINDER_HEIGHT,
        CaseId::ThroughHole => through_hole_plate(),
        CaseId::BlindHole => plate() - disc(HOLE_RADIUS) * BLIND_HOLE_DEPTH,
        CaseId::BoltPattern => {
            let holes = (PATTERN_COORDINATES.len() * PATTERN_COORDINATES.len()) as f64;
            product(PATTERN_PLATE_MAX) - holes * disc(PATTERN_HOLE_RADIUS) * PATTERN_PLATE_MAX[2]
        }
        CaseId::BossFuse => plate() + disc(BOSS_RADIUS) * (BOSS_TOP_Z - PLATE_MAX[2]),
        CaseId::Common => square_disc_overlap(COMMON_BOX_HALF, COMMON_CYLINDER_RADIUS) * COMMON_BOX_HEIGHT,
        CaseId::CrossCylinderCut => {
            disc(PIPE_OUTER_RADIUS) * PIPE_LENGTH - 2.0 * half_cross_volume(PIPE_OUTER_RADIUS, BRANCH_OUTER_RADIUS)
        }
        _ => pipe_tee(),
    }
}

fn shaped_volume(id: CaseId) -> f64 {
    let cube = CUBE_SIZE.powi(3);
    match id {
        CaseId::FilletEdge => cube - spandrel_area(EDGE_FILLET_RADIUS) * CUBE_SIZE,
        CaseId::FilletTopChain => {
            let mitred_length = 2.0 * (PLATE_MAX[0] + PLATE_MAX[1]) - 8.0 * spandrel_centroid(TOP_FILLET_RADIUS);
            plate() - spandrel_area(TOP_FILLET_RADIUS) * mitred_length
        }
        CaseId::FilletHoleRim => through_hole_plate() - fillet_ring(HOLE_RADIUS, RIM_FILLET_RADIUS, true),
        CaseId::ChamferEdge => cube - CHAMFER_DISTANCE.powi(2) / 2.0 * CUBE_SIZE,
        CaseId::ShellOpenBox => open_shell(0.0),
        CaseId::ShellAfterFillet => open_shell(ENCLOSURE_CORNER_RADIUS),
        CaseId::OffsetFaces => {
            let height = PLATE_MAX[2] + TOP_FACE_OFFSET;
            PLATE_MAX[0] * PLATE_MAX[1] * height - disc(HOLE_RADIUS - HOLE_WALL_OFFSET) * height
        }
        CaseId::ExtrudeL => l_extrusion(),
        CaseId::MirrorFuse => 2.0 * l_extrusion(),
        CaseId::Transform | CaseId::SplitPlane => through_hole_plate(),
        _ => swept_or_part_volume(id),
    }
}

fn swept_or_part_volume(id: CaseId) -> f64 {
    match id {
        CaseId::RevolveBowl => TAU * contour_integral(&sketch::bowl_profile(), 2) / 2.0,
        CaseId::SweepLine => disc(SWEEP_PROFILE_RADIUS) * SWEEP_LINE_LENGTH,
        CaseId::SweepArc => disc(SWEEP_PROFILE_RADIUS) * SWEEP_ARC_RADIUS * FRAC_PI_2,
        // A helical sweep of a region in a meridian plane: Pappus per turn, whatever the pitch.
        CaseId::SweepHelix => HELIX_TURNS * TAU * HELIX_RADIUS * disc(HELIX_WIRE_RADIUS),
        CaseId::LoftRuled => {
            let [bottom, top] = LOFT_RULED_HALF_SIDES.map(|half| (2.0 * half).powi(2));
            LOFT_RULED_HEIGHT / 3.0 * (bottom + top + (bottom * top).sqrt())
        }
        CaseId::MotorBracket => motor_bracket(),
        CaseId::HexNut => hex_nut(),
        CaseId::Flange => flange(),
        _ => contact_volume(id),
    }
}

fn contact_volume(id: CaseId) -> f64 {
    let contact_cube = CONTACT_CUBE_SIZE.powi(3);
    match id {
        CaseId::RotatedCut => {
            let side = 2.0 * ROTATED_CUBE_HALF;
            side.powi(3) - disc(ROTATED_HOLE_RADIUS) * side
        }
        CaseId::TurnedSquareFuse => {
            (2.0 * TURNED_SQUARE_HALF).powi(2) * (4.0 - 2.0 * 2.0_f64.sqrt()) * TURNED_SQUARE_HEIGHT
        }
        CaseId::CoplanarFuse => contact_cube + box_volume(COPLANAR_SECOND_BOX),
        CaseId::EdgeTouchFuse => contact_cube + box_volume(EDGE_TOUCH_SECOND_BOX),
        CaseId::TangentCylinderFuse => plate() + disc(TANGENT_CYLINDER_RADIUS) * PLATE_MAX[0],
        CaseId::FlushPocketCut => plate() - box_volume(POCKET_BOX),
        other => unreachable!("no closed form is routed for {other:?}"),
    }
}

fn plate() -> f64 {
    product(PLATE_MAX)
}

fn through_hole_plate() -> f64 {
    plate() - disc(HOLE_RADIUS) * PLATE_MAX[2]
}

fn l_extrusion() -> f64 {
    contour_integral(&sketch::l_profile(), 1) * L_DEPTH
}

fn product(extent: [f64; 3]) -> f64 {
    extent.iter().product()
}

fn box_volume([min, max]: [[f64; 3]; 2]) -> f64 {
    (0..3).map(|axis| max[axis] - min[axis]).product()
}

fn disc(radius: f64) -> f64 {
    PI * radius * radius
}

/// Cross-section a fillet of `radius` removes from (or adds to) a right-angled edge.
fn spandrel_area(radius: f64) -> f64 {
    (1.0 - FRAC_PI_4) * radius * radius
}

/// Distance of that cross-section's centroid from either face of the edge.
fn spandrel_centroid(radius: f64) -> f64 {
    radius * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI)
}

/// Volume a fillet adds or removes along a full circular edge of `rim_radius` (Pappus).
fn fillet_ring(rim_radius: f64, radius: f64, material_outside_rim: bool) -> f64 {
    let offset = spandrel_centroid(radius);
    let centroid_radius = if material_outside_rim { rim_radius + offset } else { rim_radius - offset };
    TAU * centroid_radius * spandrel_area(radius)
}

/// Volume a chamfer of `distance` removes along a full circular edge of `rim_radius`.
fn chamfer_ring(rim_radius: f64, distance: f64, material_outside_rim: bool) -> f64 {
    let offset = distance / 3.0;
    let centroid_radius = if material_outside_rim { rim_radius + offset } else { rim_radius - offset };
    TAU * centroid_radius * distance * distance / 2.0
}

/// Area of a centred square of half side `half` inside a disc of `radius` (half < radius < half·√2).
fn square_disc_overlap(half: f64, radius: f64) -> f64 {
    let segment = radius * radius * (half / radius).acos() - half * (radius * radius - half * half).sqrt();
    disc(radius) - 4.0 * segment
}

/// Volume of a radius-`branch` z cylinder inside the upper half of a radius-`main` x cylinder.
fn half_cross_volume(main: f64, branch: f64) -> f64 {
    // With y = branch · sin θ the integrand is smooth over the whole interval.
    simpson(-FRAC_PI_2, FRAC_PI_2, |theta: f64| {
        let y = branch * theta.sin();
        2.0 * branch * branch * theta.cos().powi(2) * (main * main - y * y).sqrt()
    })
}

fn pipe_tee() -> f64 {
    let solid = |main: f64, branch: f64| {
        disc(main) * PIPE_LENGTH + disc(branch) * BRANCH_HEIGHT - half_cross_volume(main, branch)
    };
    solid(PIPE_OUTER_RADIUS, BRANCH_OUTER_RADIUS) - solid(PIPE_INNER_RADIUS, BRANCH_INNER_RADIUS)
}

/// Enclosure shelled open at the top; `corner` is the vertical-edge fillet radius (0 for none).
fn open_shell(corner: f64) -> f64 {
    let rounded_rectangle = |width: f64, depth: f64, radius: f64| width * depth - (4.0 - PI) * radius * radius;
    let [width, depth, height] = ENCLOSURE_MAX;
    let wall = WALL_THICKNESS;
    let inner_corner = (corner - wall).max(0.0);
    rounded_rectangle(width, depth, corner) * height
        - rounded_rectangle(width - 2.0 * wall, depth - 2.0 * wall, inner_corner) * (height - wall)
}

fn motor_bracket() -> f64 {
    let boss = disc(BRACKET_BOSS_RADIUS) * BRACKET_BOSS_LENGTH;
    let bore_in_material = disc(BRACKET_BORE_RADIUS) * (BRACKET_BOSS_CENTER[0] + BRACKET_BOSS_LENGTH);
    let leg_top = L_PROFILE[2][1];
    let hole = disc(BRACKET_HOLE_RADIUS) * leg_top;
    let well_beyond_hole = (disc(BRACKET_WELL_RADIUS) - disc(BRACKET_HOLE_RADIUS)) * (leg_top - BRACKET_WELL_BASE_Z);
    let bend = spandrel_area(BRACKET_BEND_FILLET) * L_DEPTH;
    let rims = 2.0 * fillet_ring(BRACKET_WELL_RADIUS, BRACKET_RIM_FILLET, true);
    let lip = chamfer_ring(BRACKET_BOSS_RADIUS, BRACKET_LIP_CHAMFER, false);
    l_extrusion() + boss - bore_in_material - 2.0 * (hole + well_beyond_hole) + bend - rims - lip
}

fn hex_nut() -> f64 {
    let hexagon = 3.0_f64.sqrt() / 2.0 * NUT_ACROSS_FLATS.powi(2);
    let rims = 2.0 * chamfer_ring(NUT_BORE_RADIUS, NUT_CHAMFER, true);
    (hexagon - disc(NUT_BORE_RADIUS)) * NUT_HEIGHT - rims
}

fn flange() -> f64 {
    let disc_part = disc(FLANGE_RADIUS) * FLANGE_THICKNESS;
    let hub_above_disc = disc(HUB_RADIUS) * (HUB_TOP_Z - FLANGE_THICKNESS);
    let bore = disc(FLANGE_BORE_RADIUS) * HUB_TOP_Z;
    let bolts = BOLT_COUNT as f64 * disc(BOLT_HOLE_RADIUS) * FLANGE_THICKNESS;
    let hub_root = fillet_ring(HUB_RADIUS, HUB_FILLET_RADIUS, true);
    let rim = fillet_ring(FLANGE_RADIUS, FLANGE_RIM_FILLET_RADIUS, false);
    disc_part + hub_above_disc - bore - bolts + hub_root - rim
}

/// ∮ u^power dv around a counter-clockwise loop: its area for power 1, twice its first moment
/// about the v axis for power 2.
fn contour_integral(profile: &PlanarLoop, power: i32) -> f64 {
    profile
        .spans()
        .map(|(from, segment)| match segment {
            Segment::Line { to } => {
                simpson(0.0, 1.0, |t| (from[0] + t * (to[0] - from[0])).powi(power) * (to[1] - from[1]))
            }
            Segment::Arc { via, to } => {
                let (center, radius, start, sweep) = sketch::arc_geometry(from, via, to);
                simpson(start, start + sweep, |angle: f64| {
                    (center[0] + radius * angle.cos()).powi(power) * radius * angle.cos()
                })
            }
        })
        .sum()
}

fn simpson(from: f64, to: f64, integrand: impl Fn(f64) -> f64) -> f64 {
    let step = (to - from) / SIMPSON_INTERVALS as f64;
    let weighted: f64 = (0..=SIMPSON_INTERVALS)
        .map(|index| {
            let weight = match index {
                0 => 1.0,
                last if last == SIMPSON_INTERVALS => 1.0,
                odd if odd % 2 == 1 => 4.0,
                _ => 2.0,
            };
            weight * integrand(from + step * index as f64)
        })
        .sum();
    weighted * step / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contour_integral_gives_the_l_area() {
        assert!((contour_integral(&sketch::l_profile(), 1) - 816.0).abs() < 1e-9);
    }

    #[test]
    fn revolved_rectangle_matches_a_tube() {
        let ring = PlanarLoop::polygon(&[[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0]]);
        let tube = TAU * contour_integral(&ring, 2) / 2.0;
        assert!((tube - PI * 3.0).abs() < 1e-9);
    }

    #[test]
    fn equal_cylinders_cross_in_a_steinmetz_solid() {
        assert!((2.0 * half_cross_volume(1.0, 1.0) - 16.0 / 3.0).abs() < 1e-9);
    }
}
