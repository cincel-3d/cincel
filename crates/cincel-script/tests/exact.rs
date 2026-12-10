//! End-to-end exact (B-rep) modeling: finishing by face name, sweeps and lofts through the script,
//! and STEP export of the result.

use cincel_kernel::Resolution;
use cincel_scene::Units;
use cincel_script::run_script;
use cincel_session::Session;

fn session() -> Session {
    Session::new(Units::Millimeter, Resolution::default())
}

#[test]
fn rounding_every_edge_of_a_cube_matches_the_closed_form() {
    let mut session = session();
    let report = run_script(&mut session, r#"part("cube", box(20, 20, 20, { name: "cube" }).fillet(2));"#).unwrap();
    // Core, face slabs, edge quarter-cylinders and corner octants of a cube rounded by r = 2.
    let (side, radius) = (16.0_f64, 2.0_f64);
    let pi = std::f64::consts::PI;
    let expected =
        side.powi(3) + 6.0 * side * side * radius + 3.0 * pi * radius * radius * side + 4.0 / 3.0 * pi * radius.powi(3);
    let volume: f64 = report.split("vol ").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    assert!((volume - expected).abs() < expected * 0.002, "{volume} vs {expected}\n{report}");
}

#[test]
fn a_selector_that_names_nothing_points_at_its_line_and_lists_names() {
    let mut session = session();
    let script = "const plate = box(40, 20, 4, { name: \"plate\" });\npart(\"plate\", plate.chamfer(1, \"lid.top\"));";
    let error = run_script(&mut session, script).unwrap_err().to_string();
    assert!(error.starts_with("L2"), "{error}");
    assert!(error.contains("plate.top"), "{error}");
}

#[test]
fn sweeps_and_lofts_export_as_named_step_products() {
    let mut session = session();
    let script = r#"
part("pipe", sweep({ radius: 3 }, { points: [[0, 0, 0], [40, 0, 0], [40, 30, 0]], bend: 8 }));
part("funnel", loft([{ z: 0, radius: 4 }, { z: 20, radius: 15 }], { name: "funnel" }).move(0, 50, 0));
"#;
    run_script(&mut session, script).unwrap();
    let step = session.step().unwrap();
    assert!(step.contains("'pipe'") && step.contains("'funnel'"), "products are named after the parts");
    assert!(step.contains("TOROIDAL_SURFACE"), "the bend stays an exact torus");
}
