//! Kernel-neutral planar profiles of the suite: closed loops of lines and circular arcs in a
//! sketch plane's (u, v) coordinates, which each kernel adapter turns into its own sketch type.

use super::spec;

/// One piece of a closed loop, running from the previous point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Line {
        to: [f64; 2],
    },
    /// A circular arc through `via` to `to`.
    Arc {
        via: [f64; 2],
        to: [f64; 2],
    },
}

/// A closed loop: the last segment ends at `start`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanarLoop {
    pub start: [f64; 2],
    pub segments: Vec<Segment>,
}

impl PlanarLoop {
    pub fn polygon(points: &[[f64; 2]]) -> Self {
        let segments = points[1..].iter().chain(&points[..1]).map(|&to| Segment::Line { to }).collect();
        Self { start: points[0], segments }
    }

    /// The segments with the point each one starts from.
    pub fn spans(&self) -> impl Iterator<Item = ([f64; 2], Segment)> + '_ {
        let starts = std::iter::once(self.start).chain(self.segments.iter().map(|segment| end_of(*segment)));
        starts.zip(self.segments.iter().copied())
    }
}

pub fn end_of(segment: Segment) -> [f64; 2] {
    match segment {
        Segment::Line { to } | Segment::Arc { to, .. } => to,
    }
}

/// Centre, radius, start angle and signed sweep of the circle through `from`, `via`, `to`.
pub fn arc_geometry(from: [f64; 2], via: [f64; 2], to: [f64; 2]) -> ([f64; 2], f64, f64, f64) {
    let [ax, ay] = from;
    let [bx, by] = via;
    let [cx, cy] = to;
    let determinant = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
    let center = [
        (a2 * (by - cy) + b2 * (cy - ay) + c2 * (ay - by)) / determinant,
        (a2 * (cx - bx) + b2 * (ax - cx) + c2 * (bx - ax)) / determinant,
    ];
    let angle = |p: [f64; 2]| (p[1] - center[1]).atan2(p[0] - center[0]);
    let radius = (ax - center[0]).hypot(ay - center[1]);
    let (start, end) = (angle(from), angle(to));
    // Three points turning counter-clockwise put `via` on the counter-clockwise arc.
    let sweep = if determinant > 0.0 { positive_turn(end - start) } else { -positive_turn(start - end) };
    (center, radius, start, sweep)
}

fn positive_turn(angle: f64) -> f64 {
    angle.rem_euclid(std::f64::consts::TAU)
}

/// The L of the extrude, mirror and bracket cases, in the xz plane (u = x, v = z).
pub fn l_profile() -> PlanarLoop {
    PlanarLoop::polygon(&spec::L_PROFILE)
}

/// Half the bowl's wall in the xz plane (u = x, v = z), counter-clockwise, one side on the axis.
pub fn bowl_profile() -> PlanarLoop {
    let [center_u, center_v] = spec::BOWL_ARC_CENTER;
    let on_circle = |radius: f64, angle: f64| [center_u + radius * angle.cos(), center_v + radius * angle.sin()];
    let foot_angle = (0.0 - center_v).atan2((spec::BOWL_OUTER_RADIUS.powi(2) - center_v.powi(2)).sqrt());
    let floor_angle = (spec::BOWL_FLOOR_Z - center_v)
        .atan2((spec::BOWL_INNER_RADIUS.powi(2) - (spec::BOWL_FLOOR_Z - center_v).powi(2)).sqrt());
    let outer = spec::BOWL_OUTER_RADIUS;
    let inner = spec::BOWL_INNER_RADIUS;
    PlanarLoop {
        start: [0.0, 0.0],
        segments: vec![
            Segment::Line { to: on_circle(outer, foot_angle) },
            Segment::Arc { via: on_circle(outer, foot_angle / 2.0), to: on_circle(outer, 0.0) },
            Segment::Line { to: on_circle(inner, 0.0) },
            Segment::Arc { via: on_circle(inner, floor_angle / 2.0), to: on_circle(inner, floor_angle) },
            Segment::Line { to: [0.0, spec::BOWL_FLOOR_Z] },
            Segment::Line { to: [0.0, 0.0] },
        ],
    }
}

/// The nut's hexagon in the xy plane, centred on the origin with a vertex on +u.
pub fn hexagon() -> PlanarLoop {
    let circumradius = spec::NUT_ACROSS_FLATS / 3.0_f64.sqrt();
    let corners: Vec<[f64; 2]> = (0..6)
        .map(|k| {
            let angle = f64::from(k) * std::f64::consts::FRAC_PI_3;
            [circumradius * angle.cos(), circumradius * angle.sin()]
        })
        .collect();
    PlanarLoop::polygon(&corners)
}

/// A centred square of half side `half`, counter-clockwise.
pub fn square(half: f64) -> PlanarLoop {
    PlanarLoop::polygon(&[[half, half], [-half, half], [-half, -half], [half, -half]])
}
