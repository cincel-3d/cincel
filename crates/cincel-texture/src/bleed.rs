//! Fills every texel no chart covers with the color of the nearest covered texel, so filtering
//! and mipmaps near chart edges blend paint with paint, never with an empty background.

use std::collections::VecDeque;

pub fn bleed(rgba: &mut [u8], covered: &[bool], side: usize) {
    let mut source: Vec<u32> = (0..covered.len() as u32).collect();
    let mut reached = covered.to_vec();
    let mut queue: VecDeque<usize> = (0..covered.len()).filter(|index| covered[*index]).collect();
    if queue.is_empty() {
        return;
    }
    while let Some(index) = queue.pop_front() {
        let (column, row) = (index % side, index / side);
        let neighbours = [
            (column > 0).then(|| index - 1),
            (column + 1 < side).then(|| index + 1),
            (row > 0).then(|| index - side),
            (row + 1 < side).then(|| index + side),
        ];
        for next in neighbours.into_iter().flatten() {
            if !reached[next] {
                reached[next] = true;
                source[next] = source[index];
                queue.push_back(next);
            }
        }
    }
    for index in 0..covered.len() {
        if !covered[index] {
            let from = source[index] as usize * 4;
            let color: [u8; 4] = rgba[from..from + 4].try_into().unwrap_or([0; 4]);
            rgba[index * 4..index * 4 + 4].copy_from_slice(&color);
        }
    }
}
