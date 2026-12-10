//! Visibility pass: rasterizes triangles into a supersampled G-buffer holding, per sample, the
//! nearest depth, its part id and its view-space shading normal.

mod attributes;
mod clip;
mod edge;
mod span;
mod triangle;

/// Normals are stored as `i16` triples scaled by this factor: 1/32767 precision is far below what
/// shading or crease detection can show, at half the memory of `f32`.
pub(crate) const NORMAL_SCALE: f32 = 32767.0;

/// A mesh vertex projected into sample space (x right, y down, sample (i, j) covering
/// [i, i+1) × [j, j+1)), with depth and its view-space normal `[right, up, toward viewer]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScreenVertex {
    pub x: f64,
    pub y: f64,
    pub depth: f32,
    pub normal: [f32; 3],
}

pub(crate) struct GBuffer {
    pub width: usize,
    pub height: usize,
    /// `f32::INFINITY` where nothing was drawn.
    pub depth: Vec<f32>,
    /// 0 where nothing was drawn, otherwise part index + 1.
    pub part_ids: Vec<u16>,
    /// View-space normal components (right, up, toward viewer), one array per axis so the passes
    /// over them vectorize. Meaningful only where `part_ids` is nonzero.
    pub normals: [Vec<i16>; 3],
}

impl Default for GBuffer {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl GBuffer {
    pub fn new(width: usize, height: usize) -> Self {
        let mut gbuffer = Self { width, height, depth: Vec::new(), part_ids: Vec::new(), normals: Default::default() };
        gbuffer.reset(width, height);
        gbuffer
    }

    /// Clears to "nothing drawn" at the given size, reusing the existing allocations.
    pub fn reset(&mut self, width: usize, height: usize) {
        self.resize(width, height);
        self.bands(height).iter_mut().for_each(Band::clear);
    }

    /// Sets the size, reusing the existing allocations, but leaves stale contents: each band is
    /// cleared (see [`Band::clear`]) by the thread that then draws it.
    pub fn resize(&mut self, width: usize, height: usize) {
        let samples = width * height;
        (self.width, self.height) = (width, height);
        self.depth.resize(samples, f32::INFINITY);
        self.part_ids.resize(samples, 0);
        for axis in &mut self.normals {
            axis.resize(samples, 0);
        }
    }

    /// The buffer cut into bands of `rows_per_band` rows, each writable on its own thread.
    pub fn bands(&mut self, rows_per_band: usize) -> Vec<Band<'_>> {
        let (width, height) = (self.width, self.height);
        let samples = (width * rows_per_band.max(1)).max(1);
        let [normal_x, normal_y, normal_z] = &mut self.normals;
        self.depth
            .chunks_mut(samples)
            .zip(self.part_ids.chunks_mut(samples))
            .zip(normal_x.chunks_mut(samples).zip(normal_y.chunks_mut(samples)).zip(normal_z.chunks_mut(samples)))
            .enumerate()
            .map(|(index, ((depth, part_ids), ((x, y), z)))| Band {
                width,
                height,
                first_row: index * rows_per_band.max(1),
                depth,
                part_ids,
                normals: [x, y, z],
            })
            .collect()
    }
}

/// Rows `first_row..` of a G-buffer as plain slices. Every sample is written by the same
/// triangles in the same order whatever the banding, so the result is identical bit for bit.
pub(crate) struct Band<'a> {
    pub width: usize,
    /// Height of the whole buffer, for clipping.
    pub height: usize,
    pub first_row: usize,
    pub depth: &'a mut [f32],
    pub part_ids: &'a mut [u16],
    pub normals: [&'a mut [i16]; 3],
}

impl Band<'_> {
    /// Marks every sample of the band "nothing drawn". Normals are read only where a part id was
    /// written in this pass, so stale ones can stay; skipping them saves the largest buffer's writes.
    pub fn clear(&mut self) {
        self.depth.fill(f32::INFINITY);
        self.part_ids.fill(0);
    }

    pub fn rows(&self) -> std::ops::Range<usize> {
        self.first_row..self.first_row + self.depth.len() / self.width.max(1)
    }

    /// Draws the triangles that face the viewer (see `triangle::rasterize` on back faces).
    pub fn draw_mesh(&mut self, vertices: &[ScreenVertex], triangles: &[[u32; 3]], part_id: u16) {
        let rows = self.rows();
        for triangle in triangles {
            let corners = triangle.map(|index| &vertices[index as usize]);
            // Triangles wholly above or below the band cannot touch it.
            let (top, bottom) = corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(top, bottom), corner| {
                (top.min(corner.y), bottom.max(corner.y))
            });
            if bottom < rows.start as f64 - 1.0 || top > rows.end as f64 + 1.0 {
                continue;
            }
            if clip::is_inside_guard_band(corners) {
                triangle::rasterize(self, corners, part_id);
            } else {
                clip::clip_to_guard_band(corners, self.width, self.height, |clipped| {
                    triangle::rasterize(self, clipped, part_id);
                });
            }
        }
    }
}
