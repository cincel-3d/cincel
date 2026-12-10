//! Tiles the views into one image (2×2 for exactly four views, otherwise one row) and hands each
//! view disjoint mutable row slices of the image, so tiles render in place, even in parallel.

use crate::camera::Camera;
use crate::image::{RenderedImage, RenderedView};
use crate::style;

/// Gap between neighboring tiles, filled with a separator color (part id 0, infinite depth).
pub const TILE_GAP_PX: u32 = 2;
/// The classic front / side / top / iso sheet reads best as a square.
const QUAD_VIEW_COUNT: usize = 4;
const QUAD_COLUMNS: usize = 2;
const BYTES_PER_PIXEL: usize = 4;
const OPAQUE: u8 = 255;

/// The rows of one view tile inside the image; `rgba` rows hold 4 bytes per pixel.
pub(crate) struct TileTarget<'a> {
    pub size_px: usize,
    pub rgba: Vec<&'a mut [u8]>,
    pub part_ids: Vec<&'a mut [u16]>,
    pub depth: Vec<&'a mut [f32]>,
    pub outlines: Vec<&'a mut [u8]>,
}

#[derive(Clone, Copy)]
struct Grid {
    columns: usize,
    tile_px: usize,
}

impl Grid {
    fn new(view_count: usize, tile_px: usize) -> Self {
        let columns = if view_count == QUAD_VIEW_COUNT { QUAD_COLUMNS } else { view_count };
        Self { columns, tile_px }
    }

    /// Image pixels from one tile's start to the next one's.
    fn pitch(self) -> usize {
        self.tile_px + TILE_GAP_PX as usize
    }

    fn span(self, tiles: usize) -> usize {
        tiles * self.pitch() - TILE_GAP_PX as usize
    }
}

/// An image whose gaps are already painted and whose `views` describe every tile.
pub(crate) fn blank_image(cameras: &[Camera]) -> RenderedImage {
    let grid = Grid::new(cameras.len(), cameras[0].size_px as usize);
    let rows = cameras.len().div_ceil(grid.columns);
    let (width, height) = (grid.span(grid.columns), grid.span(rows));
    let pixels = width * height;
    let views = cameras
        .iter()
        .enumerate()
        .map(|(index, camera)| RenderedView {
            view: camera.view,
            origin_px: [index % grid.columns, index / grid.columns].map(|cell| (cell * grid.pitch()) as u32),
            size_px: camera.size_px,
            pixels_per_unit: camera.pixels_per_unit,
            center: camera.center,
        })
        .collect();
    // Zeroed memory comes untouched from the system, so the pages are first written by the tiles,
    // on their own threads; filling the whole image first cost as much as drawing a small view.
    let mut image = RenderedImage {
        width: width as u32,
        height: height as u32,
        rgba: vec![0; pixels * BYTES_PER_PIXEL],
        part_ids: vec![0; pixels],
        depth: vec![0.0; pixels],
        outlines: vec![0; pixels],
        views,
    };
    paint_gaps(&mut image, grid);
    image
}

/// Paints the separators between tiles (part id 0, infinite depth). Every tile pixel is written
/// by its tile, and the layouts used leave no cell empty, so nothing else needs a value.
fn paint_gaps(image: &mut RenderedImage, grid: Grid) {
    let [red, green, blue] = style::TILE_GAP;
    let gap_pixel = [red, green, blue, OPAQUE];
    let width = image.width as usize;
    let columns = image.views.len().min(grid.columns);
    let gap_columns: Vec<std::ops::Range<usize>> =
        (1..columns).map(|column| column * grid.pitch() - TILE_GAP_PX as usize..column * grid.pitch()).collect();
    for y in 0..image.height as usize {
        let is_gap_row = y % grid.pitch() >= grid.tile_px;
        let full_row = 0..width;
        let ranges = if is_gap_row { std::slice::from_ref(&full_row) } else { &gap_columns[..] };
        for range in ranges {
            let pixels = y * width + range.start..y * width + range.end;
            image.depth[pixels.clone()].fill(f32::INFINITY);
            let rgba = &mut image.rgba[pixels.start * BYTES_PER_PIXEL..pixels.end * BYTES_PER_PIXEL];
            rgba.as_chunks_mut::<BYTES_PER_PIXEL>().0.iter_mut().for_each(|pixel| *pixel = gap_pixel);
        }
    }
}

/// One target per view, in view order.
pub(crate) fn tile_targets(image: &mut RenderedImage) -> Vec<TileTarget<'_>> {
    let grid = Grid::new(image.views.len(), image.views[0].size_px as usize);
    let width = image.width as usize;
    let mut targets: Vec<TileTarget> = image
        .views
        .iter()
        .map(|_| TileTarget {
            size_px: grid.tile_px,
            rgba: Vec::new(),
            part_ids: Vec::new(),
            depth: Vec::new(),
            outlines: Vec::new(),
        })
        .collect();
    let rgba_rows = image.rgba.chunks_mut(width * BYTES_PER_PIXEL);
    let part_rows = image.part_ids.chunks_mut(width);
    let depth_rows = image.depth.chunks_mut(width);
    let outline_rows = image.outlines.chunks_mut(width);
    let rows = rgba_rows.zip(part_rows).zip(depth_rows).zip(outline_rows);
    for (y, (((rgba, part_ids), depth), outlines)) in rows.enumerate() {
        if y % grid.pitch() >= grid.tile_px {
            continue;
        }
        let first_tile = y / grid.pitch() * grid.columns;
        let tile_rows = split_row(rgba, grid, BYTES_PER_PIXEL)
            .zip(split_row(part_ids, grid, 1))
            .zip(split_row(depth, grid, 1))
            .zip(split_row(outlines, grid, 1));
        for (target, (((rgba, part_ids), depth), outlines)) in targets[first_tile..].iter_mut().zip(tile_rows) {
            target.rgba.push(rgba);
            target.part_ids.push(part_ids);
            target.depth.push(depth);
            target.outlines.push(outlines);
        }
    }
    targets
}

/// The per-tile segments of one image row, left to right, skipping the gaps.
fn split_row<T>(row: &mut [T], grid: Grid, channels: usize) -> impl Iterator<Item = &mut [T]> {
    row.chunks_mut(grid.pitch() * channels).map(move |chunk| &mut chunk[..grid.tile_px * channels])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::View;

    /// Every pixel must end up either written by its tile or painted as a gap.
    #[test]
    fn tiles_and_gaps_cover_the_whole_image() {
        const TILE_PX: u32 = 7;
        const TILE_PIXEL: [u8; 4] = [1, 2, 3, OPAQUE];
        for view_count in 1..=6 {
            let cameras: Vec<Camera> =
                (0..view_count).map(|_| Camera::new(View::Iso, [0.0; 3], 1.0, TILE_PX)).collect();
            let mut image = blank_image(&cameras);
            for target in tile_targets(&mut image) {
                for row in target.rgba {
                    row.as_chunks_mut::<BYTES_PER_PIXEL>().0.iter_mut().for_each(|pixel| *pixel = TILE_PIXEL);
                }
                target.part_ids.into_iter().for_each(|row| row.fill(1));
                target.depth.into_iter().for_each(|row| row.fill(1.0));
            }
            let [red, green, blue] = style::TILE_GAP;
            let gap_pixel = [red, green, blue, OPAQUE];
            for (index, pixel) in image.rgba.as_chunks::<BYTES_PER_PIXEL>().0.iter().enumerate() {
                let is_tile = *pixel == TILE_PIXEL && image.part_ids[index] == 1 && image.depth[index] == 1.0;
                let is_gap = *pixel == gap_pixel && image.part_ids[index] == 0 && image.depth[index] == f32::INFINITY;
                assert!(is_tile || is_gap, "{view_count} views: pixel {index} is neither tile nor gap");
            }
        }
    }
}
