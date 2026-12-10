//! Boolean robustness suite: random box pairs on a coarse grid (coplanar and touching cases on
//! purpose, the ones that broke Sculta in issue #190) plus rotated pairs checked by inclusion–exclusion.

use crate::boolean_policy::BooleanFn;
use crate::manifold_adapter::to_tri_mesh;
use crate::mesh_check::{MeshReport, inspect};
use crate::random::SplitMix64;
use manifold_rust::linalg::Vec3;
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error, OpType};
use std::time::{Duration, Instant};

pub const PAIR_COUNT: usize = 800;
const GRID_STEP: f64 = 0.25;
const GRID_CELLS: i64 = 8;
const SEED: u64 = 0xC1_2CE1;
/// Volumes are compared relative to the operands' volume; 1e-9 is far below Sculta's 1e-5 drift.
const RELATIVE_VOLUME_TOLERANCE: f64 = 1e-9;
const ROTATION_CHOICES_DEGREES: [f64; 6] = [0.0, 15.0, 30.0, 45.0, 90.0, 180.0];

#[derive(Default, Debug)]
pub struct SuiteTally {
    pub operations: usize,
    pub kernel_errors: usize,
    pub invalid_meshes: usize,
    pub volume_drifts: usize,
    pub slivers_instead_of_empty: usize,
    pub worst_relative_drift: f64,
    pub elapsed: Duration,
    pub first_failures: Vec<String>,
}

const FAILURES_KEPT: usize = 5;

impl SuiteTally {
    pub fn failures(&self) -> usize {
        self.kernel_errors + self.invalid_meshes + self.volume_drifts + self.slivers_instead_of_empty
    }

    fn note_failure(&mut self, description: String) {
        if self.first_failures.len() < FAILURES_KEPT {
            self.first_failures.push(description);
        }
    }
}

struct GridBox {
    min: [f64; 3],
    max: [f64; 3],
}

impl GridBox {
    fn random(generator: &mut SplitMix64) -> Self {
        let mut min = [0.0; 3];
        let mut max = [0.0; 3];
        for axis in 0..3 {
            let start = generator.int_in(0, GRID_CELLS - 1);
            let size = generator.int_in(1, GRID_CELLS - start);
            min[axis] = start as f64 * GRID_STEP;
            max[axis] = (start + size) as f64 * GRID_STEP;
        }
        Self { min, max }
    }

    fn volume(&self) -> f64 {
        (0..3).map(|axis| self.max[axis] - self.min[axis]).product()
    }

    fn overlap_volume(&self, other: &Self) -> f64 {
        (0..3)
            .map(|axis| (self.max[axis].min(other.max[axis]) - self.min[axis].max(other.min[axis])).max(0.0))
            .product()
    }

    fn to_solid(&self) -> Manifold {
        let size = Vec3::new(self.max[0] - self.min[0], self.max[1] - self.min[1], self.max[2] - self.min[2]);
        Manifold::cube(size, false).translate(Vec3::new(self.min[0], self.min[1], self.min[2]))
    }
}

pub fn expected_volume(operation: OpType, a: f64, b: f64, overlap: f64) -> f64 {
    match operation {
        OpType::Add => a + b - overlap,
        OpType::Subtract => a - overlap,
        OpType::Intersect => overlap,
    }
}

/// Checks one boolean result: always for mesh validity, and against `expected` volume when known.
pub fn check_against_volume(
    tally: &mut SuiteTally,
    label: &str,
    result: &Manifold,
    expected: Option<f64>,
    reference_volume: f64,
) -> Option<MeshReport> {
    tally.operations += 1;
    if result.status() != Error::NoError {
        tally.kernel_errors += 1;
        tally.note_failure(format!("{label}: kernel status {:?}", result.status()));
        return None;
    }
    let report = inspect(&to_tri_mesh(result));
    if !report.is_valid_solid() {
        tally.invalid_meshes += 1;
        tally.note_failure(format!("{label}: invalid mesh {report:?}"));
        return Some(report);
    }
    let Some(expected) = expected else {
        return Some(report);
    };
    let tolerance = RELATIVE_VOLUME_TOLERANCE * reference_volume.max(1.0);
    let drift = (report.volume - expected).abs();
    tally.worst_relative_drift = tally.worst_relative_drift.max(drift / reference_volume.max(1e-12));
    if expected.abs() <= tolerance && report.triangle_count > 0 {
        tally.slivers_instead_of_empty += 1;
        tally.note_failure(format!("{label}: expected empty, got {} triangles", report.triangle_count));
    } else if drift > tolerance {
        tally.volume_drifts += 1;
        tally.note_failure(format!("{label}: volume {} expected {expected}", report.volume));
    }
    Some(report)
}

pub fn run_axis_aligned(boolean: &BooleanFn) -> SuiteTally {
    let mut generator = SplitMix64::new(SEED);
    let mut tally = SuiteTally::default();
    let started = Instant::now();
    for pair in 0..PAIR_COUNT {
        let first = GridBox::random(&mut generator);
        let second = GridBox::random(&mut generator);
        let (first_solid, second_solid) = (first.to_solid(), second.to_solid());
        let overlap = first.overlap_volume(&second);
        let reference = first.volume().max(second.volume());
        for operation in [OpType::Add, OpType::Subtract, OpType::Intersect] {
            let result = boolean(&first_solid, &second_solid, operation);
            let expected = expected_volume(operation, first.volume(), second.volume(), overlap);
            let label = format!("pair {pair} {operation:?}");
            check_against_volume(&mut tally, &label, &result, Some(expected), reference);
        }
    }
    tally.elapsed = started.elapsed();
    tally
}

/// Rotated pairs have no closed-form overlap, so the three results must agree with each other:
/// vol(A∪B) + vol(A∩B) = vol(A) + vol(B) and vol(A−B) = vol(A) − vol(A∩B).
pub fn run_rotated(boolean: &BooleanFn) -> SuiteTally {
    let mut generator = SplitMix64::new(SEED ^ 0xF00D);
    let mut tally = SuiteTally::default();
    let started = Instant::now();
    for pair in 0..PAIR_COUNT {
        let first = GridBox::random(&mut generator);
        let second = GridBox::random(&mut generator);
        let mut angles = [0.0; 3];
        for angle in &mut angles {
            let choice = generator.int_in(0, ROTATION_CHOICES_DEGREES.len() as i64) as usize;
            *angle = ROTATION_CHOICES_DEGREES.get(choice).copied().unwrap_or(generator.int_in(1, 359) as f64);
        }
        let first_solid = first.to_solid();
        let second_solid = second.to_solid().rotate(angles[0], angles[1], angles[2]);
        let reference = first.volume().max(second.volume());

        let intersection = boolean(&first_solid, &second_solid, OpType::Intersect);
        let label = format!("rotated pair {pair} {angles:?}");
        let Some(overlap_report) =
            check_against_volume(&mut tally, &format!("{label} Intersect"), &intersection, None, reference)
        else {
            continue;
        };
        let overlap = overlap_report.volume;
        for operation in [OpType::Add, OpType::Subtract] {
            let result = boolean(&first_solid, &second_solid, operation);
            let expected = expected_volume(operation, first.volume(), second.volume(), overlap);
            check_against_volume(&mut tally, &format!("{label} {operation:?}"), &result, Some(expected), reference);
        }
    }
    tally.elapsed = started.elapsed();
    tally
}
