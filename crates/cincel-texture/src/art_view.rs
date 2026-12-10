//! One reference view prepared for painting: how model points land on its pixels, the drawing
//! with its background filled from the nearest drawn pixel (so a model a hair wider than the art
//! still samples paint, not paper), and, for each assigned part, the nearest pixel of that part.

use cincel_reference::part_compare::PartAssignment;
use cincel_reference::plane::image_axes;
use cincel_reference::sheet::Sheet;
use cincel_render::View;
use std::collections::{HashMap, VecDeque};

pub struct ArtView {
    /// Unit direction the view looks along.
    pub forward: [f64; 3],
    right: (usize, f64),
    up: (usize, f64),
    pixels_per_unit: f64,
    frame_center: [f64; 3],
    center_pixel: [f64; 2],
    pub width: usize,
    pub height: usize,
    /// The drawing, background replaced by the nearest drawn color.
    rgb: Vec<[u8; 3]>,
    /// For each pixel, the nearest pixel of each assigned part.
    nearest_of_part: HashMap<String, Vec<u32>>,
}

impl ArtView {
    pub fn new(sheet: &Sheet, view: View, assignments: &[PartAssignment]) -> Result<Self, String> {
        let reference = sheet.view(view)?;
        let (right, up) = image_axes(view).ok_or("perspective views cannot be painted from")?;
        let (width, height) = (reference.region.width(), reference.region.height());
        let drawing = reference.drawing_rgba(sheet);
        let colors: Vec<[u8; 3]> =
            drawing.as_chunks::<4>().0.iter().map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect();
        let nearest_drawn = nearest_inside(width, height, reference.mask.pixels());
        let rgb = nearest_drawn.iter().map(|&source| colors[source as usize]).collect();
        let nearest_of_part = assignments
            .iter()
            .filter(|assignment| assignment.mask.count() > 0)
            .map(|assignment| (assignment.part.clone(), nearest_inside(width, height, assignment.mask.pixels())))
            .collect();
        Ok(Self {
            forward: forward_of(view),
            right: (right.axis, right.sign()),
            up: (up.axis, up.sign()),
            pixels_per_unit: reference.pixels_per_unit,
            frame_center: sheet.frame_center(),
            center_pixel: [width as f64 / 2.0, height as f64 / 2.0],
            width,
            height,
            rgb,
            nearest_of_part,
        })
    }

    /// Where a model point lands, in pixels (column, row), possibly outside the image.
    pub fn pixel_of(&self, point: [f64; 3]) -> [f64; 2] {
        let across = (point[self.right.0] - self.frame_center[self.right.0]) * self.right.1;
        let upward = (point[self.up.0] - self.frame_center[self.up.0]) * self.up.1;
        [self.center_pixel[0] + across * self.pixels_per_unit, self.center_pixel[1] - upward * self.pixels_per_unit]
    }

    pub fn pixels_per_unit(&self) -> f64 {
        self.pixels_per_unit
    }

    /// Whether `part` was assigned pixels in this view.
    pub fn shows_part(&self, part: &str) -> bool {
        self.nearest_of_part.contains_key(part)
    }

    /// The drawing's color at a model point, kept inside `part`'s own pixels when it has any.
    pub fn color_at(&self, point: [f64; 3], part: &str) -> [u8; 3] {
        let [column, row] = self.pixel_of(point);
        let column = (column.floor().max(0.0) as usize).min(self.width - 1);
        let row = (row.floor().max(0.0) as usize).min(self.height - 1);
        let mut index = row * self.width + column;
        if let Some(nearest) = self.nearest_of_part.get(part) {
            index = nearest[index] as usize;
        }
        self.rgb[index]
    }
}

fn forward_of(view: View) -> [f64; 3] {
    match view {
        View::Front => [0.0, 1.0, 0.0],
        View::Back => [0.0, -1.0, 0.0],
        View::Left => [1.0, 0.0, 0.0],
        View::Right => [-1.0, 0.0, 0.0],
        View::Top => [0.0, 0.0, -1.0],
        View::Bottom | View::Iso => [0.0, 0.0, 1.0],
    }
}

/// For every pixel, the index of the nearest `true` pixel (breadth-first, 8-connected); a mask
/// with none maps every pixel to itself.
fn nearest_inside(width: usize, height: usize, inside: &[bool]) -> Vec<u32> {
    let mut nearest = vec![u32::MAX; width * height];
    let mut queue = VecDeque::new();
    for (index, is_inside) in inside.iter().enumerate() {
        if *is_inside {
            nearest[index] = index as u32;
            queue.push_back(index);
        }
    }
    if queue.is_empty() {
        return (0..(width * height) as u32).collect();
    }
    while let Some(index) = queue.pop_front() {
        let (column, row) = ((index % width) as i64, (index / width) as i64);
        for (dc, dr) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (next_column, next_row) = (column + dc, row + dr);
            if next_column < 0 || next_row < 0 || next_column >= width as i64 || next_row >= height as i64 {
                continue;
            }
            let next = next_row as usize * width + next_column as usize;
            if nearest[next] == u32::MAX {
                nearest[next] = nearest[index];
                queue.push_back(next);
            }
        }
    }
    nearest
}
