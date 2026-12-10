//! Turns each flattened chart so its bounding rectangle is as small as possible (the rectangle of
//! least area has one side on an edge of the convex hull), then moves it to start at the origin.

use crate::vector::Vec2;

/// A chart's points after turning, and the size of the rectangle that now holds them.
pub(crate) struct Oriented {
    pub corners: Vec<[Vec2; 3]>,
    pub size: Vec2,
}

pub(crate) fn orient(corners: &[[Vec2; 3]]) -> Oriented {
    let points: Vec<Vec2> = corners.iter().flatten().copied().collect();
    let hull = convex_hull(points);
    let mut best = (f64::MAX, 1.0, 0.0);
    for index in 0..hull.len() {
        let (a, b) = (hull[index], hull[(index + 1) % hull.len()]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        if length <= f64::MIN_POSITIVE {
            continue;
        }
        let (cosine, sine) = ((b[0] - a[0]) / length, (b[1] - a[1]) / length);
        let ([low_x, low_y], [high_x, high_y]) = bounds(hull.iter().map(|point| turn(*point, cosine, sine)));
        let area = (high_x - low_x) * (high_y - low_y);
        if area < best.0 {
            best = (area, cosine, sine);
        }
    }
    let (_, cosine, sine) = best;
    let turned: Vec<[Vec2; 3]> =
        corners.iter().map(|triangle| triangle.map(|point| turn(point, cosine, sine))).collect();
    let (low, high) = bounds(turned.iter().flatten().copied());
    let corners = turned.iter().map(|triangle| triangle.map(|[x, y]| [x - low[0], y - low[1]])).collect();
    Oriented { corners, size: [high[0] - low[0], high[1] - low[1]] }
}

/// Rotates by the angle whose cosine and sine are given, backwards: that edge becomes horizontal.
fn turn([x, y]: Vec2, cosine: f64, sine: f64) -> Vec2 {
    [x * cosine + y * sine, -x * sine + y * cosine]
}

fn bounds(points: impl Iterator<Item = Vec2>) -> (Vec2, Vec2) {
    points.fold(([f64::MAX; 2], [f64::MIN; 2]), |(low, high), [x, y]| {
        ([low[0].min(x), low[1].min(y)], [high[0].max(x), high[1].max(y)])
    })
}

/// Andrew's monotone chain, counter-clockwise, without repeated points.
fn convex_hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let mut hull: Vec<Vec2> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &Vec2>> =
            if pass == 0 { Box::new(points.iter()) } else { Box::new(points.iter().rev()) };
        for &point in ordered {
            while hull.len() >= start + 2
                && crate::vector::signed_area_2(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        hull.pop();
    }
    hull
}
