//! Each operation's exact volume against its closed form, and the face names it leaves behind.

use cincel_brep::{BrepShape, CylinderAxis, Outline, PathSpec, Section, StepPart, StepUnit, Workshop};
use std::f64::consts::{FRAC_PI_4, PI, TAU};

const TOLERANCE: f64 = 1e-6;

fn assert_volume(workshop: &Workshop, shape: &BrepShape, expected: f64) {
    let volume = workshop.volume(shape).unwrap();
    assert!((volume - expected).abs() <= TOLERANCE * expected.max(1.0), "volume {volume}, expected {expected}");
}

fn has_label(shape: &BrepShape, label: &str) -> bool {
    shape.label_texts().iter().any(|text| text == label)
}

/// Cross-section a fillet of `radius` removes from a right-angled edge.
fn spandrel(radius: f64) -> f64 {
    (1.0 - FRAC_PI_4) * radius * radius
}

#[test]
fn primitives_match_their_formulas_and_names() {
    let mut workshop = Workshop::default();
    let cuboid = workshop.cuboid("crate", [20.0, 30.0, 10.0]).unwrap();
    assert_volume(&workshop, &cuboid, 6000.0);
    for role in ["left", "right", "front", "back", "bottom", "top"] {
        assert!(has_label(&cuboid, &format!("crate.{role}")), "{role}: {:?}", cuboid.label_texts());
    }
    let drum = workshop.cylinder("drum", 4.0, 4.0, 12.0, CylinderAxis::X).unwrap();
    assert_volume(&workshop, &drum, PI * 16.0 * 12.0);
    assert!(has_label(&drum, "drum.wall"));
    let cone = workshop.cylinder("cone", 4.0, 2.0, 6.0, CylinderAxis::Z).unwrap();
    assert_volume(&workshop, &cone, PI * 6.0 / 3.0 * (16.0 + 8.0 + 4.0));
    assert_eq!(cone.label_texts(), ["cone.bottom", "cone.top", "cone.wall"]);
    let ball = workshop.sphere("ball", 5.0).unwrap();
    assert_volume(&workshop, &ball, 4.0 / 3.0 * PI * 125.0);
    let l_shape = [[0.0, 0.0], [60.0, 0.0], [60.0, 8.0], [8.0, 8.0], [8.0, 50.0], [0.0, 50.0]];
    let bracket = workshop.extrusion("bracket", &l_shape, &[], 40.0).unwrap();
    assert_volume(&workshop, &bracket, 816.0 * 40.0);
}

#[test]
fn a_hole_wall_keeps_the_tool_name_and_the_top_rounds_by_name() {
    let mut workshop = Workshop::default();
    let plate = workshop.cuboid("plate", [40.0, 30.0, 10.0]).unwrap();
    let tool = workshop.cylinder("hole", 4.0, 4.0, 12.0, CylinderAxis::Z).unwrap();
    let drilled = workshop.cut(&plate, &[tool]).unwrap();
    assert_volume(&workshop, &drilled, 12000.0 - PI * 16.0 * 10.0);
    assert!(has_label(&drilled, "hole.wall"), "{:?}", drilled.label_texts());
    // The plate's four top edges, not the hole's rim: edges between plate.top and plate's sides.
    let rounded = workshop.filleted(&drilled, "plate.top & plate", 2.0).unwrap();
    let mitred_length = 2.0 * (40.0 + 30.0) - 8.0 * 2.0 * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    assert_volume(&workshop, &rounded, 12000.0 - PI * 16.0 * 10.0 - spandrel(2.0) * mitred_length);
    assert!(has_label(&rounded, "plate.fillet"), "{:?}", rounded.label_texts());
}

#[test]
fn chamfer_and_shell_follow_their_selectors() {
    let mut workshop = Workshop::default();
    let cube = workshop.cuboid("cube", [20.0; 3]).unwrap();
    let cut = workshop.chamfered(&cube, "cube.top & cube.right", 2.0).unwrap();
    assert_volume(&workshop, &cut, 8000.0 - 2.0 * 20.0);
    let enclosure = workshop.cuboid("case", [40.0, 30.0, 20.0]).unwrap();
    let open = workshop.shelled(&enclosure, Some("case.top"), 2.0, false).unwrap();
    assert_volume(&workshop, &open, 40.0 * 30.0 * 20.0 - 36.0 * 26.0 * 18.0);
    assert!(has_label(&open, "case.bottom_inner"), "{:?}", open.label_texts());
    let missing = workshop.filleted(&cube, "lid.top", 1.0).unwrap_err().to_string();
    assert!(missing.contains("cube.top"), "{missing}");
}

#[test]
fn sweeps_and_lofts_match_pappus_and_the_frustum() {
    let mut workshop = Workshop::default();
    let disc = Outline::Circle { center: [0.0, 0.0], radius: 2.0 };
    let straight = PathSpec::Points { points: vec![[0.0; 3], [0.0, 0.0, 30.0]], bend: 0.0 };
    let rod = workshop.swept("rod", &disc, &straight).unwrap();
    assert_volume(&workshop, &rod, PI * 4.0 * 30.0);
    // An L path with a 10 mm bend: two runs of 30 − 10 and a quarter circle of radius 10.
    let elbow = PathSpec::Points { points: vec![[0.0; 3], [30.0, 0.0, 0.0], [30.0, 30.0, 0.0]], bend: 10.0 };
    let pipe = workshop.swept("pipe", &disc, &elbow).unwrap();
    assert_volume(&workshop, &pipe, PI * 4.0 * (2.0 * 20.0 + 10.0 * PI / 2.0));
    assert!(has_label(&pipe, "pipe.side") && has_label(&pipe, "pipe.start"));
    let thread = PathSpec::Helix { radius: 5.0, pitch: 4.0, turns: 2.0 };
    let wire = Outline::Circle { center: [0.0, 0.0], radius: 1.0 };
    let spring = workshop.swept("spring", &wire, &thread).unwrap();
    assert_volume(&workshop, &spring, 2.0 * TAU * 5.0 * PI);
    let curve = PathSpec::Smooth { points: vec![[0.0; 3], [20.0, 10.0, 5.0], [40.0, 0.0, 10.0], [60.0, -10.0, 5.0]] };
    let cable = workshop.swept("cable", &disc, &curve).unwrap();
    assert!(workshop.volume(&cable).unwrap() > PI * 4.0 * 60.0);
    let square = |half: f64| Outline::Polygon(vec![[-half, -half], [half, -half], [half, half], [-half, half]]);
    let sections = [Section { z: 0.0, outline: square(2.0) }, Section { z: 3.0, outline: square(1.0) }];
    let frustum = workshop.lofted("tower", &sections, false).unwrap();
    assert_volume(&workshop, &frustum, 3.0 / 3.0 * (16.0 + 4.0 + 8.0));
    assert!(has_label(&frustum, "tower.top"));
}

#[test]
fn motions_mesh_and_step_keep_names() {
    let mut workshop = Workshop::default();
    let lid = workshop.cuboid("lid", [10.0, 10.0, 2.0]).unwrap();
    let turned = workshop.rotated(&lid, [0.0, 0.0, 45.0], [5.0, 0.0, 0.0]).unwrap();
    let moved = workshop.translated(&turned, [0.0, 0.0, 10.0]).unwrap();
    let doubled = workshop.scaled(&moved, [2.0, 2.0, 2.0]).unwrap();
    assert_volume(&workshop, &doubled, 1600.0);
    assert!(workshop.scaled(&moved, [2.0, 1.0, 1.0]).is_err());
    let mesh = workshop.tessellate(&doubled, 0.01).unwrap();
    assert_eq!(mesh.triangle_groups.len(), mesh.triangles.len());
    assert!(mesh.groups.iter().any(|group| group.role == "top" && !group.smooth));
    let step = workshop
        .step(&[StepPart { name: "lid", shape: &doubled, color: [0.8, 0.2, 0.1] }], StepUnit::Millimetre)
        .unwrap();
    assert!(step.contains("'lid'"), "no product name in the STEP file");
}
