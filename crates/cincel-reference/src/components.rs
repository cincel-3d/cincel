//! Connected regions of a mask (8-connected), with their pixel counts and bounding boxes.

use crate::mask::{Mask, PixelBox};

#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    pub pixels: usize,
    pub bounds: PixelBox,
    /// Label in the map returned by `label`, starting at 1.
    pub label: u32,
}

/// Labels every pixel with its component (0 = outside) and lists the components.
pub fn label(mask: &Mask) -> (Vec<u32>, Vec<Component>) {
    let mut labels = vec![0u32; mask.width * mask.height];
    let mut components = Vec::new();
    let mut stack = Vec::new();
    for start in 0..labels.len() {
        if labels[start] != 0 || !mask.pixels()[start] {
            continue;
        }
        let label = components.len() as u32 + 1;
        let (column, row) = (start % mask.width, start / mask.width);
        let mut component = Component {
            pixels: 0,
            bounds: PixelBox { left: column, top: row, right: column + 1, bottom: row + 1 },
            label,
        };
        labels[start] = label;
        stack.push(start);
        while let Some(index) = stack.pop() {
            let (column, row) = (index % mask.width, index / mask.width);
            component.pixels += 1;
            component.bounds =
                component.bounds.union(&PixelBox { left: column, top: row, right: column + 1, bottom: row + 1 });
            for (neighbour_column, neighbour_row) in neighbours(column, row) {
                if !mask.get_signed(neighbour_column, neighbour_row) {
                    continue;
                }
                let neighbour = neighbour_row as usize * mask.width + neighbour_column as usize;
                if labels[neighbour] == 0 {
                    labels[neighbour] = label;
                    stack.push(neighbour);
                }
            }
        }
        components.push(component);
    }
    (labels, components)
}

fn neighbours(column: usize, row: usize) -> impl Iterator<Item = (i64, i64)> {
    let (c, r) = (column as i64, row as i64);
    (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (c + dx, r + dy))).filter(move |&(x, y)| (x, y) != (c, r))
}

/// Keeps only components of at least `min_pixels`.
pub fn without_specks(mask: &Mask, min_pixels: usize) -> Mask {
    let (labels, components) = label(mask);
    let keep: Vec<bool> = components.iter().map(|component| component.pixels >= min_pixels).collect();
    Mask::from_fn(mask.width, mask.height, |column, row| {
        let label = labels[row * mask.width + column];
        label != 0 && keep[label as usize - 1]
    })
}
