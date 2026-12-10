//! End-to-end organic modeling: implicit fields blended and meshed, and subdivision smoothing that
//! stays inside its cage and keeps named creases.

use cincel_kernel::Resolution;
use cincel_scene::Units;
use cincel_script::run_script;
use cincel_session::Session;

fn session() -> Session {
    Session::new(Units::Millimeter, Resolution::default())
}

fn number_after(report: &str, key: &str) -> f64 {
    report.split(key).nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn a_blended_field_is_one_closed_body_named_surface() {
    let mut session = session();
    let script = r#"
const blob = field.sphere(6).blend(field.sphere(6).move(9, 0, 0), 4);
part("blob", blob.solid({ name: "blob" }));
expect("blob").bodies(1);
"#;
    let report = run_script(&mut session, script).unwrap();
    assert!(report.contains("checks 1/1 ok"), "{report}");
    let volume = number_after(&report, "vol ");
    // Two r = 6 spheres 9 apart overlap in a lens; the blend fills the neck around it.
    let pi = std::f64::consts::PI;
    let (radius, gap) = (6.0_f64, 9.0_f64);
    let lens = pi * (2.0 * radius - gap).powi(2) * (gap * gap + 4.0 * gap * radius) / (12.0 * gap);
    let union = 2.0 * 4.0 / 3.0 * pi * radius.powi(3) - lens;
    assert!(volume > union && volume < union * 1.1, "union {union:.0} plus a blended neck: {volume}");
    assert!(session.scene().unwrap().parts[0].faces.iter().all(|face| face.label == "blob.surface"));
}

#[test]
fn bad_field_parameters_point_at_their_line() {
    let mut session = session();
    let error = run_script(&mut session, "const a = 1;\npart(\"p\", field.box(10, 4, 10, { round: 3 }).solid());")
        .unwrap_err()
        .to_string();
    assert!(error.starts_with("L2") && error.contains("box round"), "{error}");
}

#[test]
fn smoothing_stays_inside_the_cage_and_keeps_a_named_crease() {
    let mut session = session();
    let script = r#"part("soap", box(30, 20, 12, { name: "soap" }).smooth({ sharp: "soap.top" }));"#;
    let report = run_script(&mut session, script).unwrap();
    let scene = session.scene().unwrap();
    let positions = &scene.parts[0].mesh.positions;
    let top = positions.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
    assert!((top - 6.0).abs() < 1e-6, "the creased top stays flat at z = 6: {top}\n{report}");
    assert!(positions.iter().all(|p| p[0].abs() <= 15.0 && p[1].abs() <= 10.0 && p[2] >= -6.0), "inside the cage");
    let labels: Vec<&str> = scene.parts[0].faces.iter().map(|face| face.label.as_str()).collect();
    assert!(labels.contains(&"soap.top") && labels.contains(&"soap.bottom"), "{labels:?}");
}
