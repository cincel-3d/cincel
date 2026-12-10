//! Small vector helpers for 3D positions and 2D texture coordinates.

pub(crate) type Vec3 = [f64; 3];
pub(crate) type Vec2 = [f64; 2];

pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub(crate) fn normalized(a: Vec3) -> Vec3 {
    let size = length(a).max(f64::MIN_POSITIVE);
    a.map(|component| component / size)
}

/// Twice the signed area of a 2D triangle; positive when counter-clockwise.
pub(crate) fn signed_area_2(a: Vec2, b: Vec2, c: Vec2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
}

/// The triangle laid flat in its own plane, counter-clockwise: first corner at the origin, second
/// on +x. Lengths and angles are those of the 3D triangle.
pub(crate) fn flattened(corners: [Vec3; 3]) -> [Vec2; 3] {
    let edge_01 = sub(corners[1], corners[0]);
    let edge_02 = sub(corners[2], corners[0]);
    let x_axis = normalized(edge_01);
    let x2 = dot(edge_02, x_axis);
    let y2 = length(cross(x_axis, edge_02));
    [[0.0, 0.0], [length(edge_01), 0.0], [x2, y2]]
}
