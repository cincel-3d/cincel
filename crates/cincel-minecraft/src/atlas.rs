//! Packs rectangles into a square power-of-two texture, tallest first on shelves: faces of
//! blocky models are few and similar in size, so shelves waste little.

const MIN_SIDE: u32 = 16;
pub const MAX_SIDE: u32 = 4096;

/// Where each rectangle (width, height) went, and the texture side; `None` past `MAX_SIDE`.
pub fn pack(sizes: &[(u32, u32)]) -> Option<(u32, Vec<(u32, u32)>)> {
    let area: u64 = sizes.iter().map(|(width, height)| u64::from(*width) * u64::from(*height)).sum();
    let widest = sizes.iter().map(|(width, height)| (*width).max(*height)).max().unwrap_or(1);
    let mut side = ((area as f64).sqrt().ceil() as u32).max(widest).next_power_of_two().max(MIN_SIDE);
    while side <= MAX_SIDE {
        if let Some(places) = shelves(sizes, side) {
            return Some((side, places));
        }
        side *= 2;
    }
    None
}

fn shelves(sizes: &[(u32, u32)], side: u32) -> Option<Vec<(u32, u32)>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(sizes[*index].1));
    let mut places = vec![(0, 0); sizes.len()];
    let (mut x, mut y, mut shelf_height) = (0, 0, 0);
    for index in order {
        let (width, height) = sizes[index];
        if x + width > side {
            (x, y, shelf_height) = (0, y + shelf_height, 0);
        }
        if width > side || y + height > side {
            return None;
        }
        places[index] = (x, y);
        x += width;
        shelf_height = shelf_height.max(height);
    }
    Some(places)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles_never_overlap_and_stay_inside() {
        let sizes = [(16, 16), (16, 4), (4, 16), (10, 10), (3, 7), (16, 16), (1, 1)];
        let (side, places) = pack(&sizes).unwrap();
        let rects: Vec<_> = sizes.iter().zip(&places).map(|((w, h), (x, y))| (*x, *y, x + w, y + h)).collect();
        for (index, a) in rects.iter().enumerate() {
            assert!(a.2 <= side && a.3 <= side);
            for b in &rects[index + 1..] {
                assert!(a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1, "{a:?} overlaps {b:?}");
            }
        }
    }
}
