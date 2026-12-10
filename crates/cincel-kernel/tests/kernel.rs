//! Kernel behaviour an agent relies on: named faces survive booleans, batches are fast, contacts are honest.

use cincel_kernel::{
    Axis, BoxSpec, Contact, CylinderSpec, Resolution, Solid, contact_between, cut_many, fuse_many, translate,
};
use cincel_scene::Material;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

fn plate() -> Solid {
    BoxSpec { size: [200.0, 200.0, 5.0] }.build("plate").unwrap()
}

fn hole_at(x: f64, y: f64) -> Solid {
    let hole = CylinderSpec { radius_bottom: 3.0, radius_top: 3.0, height: 7.0, axis: Axis::Z }
        .build("hole", &Resolution::default())
        .unwrap();
    translate(&hole, [x, y, 0.0]).unwrap()
}

fn face_labels(solid: &Solid) -> BTreeSet<String> {
    solid.to_part("p", Material::default()).faces.into_iter().map(|group| group.label).collect()
}

#[test]
fn box_faces_are_named_by_side() {
    let labels = face_labels(&plate());
    let expected: BTreeSet<String> =
        ["left", "right", "front", "back", "bottom", "top"].iter().map(|role| format!("plate.{role}")).collect();
    assert_eq!(labels, expected);
}

#[test]
fn names_survive_a_cut() {
    let cut = cut_many(&plate(), &[hole_at(0.0, 0.0)]).unwrap();
    let labels = face_labels(&cut);
    assert!(labels.contains("plate.top"), "{labels:?}");
    assert!(labels.contains("hole.wall"), "{labels:?}");
    assert!(!labels.contains("hole.top"), "the hole's caps are outside the plate: {labels:?}");
}

#[test]
fn names_survive_the_robust_fallback() {
    // Boxes sharing part of a face: the exact engine leaves a phantom sheet, the policy reruns robustly.
    let first = BoxSpec { size: [1.0, 1.0, 1.0] }.build("a").unwrap();
    let second = translate(&BoxSpec { size: [1.0, 0.5, 0.5] }.build("b").unwrap(), [1.0, 0.0, 0.0]).unwrap();
    let union = fuse_many(&[first, second]).unwrap();
    assert!((union.facts().volume - 1.25).abs() < 1e-12);
    assert!(face_labels(&union).iter().any(|label| label.starts_with("b.")));
}

/// Debug builds are ~20× slower than release; the budget below is for release and scaled for debug.
fn budget(release: Duration) -> Duration {
    if cfg!(debug_assertions) { release * 30 } else { release }
}

#[test]
fn four_hundred_holes_in_one_batch_are_fast_and_exact() {
    let holes: Vec<Solid> =
        (0..400).map(|index| hole_at(-95.0 + 10.0 * (index % 20) as f64, -95.0 + 10.0 * (index / 20) as f64)).collect();
    let started = Instant::now();
    let result = cut_many(&plate(), &holes).unwrap();
    let elapsed = started.elapsed();
    let facts = result.facts();
    assert_eq!(facts.genus, 400);
    assert_eq!(facts.bodies, 1);
    assert!(elapsed < budget(Duration::from_millis(1500)), "took {elapsed:?}");
}

#[test]
fn contacts_distinguish_overlap_touch_and_gap() {
    let unit = || BoxSpec { size: [1.0, 1.0, 1.0] }.build("cube").unwrap();
    let base = unit();
    let overlapping = translate(&unit(), [0.5, 0.0, 0.0]).unwrap();
    let touching = translate(&unit(), [1.0, 0.0, 0.0]).unwrap();
    let apart = translate(&unit(), [3.0, 0.0, 0.0]).unwrap();
    assert!(
        matches!(contact_between(&base, &overlapping).unwrap(), Contact::Overlapping { shared_volume } if (shared_volume - 0.5).abs() < 1e-12)
    );
    assert_eq!(contact_between(&base, &touching).unwrap(), Contact::Touching);
    assert!(matches!(contact_between(&base, &apart).unwrap(), Contact::Separate { gap } if (gap - 2.0).abs() < 1e-12));
}

#[test]
fn invalid_sizes_are_rejected_with_the_parameter_name() {
    let error = BoxSpec { size: [1.0, -2.0, 1.0] }.build("bad").unwrap_err();
    assert!(error.to_string().contains("depth"), "{error}");
}
