//! Outline pass: finds silhouettes, part boundaries, depth steps and creases in the G-buffer and
//! marks the samples on both sides of each, which the 2×2 resolve turns into antialiased lines
//! one pixel wide, centered on the true edge. Each test runs as a branch-free loop over whole
//! rows so the compiler vectorizes it.

use crate::prepare::PreparedScene;
use crate::raster::GBuffer;
use std::ops::Range;

/// Outline strength of one sample; the stronger of two marks wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[repr(transparent)]
pub(crate) struct Line(u8);

impl Line {
    pub const NONE: Self = Self(0);
    /// Edge between parts faded out by a highlight.
    pub const FAINT: Self = Self(1);
    pub const STRONG: Self = Self(2);
    /// Number of distinct strengths, for tables indexed by `strength`.
    pub const LEVELS: usize = 3;

    pub fn strength(self) -> u8 {
        self.0
    }
}

/// cos²(30°): normals of one part more than 30° apart meet at a crease.
const CREASE_COSINE_SQUARED: f32 = 0.75;
/// A depth step must exceed this many sample widths (in scene units) to count as an edge.
const DEPTH_STEP_FLOOR_IN_SAMPLES: f32 = 1.0;
/// ...plus this fraction of the gentler neighboring slope, so curved surfaces seen at grazing
/// angles, whose slope changes quickly but continuously, are not mistaken for steps.
const DEPTH_STEP_SLOPE_TOLERANCE: f32 = 1.0;

/// One G-buffer row, or a sub-range of one.
#[derive(Clone, Copy)]
struct Row<'a> {
    parts: &'a [u16],
    normals: [&'a [i16]; 3],
    depth: &'a [f32],
}

impl<'a> Row<'a> {
    /// Columns `columns` of row `y`.
    fn new(gbuffer: &'a GBuffer, y: usize, columns: &Range<usize>) -> Self {
        let range = y * gbuffer.width + columns.start..y * gbuffer.width + columns.end;
        Self {
            parts: &gbuffer.part_ids[range.clone()],
            normals: gbuffer.normals.each_ref().map(|axis| &axis[range.clone()]),
            depth: &gbuffer.depth[range],
        }
    }

    fn slice(self, range: std::ops::Range<usize>) -> Self {
        Self {
            parts: &self.parts[range.clone()],
            normals: self.normals.map(|axis| &axis[range.clone()]),
            depth: &self.depth[range],
        }
    }
}

struct Detector<'a> {
    gbuffer: &'a GBuffer,
    /// Whether outlines touching each part id (0 = background) are drawn at full strength;
    /// `None` when nothing is highlighted, so every outline is strong.
    emphasis: Option<Vec<bool>>,
    depth_step_floor: f32,
}

/// Overwrites `lines` with one mark per sample. `spans` are the rows' drawn columns (see
/// `span::drawn_spans`); no mark falls outside them. `units_per_sample` is the scene length one
/// sample spans.
pub(crate) fn detect(
    gbuffer: &GBuffer,
    spans: &[Range<usize>],
    scene: &PreparedScene,
    units_per_sample: f32,
    lines: &mut Vec<Line>,
) {
    let part_count = scene.parts.len() as u16;
    let detector = Detector {
        gbuffer,
        emphasis: scene.is_highlighting.then(|| (0..=part_count).map(|id| scene.is_emphasized(id)).collect()),
        depth_step_floor: DEPTH_STEP_FLOOR_IN_SAMPLES * units_per_sample,
    };
    let (width, height) = (gbuffer.width, gbuffer.height);
    debug_assert_eq!(spans.len(), height, "one span per G-buffer row");
    lines.clear();
    lines.resize(width * height, Line::NONE);
    if width == 0 {
        return;
    }
    let mark = |marks: &mut Vec<Line>, (y, row_lines): (usize, &mut [Line])| {
        let columns = &spans[y];
        if !columns.is_empty() {
            detector.mark_row(y, columns, &mut row_lines[columns.clone()], marks);
        }
    };
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        lines.par_chunks_mut(width).enumerate().for_each_init(|| vec![Line::NONE; width], mark);
    }
    #[cfg(not(feature = "parallel"))]
    {
        let mut marks = vec![Line::NONE; width];
        lines.chunks_mut(width).enumerate().for_each(|row| mark(&mut marks, row));
    }
}

impl Detector<'_> {
    /// Gathers every mark that lands on `columns` of row `y` (`this_lines`): its horizontal pairs,
    /// its pairs with the rows above and below and, if it holds any part, its depth steps. Rows
    /// only write themselves, so they can be marked in any order or in parallel.
    fn mark_row(&self, y: usize, columns: &Range<usize>, this_lines: &mut [Line], marks: &mut [Line]) {
        let (width, height) = (columns.len(), self.gbuffer.height);
        let row = Row::new(self.gbuffer, y, columns);
        let marks = &mut marks[..width];
        if width > 1 {
            let marks = &mut marks[..width - 1];
            self.mark_boundaries(row.slice(0..width - 1), row.slice(1..width), marks);
            raise(&mut this_lines[..width - 1], marks);
            raise(&mut this_lines[1..], marks);
        }
        if y > 0 {
            self.mark_boundaries(Row::new(self.gbuffer, y - 1, columns), row, marks);
            raise(this_lines, marks);
        }
        if y + 1 < height {
            self.mark_boundaries(row, Row::new(self.gbuffer, y + 1, columns), marks);
            raise(this_lines, marks);
        }
        // Folds instead of `any` so the scan vectorizes.
        if row.parts.iter().fold(0, |any, &part| any | part) == 0 {
            return;
        }
        if width > 2 {
            let marks = &mut marks[..width - 2];
            self.mark_steps(row.slice(0..width - 2), row.slice(1..width - 1), row.slice(2..width), marks);
            raise(&mut this_lines[1..width - 1], marks);
        }
        if y > 0 && y + 1 < height {
            let (above, below) = (Row::new(self.gbuffer, y - 1, columns), Row::new(self.gbuffer, y + 1, columns));
            self.mark_steps(above, row, below, marks);
            raise(this_lines, marks);
        }
    }

    /// `marks[i]`: whether samples `first[i]` and `second[i]` lie on different parts (or one on
    /// background) or on the same part across a crease.
    fn mark_boundaries(&self, first: Row, second: Row, marks: &mut [Line]) {
        let count = marks.len();
        let (first_parts, second_parts) = (&first.parts[..count], &second.parts[..count]);
        let [first_x, first_y, first_z] = first.normals.map(|axis| &axis[..count]);
        let [second_x, second_y, second_z] = second.normals.map(|axis| &axis[..count]);
        for index in 0..count {
            let first_normal = [first_x[index], first_y[index], first_z[index]];
            let second_normal = [second_x[index], second_y[index], second_z[index]];
            let is_other_part = first_parts[index] != second_parts[index];
            let is_crease = (first_parts[index] != 0) & is_crease(first_normal, second_normal);
            marks[index] = if is_other_part | is_crease { Line::STRONG } else { Line::NONE };
        }
        self.soften(marks, first_parts, second_parts);
    }

    /// `marks[i]`: whether depth along before → center → after jumps. Orthographic depth is
    /// linear across a plane, so a jump in slope marks where one surface of a part overlaps
    /// another.
    fn mark_steps(&self, before: Row, center: Row, after: Row, marks: &mut [Line]) {
        let count = marks.len();
        let parts = [before.parts, center.parts, after.parts].map(|parts| &parts[..count]);
        let depths = [before.depth, center.depth, after.depth].map(|depth| &depth[..count]);
        for index in 0..count {
            let part = parts[1][index];
            let is_one_part = (part != 0) & (parts[0][index] == part) & (parts[2][index] == part);
            let slope_before = depths[1][index] - depths[0][index];
            let slope_after = depths[2][index] - depths[1][index];
            let gentler_slope = slope_before.abs().min(slope_after.abs());
            let tolerance = self.depth_step_floor + DEPTH_STEP_SLOPE_TOLERANCE * gentler_slope;
            let is_step = is_one_part & ((slope_after - slope_before).abs() > tolerance);
            marks[index] = if is_step { Line::STRONG } else { Line::NONE };
        }
        self.soften(marks, parts[1], parts[1]);
    }

    /// While a part is highlighted, outlines touching only faded parts become faint.
    fn soften(&self, marks: &mut [Line], first_parts: &[u16], second_parts: &[u16]) {
        let Some(emphasis) = &self.emphasis else {
            return;
        };
        for ((mark, &first), &second) in marks.iter_mut().zip(first_parts).zip(second_parts) {
            let is_emphasized = emphasis[usize::from(first)] || emphasis[usize::from(second)];
            if *mark != Line::NONE && !is_emphasized {
                *mark = Line::FAINT;
            }
        }
    }
}

fn raise(lines: &mut [Line], marks: &[Line]) {
    for (line, mark) in lines.iter_mut().zip(marks) {
        *line = Line(line.0.max(mark.0));
    }
}

fn is_crease(first: [i16; 3], second: [i16; 3]) -> bool {
    let is_identical = first == second;
    let [first, second] = [first, second].map(|normal| normal.map(f32::from));
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cosine_scaled = dot(first, second);
    let is_sharp = cosine_scaled * cosine_scaled < CREASE_COSINE_SQUARED * dot(first, first) * dot(second, second);
    // Identical normals never form a crease, even degenerate zero ones.
    !is_identical & ((cosine_scaled <= 0.0) | is_sharp)
}
