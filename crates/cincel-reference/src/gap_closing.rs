//! Closes gaps in a drawing's lines before it is split into parts, the way line-art fill tools do:
//! where a stroke ends, it is extended straight ahead to the nearest ink (or the outside) within a
//! short reach. Sketchy art often leaves a line between two parts open; without this, a fill would
//! run through the opening into the neighbouring part.

use crate::mask::Mask;
use crate::thin::thinned;

/// How far back along a stroke its direction is read, in pixels: long enough to ignore the stair
/// steps of a thinned line, short enough to follow a curve near its end.
const DIRECTION_WALK_PX: usize = 8;
/// Shorter strokes (dots, specks) have no direction worth extending.
const MIN_STROKE_PX: usize = 3;
/// The ink a stroke is extended to must lie within this angle of straight ahead.
const MAX_TURN_DEGREES: f64 = 45.0;
/// Nearer targets are the stroke's own pixels around its end.
const MIN_REACH_PX: f64 = 2.0;

const NEIGHBOURS: [(i64, i64); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// `fills` with every open stroke end joined to the ink it points at, within `max_gap_px`.
pub fn close_gaps(silhouette: &Mask, fills: &Mask, max_gap_px: f64) -> Mask {
    let (width, height) = (fills.width, fills.height);
    let ink = Mask::from_fn(width, height, |column, row| silhouette.get(column, row) && !fills.get(column, row));
    let skeleton = thinned(&ink);
    let is_wall = |column: i64, row: i64| skeleton.get_signed(column, row) || !silhouette.get_signed(column, row);
    let mut closed = fills.clone();
    for end in stroke_ends(&skeleton) {
        let Some(direction) = direction_at(&skeleton, end) else { continue };
        if let Some(target) = wall_ahead(end, direction, max_gap_px, &is_wall) {
            erase_segment(&mut closed, end, target);
        }
    }
    closed
}

fn neighbours_on(skeleton: &Mask, [column, row]: [i64; 2]) -> impl Iterator<Item = [i64; 2]> + '_ {
    NEIGHBOURS.iter().map(move |(dx, dy)| [column + dx, row + dy]).filter(|[x, y]| skeleton.get_signed(*x, *y))
}

/// Skeleton pixels with exactly one skeleton neighbour.
fn stroke_ends(skeleton: &Mask) -> Vec<[i64; 2]> {
    let (width, height) = (skeleton.width as i64, skeleton.height as i64);
    (0..height)
        .flat_map(|row| (0..width).map(move |column| [column, row]))
        .filter(|&[column, row]| skeleton.get_signed(column, row))
        .filter(|&pixel| neighbours_on(skeleton, pixel).count() == 1)
        .collect()
}

/// Unit vector pointing out of the stroke at `end`, read over its last few pixels.
fn direction_at(skeleton: &Mask, end: [i64; 2]) -> Option<[f64; 2]> {
    let mut path = vec![end];
    while path.len() <= DIRECTION_WALK_PX {
        let current = *path.last()?;
        let Some(next) = neighbours_on(skeleton, current).find(|pixel| !path.contains(pixel)) else { break };
        path.push(next);
    }
    if path.len() < MIN_STROKE_PX {
        return None;
    }
    let back = path.last()?;
    let (dx, dy) = ((end[0] - back[0]) as f64, (end[1] - back[1]) as f64);
    let length = dx.hypot(dy);
    (length > 0.0).then(|| [dx / length, dy / length])
}

/// The nearest wall pixel within reach, roughly straight ahead of the stroke end.
fn wall_ahead(
    end: [i64; 2],
    direction: [f64; 2],
    max_gap_px: f64,
    is_wall: &impl Fn(i64, i64) -> bool,
) -> Option<[i64; 2]> {
    let reach = max_gap_px.ceil() as i64;
    let min_alignment = MAX_TURN_DEGREES.to_radians().cos();
    let mut best: Option<(f64, [i64; 2])> = None;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let distance = (dx as f64).hypot(dy as f64);
            let aligned = (dx as f64 * direction[0] + dy as f64 * direction[1]) / distance.max(f64::EPSILON);
            let candidate = [end[0] + dx, end[1] + dy];
            let is_better = best.is_none_or(|(nearest, _)| distance < nearest);
            if distance >= MIN_REACH_PX
                && distance <= max_gap_px
                && aligned >= min_alignment
                && is_better
                && is_wall(candidate[0], candidate[1])
            {
                best = Some((distance, candidate));
            }
        }
    }
    best.map(|(_, pixel)| pixel)
}

/// Removes paint along the segment, two pixels thick so a four-way fill cannot slip diagonally.
fn erase_segment(paint: &mut Mask, from: [i64; 2], to: [i64; 2]) {
    let steps = ((to[0] - from[0]).abs().max((to[1] - from[1]).abs()) * 2).max(1);
    for step in 0..=steps {
        let t = step as f64 / steps as f64;
        let column = (from[0] as f64 + (to[0] - from[0]) as f64 * t).round() as i64;
        let row = (from[1] as f64 + (to[1] - from[1]) as f64 * t).round() as i64;
        for (x, y) in [(column, row), (column + 1, row), (column, row + 1)] {
            if x >= 0 && y >= 0 && (x as usize) < paint.width && (y as usize) < paint.height {
                paint.set(x as usize, y as usize, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box split by a horizontal line that stops short of the right side.
    #[test]
    fn a_line_stopping_short_of_the_wall_is_extended_to_it() {
        let (width, height) = (40, 30);
        let silhouette = Mask::from_fn(width, height, |_, _| true);
        let fills = Mask::from_fn(width, height, |column, row| !(row == 15 && column < 33));
        let closed = close_gaps(&silhouette, &fills, 10.0);
        for column in 33..width {
            assert!(!closed.get(column, 15), "column {column} should be closed");
        }
        // A far gap stays open.
        let open = close_gaps(&silhouette, &fills, 4.0);
        assert!(open.get(38, 15));
    }
}
