//! Random boolean cases: aligned boxes on a coarse grid (so faces often coincide, the classic
//! failure), boxes at random angles, and cylinders and spheres against boxes.

use crate::boolean_check::{Tally, check_pair};
use crate::random::Random;
use cincel_kernel::{Axis, BoxSpec, CylinderSpec, Resolution, Solid, SphereSpec, rotate_degrees, translate};

pub const PAIRS_PER_FAMILY: usize = 200;
const SEED: u64 = 0x00C1_9CE1;
/// Aligned boxes snap to this grid so coplanar and touching faces are common.
const GRID: f64 = 1.0;

pub struct Families {
    pub aligned: Tally,
    pub rotated: Tally,
    pub curved: Tally,
    pub touching: Tally,
}

pub fn run() -> Families {
    let mut random = Random::new(SEED);
    let resolution = Resolution::default();
    let mut families = Families {
        aligned: Tally::default(),
        rotated: Tally::default(),
        curved: Tally::default(),
        touching: Tally::default(),
    };
    for pair in 0..PAIRS_PER_FAMILY {
        let case = format!("pair {pair}");
        let (first, second) = (snapped_box(&mut random), snapped_box(&mut random));
        check_pair(&mut families.aligned, &format!("aligned {case}"), &first, &second);
        let (first, second) = (turned_box(&mut random), turned_box(&mut random));
        check_pair(&mut families.rotated, &format!("rotated {case}"), &first, &second);
        let (first, second) = (snapped_box(&mut random), curved(&mut random, &resolution));
        check_pair(&mut families.curved, &format!("curved {case}"), &first, &second);
        let (first, second) = touching_boxes(&mut random);
        check_pair(&mut families.touching, &format!("touching {case}"), &first, &second);
    }
    families
}

fn snap(value: f64) -> f64 {
    (value / GRID).round() * GRID
}

fn placed(solid: Solid, offset: [f64; 3]) -> Solid {
    translate(&solid, offset).expect("finite offsets")
}

fn snapped_box(random: &mut Random) -> Solid {
    let size = [0, 1, 2].map(|_| snap(random.range(1.0, 10.0)).max(GRID));
    let offset = [0, 1, 2].map(|_| snap(random.range(-5.0, 5.0)));
    placed(BoxSpec { size }.build("box").expect("positive size"), offset)
}

fn turned_box(random: &mut Random) -> Solid {
    let size = [0, 1, 2].map(|_| random.range(1.0, 10.0));
    let angles = [0, 1, 2].map(|_| random.range(0.0, 360.0));
    let offset = [0, 1, 2].map(|_| random.range(-4.0, 4.0));
    placed(rotate_degrees(&BoxSpec { size }.build("box").expect("positive size"), angles), offset)
}

fn curved(random: &mut Random, resolution: &Resolution) -> Solid {
    let offset = [0, 1, 2].map(|_| snap(random.range(-5.0, 5.0)));
    let solid = if random.range(0.0, 1.0) < 0.5 {
        let axis = [Axis::X, Axis::Y, Axis::Z][(random.next_u64() % 3) as usize];
        let spec = CylinderSpec {
            radius_bottom: snap(random.range(1.0, 5.0)).max(GRID),
            radius_top: snap(random.range(0.0, 5.0)),
            height: snap(random.range(1.0, 10.0)).max(GRID),
            axis,
        };
        spec.build("cylinder", resolution).expect("positive size")
    } else {
        SphereSpec { radius: random.range(1.0, 6.0) }.build("sphere", resolution).expect("positive radius")
    };
    placed(solid, offset)
}

/// Two boxes sharing a face, an edge or a corner exactly: results must not leave sheets behind.
fn touching_boxes(random: &mut Random) -> (Solid, Solid) {
    let first_size = [0, 1, 2].map(|_| snap(random.range(1.0, 8.0)).max(GRID));
    let second_size = [0, 1, 2].map(|_| snap(random.range(1.0, 8.0)).max(GRID));
    let shared_axes = 1 + (random.next_u64() % 3) as usize;
    let offset: [f64; 3] = std::array::from_fn(|axis| {
        if axis < shared_axes { (first_size[axis] + second_size[axis]) / 2.0 } else { snap(random.range(-2.0, 2.0)) }
    });
    (
        BoxSpec { size: first_size }.build("box").expect("positive"),
        placed(BoxSpec { size: second_size }.build("box").expect("positive"), offset),
    )
}
