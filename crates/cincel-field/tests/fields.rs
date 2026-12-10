//! Distances against closed forms, bounds that never cut the solid, and the script's JSON shape.

use cincel_field::{Bounds, Field, Program};

fn parse(json: &str) -> Field {
    serde_json::from_str(json).unwrap()
}

#[test]
fn primitives_measure_true_distances_on_their_axes() {
    let cases = [
        (r#"{"kind":"sphere","radius":5}"#, [8.0, 0.0, 0.0], 3.0),
        (r#"{"kind":"box","size":[10,20,30],"round":0}"#, [0.0, 0.0, 20.0], 5.0),
        (r#"{"kind":"box","size":[10,20,30],"round":2}"#, [0.0, 0.0, -14.0], -1.0),
        (r#"{"kind":"ellipsoid","radii":[10,4,2]}"#, [12.0, 0.0, 0.0], 2.0),
        (r#"{"kind":"cylinder","radius":3,"height":10,"round":0}"#, [0.0, 7.0, 0.0], 4.0),
        (r#"{"kind":"cone","radiusBottom":4,"radiusTop":0,"height":10}"#, [0.0, 0.0, -8.0], 3.0),
        (r#"{"kind":"torus","major":10,"minor":2}"#, [10.0, 0.0, 0.0], -2.0),
        (r#"{"kind":"capsule","from":[0,0,0],"to":[0,0,10],"radius":1}"#, [0.0, 3.0, 5.0], 2.0),
    ];
    for (json, point, expected) in cases {
        let distance = Program::new(&parse(json)).distance(point);
        assert!((distance - expected).abs() < 1e-9, "{json} at {point:?}: {distance} vs {expected}");
    }
}

#[test]
fn transforms_follow_the_shape_conventions() {
    // A capsule along +X turned 90° about Z points along +Y, as `rotate(0, 0, 90)` turns shapes.
    let turned = parse(
        r#"{"kind":"rotate","degrees":[0,0,90],"input":{"kind":"capsule","from":[0,0,0],"to":[10,0,0],"radius":1}}"#,
    );
    let program = Program::new(&turned);
    assert!(program.distance([0.0, 10.0, 0.0]) < 0.0);
    assert!(program.distance([10.0, 0.0, 0.0]) > 5.0);
    let moved = parse(
        r#"{"kind":"scale","factor":2,"input":{"kind":"move","offset":[5,0,0],"input":{"kind":"sphere","radius":1}}}"#,
    );
    assert!(
        (Program::new(&moved).distance([10.0, 0.0, 0.0]) + 2.0).abs() < 1e-9,
        "scaling scales the offset and distance"
    );
}

#[test]
fn blends_are_smooth_and_carves_hollow() {
    let blend = parse(
        r#"{"kind":"union","smooth":4,"first":{"kind":"sphere","radius":5},"second":{"kind":"move","offset":[8,0,0],"input":{"kind":"sphere","radius":5}}}"#,
    );
    let hard = parse(
        r#"{"kind":"union","smooth":0,"first":{"kind":"sphere","radius":5},"second":{"kind":"move","offset":[8,0,0],"input":{"kind":"sphere","radius":5}}}"#,
    );
    let neck = [4.0, 4.5, 0.0];
    assert!(Program::new(&blend).distance(neck) < Program::new(&hard).distance(neck), "the blend fills the neck");
    let shell = parse(r#"{"kind":"shell","thickness":1,"input":{"kind":"sphere","radius":5}}"#);
    let program = Program::new(&shell);
    assert!(program.distance([0.0, 0.0, 0.0]) > 0.0 && program.distance([4.5, 0.0, 0.0]) < 0.0);
}

#[test]
fn bounds_hold_every_inside_point() {
    let field = parse(
        r#"{"kind":"noise","amplitude":1.5,"size":4,"seed":3,"input":{"kind":"symmetric","axis":"x","input":
        {"kind":"rotate","degrees":[30,20,10],"input":{"kind":"union","smooth":3,
        "first":{"kind":"move","offset":[6,0,0],"input":{"kind":"torus","major":6,"minor":2}},
        "second":{"kind":"round","radius":1,"input":{"kind":"cone","radiusBottom":3,"radiusTop":1,"height":12}}}}}}"#,
    );
    field.validate().unwrap();
    let program = Program::new(&field);
    let bounds = Bounds::of(&field);
    let probe = bounds.grown(6.0);
    let mut inside = 0;
    let steps = 40;
    for i in 0..=steps {
        for j in 0..=steps {
            for k in 0..=steps {
                let point = [i, j, k].map(|index| index as f64 / steps as f64);
                let point = [0, 1, 2].map(|axis| probe.min[axis] + point[axis] * probe.size()[axis]);
                if program.distance(point) < 0.0 {
                    inside += 1;
                    assert!(
                        (0..3).all(|axis| point[axis] >= bounds.min[axis] && point[axis] <= bounds.max[axis]),
                        "{point:?} outside {bounds:?}"
                    );
                }
            }
        }
    }
    assert!(inside > 100, "the probe saw the solid");
}

#[test]
fn out_of_range_parameters_are_named() {
    let error = parse(r#"{"kind":"box","size":[10,4,10],"round":3}"#).validate().unwrap_err();
    assert_eq!(error, "box round is 3; expected at most half the smallest side");
    let error = parse(
        r#"{"kind":"union","smooth":-1,"first":{"kind":"sphere","radius":1},"second":{"kind":"sphere","radius":1}}"#,
    )
    .validate()
    .unwrap_err();
    assert!(error.contains("blend smoothness"), "{error}");
}
