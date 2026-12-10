//! Resolve pass: turns each pair of sample rows into one row of pixels. Samples are shaded row
//! by row (see `sample_row`), averaged 2×2 in linear light and encoded to sRGB; each pixel also
//! gets the part id and depth of the surface covering most of it. Only the pixels over the rows'
//! drawn spans are computed; the rest of the row is background.

mod palette;
mod sample_row;

pub(crate) use palette::Palette;

use crate::color::SrgbEncoder;
use crate::layout::TileTarget;
use crate::outline::Line;
use crate::raster::GBuffer;
use crate::span::union;
use crate::tile::SAMPLES_PER_AXIS;
use sample_row::SampleRow;
use std::ops::Range;

const SAMPLES_PER_PIXEL: usize = SAMPLES_PER_AXIS * SAMPLES_PER_AXIS;
const OPAQUE: u8 = 255;

/// A rasterized G-buffer with its outline marks and the columns each row draws on.
#[derive(Clone, Copy)]
pub(crate) struct Layer<'a> {
    pub gbuffer: &'a GBuffer,
    pub lines: &'a [Line],
    pub spans: &'a [Range<usize>],
}

/// `xray`, present while a part is highlighted, holds only the highlighted parts.
/// One output row of a tile: color, dominant part, its depth and outline strength per pixel.
struct PixelRow<'a> {
    rgba: &'a mut [u8],
    part_ids: &'a mut [u16],
    depth: &'a mut [f32],
    outlines: &'a mut [u8],
}

pub(crate) fn resolve(visible: Layer, xray: Option<Layer>, palette: &Palette, target: &mut TileTarget) {
    let encoder = SrgbEncoder::shared();
    let background_pixel = encode(encoder, palette.background);
    let samples_wide = visible.gbuffer.width;
    let rows = target
        .rgba
        .iter_mut()
        .zip(target.part_ids.iter_mut())
        .zip(target.depth.iter_mut())
        .zip(target.outlines.iter_mut())
        .map(|(((rgba, part_ids), depth), outlines)| PixelRow { rgba, part_ids, depth, outlines })
        .enumerate();
    // Pixel rows read their own two sample rows and write only themselves, so any order gives the
    // same bytes.
    let resolve_row = |sample_rows: &mut [SampleRow; SAMPLES_PER_AXIS], (pixel_y, mut row): (usize, PixelRow)| {
        let ys: [usize; SAMPLES_PER_AXIS] = std::array::from_fn(|offset| pixel_y * SAMPLES_PER_AXIS + offset);
        let pixels = drawn_pixels(&ys, visible, xray);
        let width = row.part_ids.len();
        fill_background(&mut row, 0..pixels.start, background_pixel);
        fill_background(&mut row, pixels.end..width, background_pixel);
        if pixels.is_empty() {
            return;
        }
        let samples = pixels.start * SAMPLES_PER_AXIS..pixels.end * SAMPLES_PER_AXIS;
        for (sample_row, y) in sample_rows.iter_mut().zip(ys) {
            sample_row.shade(visible, xray, palette, y, &samples);
        }
        downsample_row(sample_rows, visible, ys[0], pixels, encoder, &mut row);
    };
    let new_sample_rows = || [SampleRow::new(samples_wide), SampleRow::new(samples_wide)];
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        rows.collect::<Vec<_>>().into_par_iter().for_each_init(new_sample_rows, resolve_row);
    }
    #[cfg(not(feature = "parallel"))]
    {
        let mut sample_rows = new_sample_rows();
        rows.for_each(|row| resolve_row(&mut sample_rows, row));
    }
}

/// The pixels of a row whose samples (rows `ys`) can hold a surface or an outline in either layer.
fn drawn_pixels(ys: &[usize; SAMPLES_PER_AXIS], visible: Layer, xray: Option<Layer>) -> Range<usize> {
    let layers = std::iter::once(visible).chain(xray);
    let samples =
        layers.flat_map(|layer| ys.map(|y| layer.spans[y].clone())).fold(0..0, |all, span| union(&all, &span));
    if samples.is_empty() {
        return 0..0;
    }
    samples.start / SAMPLES_PER_AXIS..samples.end.div_ceil(SAMPLES_PER_AXIS)
}

fn fill_background(row: &mut PixelRow, pixels: Range<usize>, background_pixel: [u8; 4]) {
    for pixel in &mut row.rgba.as_chunks_mut::<4>().0[pixels.clone()] {
        pixel.copy_from_slice(&background_pixel);
    }
    row.part_ids[pixels.clone()].fill(0);
    row.depth[pixels.clone()].fill(f32::INFINITY);
    row.outlines[pixels].fill(0);
}

/// Averages the shaded samples of `pixels`; the sample rows hold only those pixels' samples.
fn downsample_row(
    sample_rows: &[SampleRow; SAMPLES_PER_AXIS],
    visible: Layer,
    first_y: usize,
    pixels: Range<usize>,
    encoder: SrgbEncoder,
    row: &mut PixelRow,
) {
    let [top, bottom] = sample_rows.each_ref().map(|row| row.colors.each_ref().map(Vec::as_slice));
    let gbuffer = visible.gbuffer;
    let first_pixel = pixels.start;
    for (pixel_x, pixel) in row.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate().take(pixels.end).skip(first_pixel) {
        let (left, right) =
            ((pixel_x - first_pixel) * SAMPLES_PER_AXIS, (pixel_x - first_pixel) * SAMPLES_PER_AXIS + 1);
        let mean = std::array::from_fn(|channel| {
            let sum = top[channel][left] + top[channel][right] + bottom[channel][left] + bottom[channel][right];
            sum / SAMPLES_PER_PIXEL as f32
        });
        pixel.copy_from_slice(&encode(encoder, mean));
        let top_left = first_y * gbuffer.width + pixel_x * SAMPLES_PER_AXIS;
        let samples = [top_left, top_left + 1, top_left + gbuffer.width, top_left + gbuffer.width + 1];
        (row.part_ids[pixel_x], row.depth[pixel_x]) = dominant_surface(gbuffer, &samples);
        row.outlines[pixel_x] = samples.iter().map(|&sample| visible.lines[sample].strength()).max().unwrap_or(0);
    }
}

fn encode(encoder: SrgbEncoder, linear: [f32; 3]) -> [u8; 4] {
    let [red, green, blue] = linear.map(|channel| encoder.encode(channel));
    [red, green, blue, OPAQUE]
}

/// The part covering most samples; ties go to the nearest surface, so background loses them.
fn dominant_surface(gbuffer: &GBuffer, samples: &[usize]) -> (u16, f32) {
    let surface = |sample: usize| (gbuffer.part_ids[sample], gbuffer.depth[sample]);
    let first_part = gbuffer.part_ids[samples[0]];
    if samples.iter().all(|&sample| gbuffer.part_ids[sample] == first_part) {
        let nearest = samples.iter().map(|&sample| gbuffer.depth[sample]).fold(f32::INFINITY, f32::min);
        return (first_part, nearest);
    }
    let coverage = |part: u16| samples.iter().filter(|&&sample| gbuffer.part_ids[sample] == part).count();
    let mut best = surface(samples[0]);
    let mut best_coverage = coverage(best.0);
    for &sample in &samples[1..] {
        let candidate = surface(sample);
        let candidate_coverage = coverage(candidate.0);
        let is_better =
            candidate_coverage > best_coverage || (candidate_coverage == best_coverage && candidate.1 < best.1);
        if is_better {
            (best, best_coverage) = (candidate, candidate_coverage);
        }
    }
    best
}
