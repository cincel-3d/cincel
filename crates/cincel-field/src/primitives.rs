//! Signed distances of the primitives, negative inside (the forms published by Inigo Quilez).

pub type Point = [f64; 3];

pub fn length(vector: Point) -> f64 {
    vector.iter().map(|value| value * value).sum::<f64>().sqrt()
}

fn length2(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

pub fn sphere(point: Point, radius: f64) -> f64 {
    length(point) - radius
}

pub fn rounded_box(point: Point, half: Point, round: f64) -> f64 {
    let q = [0, 1, 2].map(|axis| point[axis].abs() - half[axis] + round);
    let outside = length(q.map(|value| value.max(0.0)));
    let inside = q[0].max(q[1]).max(q[2]).min(0.0);
    outside + inside - round
}

/// Not an exact distance, but a bound good enough to mesh: exact on the axes, close elsewhere.
pub fn ellipsoid(point: Point, radii: Point) -> f64 {
    let scaled = length([0, 1, 2].map(|axis| point[axis] / radii[axis]));
    let gradient = length([0, 1, 2].map(|axis| point[axis] / (radii[axis] * radii[axis])));
    if gradient == 0.0 {
        return -radii.iter().copied().fold(f64::INFINITY, f64::min);
    }
    scaled * (scaled - 1.0) / gradient
}

pub fn rounded_cylinder(point: Point, radius: f64, half_height: f64, round: f64) -> f64 {
    let radial = length2(point[0], point[1]) - radius + round;
    let axial = point[2].abs() - half_height + round;
    length2(radial.max(0.0), axial.max(0.0)) + radial.max(axial).min(0.0) - round
}

pub fn capped_cone(point: Point, half_height: f64, radius_bottom: f64, radius_top: f64) -> f64 {
    let q = [length2(point[0], point[1]), point[2]];
    let k1 = [radius_top, half_height];
    let k2 = [radius_top - radius_bottom, 2.0 * half_height];
    let cap_radius = if q[1] < 0.0 { radius_bottom } else { radius_top };
    let ca = [q[0] - q[0].min(cap_radius), q[1].abs() - half_height];
    let along = ((k1[0] - q[0]) * k2[0] + (k1[1] - q[1]) * k2[1]) / (k2[0] * k2[0] + k2[1] * k2[1]);
    let t = along.clamp(0.0, 1.0);
    let cb = [q[0] - k1[0] + k2[0] * t, q[1] - k1[1] + k2[1] * t];
    let sign = if cb[0] < 0.0 && ca[1] < 0.0 { -1.0 } else { 1.0 };
    let squared = (ca[0] * ca[0] + ca[1] * ca[1]).min(cb[0] * cb[0] + cb[1] * cb[1]);
    sign * squared.sqrt()
}

pub fn torus(point: Point, major: f64, minor: f64) -> f64 {
    length2(length2(point[0], point[1]) - major, point[2]) - minor
}

pub fn capsule(point: Point, from: Point, to: Point, radius: f64) -> f64 {
    let along = [0, 1, 2].map(|axis| to[axis] - from[axis]);
    let offset = [0, 1, 2].map(|axis| point[axis] - from[axis]);
    let span = along.iter().map(|value| value * value).sum::<f64>();
    let t = if span == 0.0 { 0.0 } else { (0..3).map(|axis| offset[axis] * along[axis]).sum::<f64>() / span };
    let t = t.clamp(0.0, 1.0);
    length([0, 1, 2].map(|axis| offset[axis] - along[axis] * t)) - radius
}

/// Polynomial smooth minimum: equals `min` once the two are `smooth` apart, and bulges by at most
/// `smooth / 4` where they meet.
pub fn smooth_min(first: f64, second: f64, smooth: f64) -> f64 {
    if smooth <= 0.0 {
        return first.min(second);
    }
    let h = (smooth - (first - second).abs()).max(0.0) / smooth;
    first.min(second) - h * h * smooth / 4.0
}

pub fn smooth_max(first: f64, second: f64, smooth: f64) -> f64 {
    -smooth_min(-first, -second, smooth)
}
