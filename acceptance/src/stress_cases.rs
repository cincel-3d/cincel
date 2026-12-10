//! Named edge cases taken from Sculta's issue tracker, plus the 400-hole plate timing (issue #193).

use crate::boolean_policy::BooleanFn;
use crate::boolean_suite::{SuiteTally, check_against_volume};
use manifold_rust::linalg::Vec3;
use manifold_rust::manifold::Manifold;
use manifold_rust::types::OpType;
use std::f64::consts::TAU;
use std::time::{Duration, Instant};

fn unit_cube_at(x: f64, y: f64, z: f64) -> Manifold {
    Manifold::cube(Vec3::splat(1.0), false).translate(Vec3::new(x, y, z))
}

struct NamedCase {
    name: &'static str,
    first: Manifold,
    second: Manifold,
    operation: OpType,
    expected_volume: f64,
}

fn named_cases() -> Vec<NamedCase> {
    let case =
        |name, first, second, operation, expected_volume| NamedCase { name, first, second, operation, expected_volume };
    let thin_plate = Manifold::cube(Vec3::new(1000.0, 1000.0, 1.0), false);
    let tiny_cutter = Manifold::cube(Vec3::new(0.1, 0.1, 3.0), false).translate(Vec3::new(500.0, 500.0, -1.0));
    vec![
        case(
            "cubos que se tocan por una arista, unión",
            unit_cube_at(0.0, 0.0, 0.0),
            unit_cube_at(1.0, 1.0, 0.0),
            OpType::Add,
            2.0,
        ),
        case(
            "cubos que se tocan por un vértice, unión",
            unit_cube_at(0.0, 0.0, 0.0),
            unit_cube_at(1.0, 1.0, 1.0),
            OpType::Add,
            2.0,
        ),
        case(
            "cubos que comparten cara, unión",
            unit_cube_at(0.0, 0.0, 0.0),
            unit_cube_at(1.0, 0.0, 0.0),
            OpType::Add,
            2.0,
        ),
        case(
            "cubos que comparten cara, intersección vacía",
            unit_cube_at(0.0, 0.0, 0.0),
            unit_cube_at(1.0, 0.0, 0.0),
            OpType::Intersect,
            0.0,
        ),
        case(
            "cubos idénticos, resta vacía",
            unit_cube_at(0.0, 0.0, 0.0),
            unit_cube_at(0.0, 0.0, 0.0),
            OpType::Subtract,
            0.0,
        ),
        case("cubos idénticos, unión", unit_cube_at(0.0, 0.0, 0.0), unit_cube_at(0.0, 0.0, 0.0), OpType::Add, 1.0),
        case(
            "cubos separados, intersección vacía",
            unit_cube_at(0.0, 0.0, 0.0),
            unit_cube_at(3.0, 0.0, 0.0),
            OpType::Intersect,
            0.0,
        ),
        case("corte diminuto en placa 1e4 veces mayor", thin_plate, tiny_cutter, OpType::Subtract, 1.0e6 - 0.01),
    ]
}

pub fn run_named_cases(boolean: &BooleanFn) -> SuiteTally {
    let mut tally = SuiteTally::default();
    let started = Instant::now();
    for case in named_cases() {
        let result = boolean(&case.first, &case.second, case.operation);
        let reference = case.first.volume().max(case.second.volume());
        check_against_volume(&mut tally, case.name, &result, Some(case.expected_volume), reference);
    }
    tally.elapsed = started.elapsed();
    tally
}

const PLATE_SIZE: f64 = 200.0;
const PLATE_THICKNESS: f64 = 5.0;
const HOLES_PER_SIDE: usize = 20;
const HOLE_RADIUS: f64 = 3.0;
const HOLE_SEGMENTS: i32 = 32;

pub struct PlateTiming {
    pub batch: Duration,
    /// `None` when skipped: per-hole cuts cost minutes on the engines that rescan the whole mesh.
    pub one_by_one: Option<Duration>,
    pub tally: SuiteTally,
}

fn holed_plate_parts() -> (Manifold, Vec<Manifold>) {
    let plate = Manifold::cube(Vec3::new(PLATE_SIZE, PLATE_SIZE, PLATE_THICKNESS), false);
    let spacing = PLATE_SIZE / HOLES_PER_SIDE as f64;
    let mut holes = Vec::with_capacity(HOLES_PER_SIDE * HOLES_PER_SIDE);
    for row in 0..HOLES_PER_SIDE {
        for column in 0..HOLES_PER_SIDE {
            let center = Vec3::new((column as f64 + 0.5) * spacing, (row as f64 + 0.5) * spacing, -1.0);
            holes.push(
                Manifold::cylinder(PLATE_THICKNESS + 2.0, HOLE_RADIUS, HOLE_RADIUS, HOLE_SEGMENTS).translate(center),
            );
        }
    }
    (plate, holes)
}

fn expected_plate_volume() -> f64 {
    let segments = HOLE_SEGMENTS as f64;
    let polygon_area = 0.5 * segments * HOLE_RADIUS * HOLE_RADIUS * (TAU / segments).sin();
    let hole_count = (HOLES_PER_SIDE * HOLES_PER_SIDE) as f64;
    PLATE_SIZE * PLATE_SIZE * PLATE_THICKNESS - hole_count * polygon_area * PLATE_THICKNESS
}

pub fn run_holed_plate(boolean: &BooleanFn, include_one_by_one: bool) -> PlateTiming {
    let (plate, holes) = holed_plate_parts();
    let reference = plate.volume();
    let mut tally = SuiteTally::default();

    // Disjoint cutters compose into one solid for free, so the batch is a single subtraction.
    let started = Instant::now();
    let all_holes = Manifold::compose(&holes);
    let batch_result = boolean(&plate, &all_holes, OpType::Subtract);
    let batch = started.elapsed();
    tally.elapsed = batch;
    check_against_volume(
        &mut tally,
        "placa 400 agujeros (lote)",
        &batch_result,
        Some(expected_plate_volume()),
        reference,
    );

    if !include_one_by_one {
        return PlateTiming { batch, one_by_one: None, tally };
    }
    // Agents often cut one hole per statement; this path must stay fast too.
    let started = Instant::now();
    let mut sequential = plate;
    for hole in &holes {
        sequential = boolean(&sequential, hole, OpType::Subtract);
    }
    let one_by_one = Some(started.elapsed());
    check_against_volume(
        &mut tally,
        "placa 400 agujeros (uno a uno)",
        &sequential,
        Some(expected_plate_volume()),
        reference,
    );

    PlateTiming { batch, one_by_one, tally }
}
