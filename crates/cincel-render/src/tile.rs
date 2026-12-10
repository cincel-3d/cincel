//! Renders each view tile in place: projection, visibility, outlines, resolve and overlays.
//! Tiles are independent, which is what lets the `parallel` feature render them concurrently.

use crate::camera::Camera;
use crate::layout::TileTarget;
use crate::options::Overlays;
use crate::outline::{self, Line};
use crate::overlay;
use crate::prepare::PreparedScene;
use crate::raster::{Band, GBuffer, ScreenVertex};
use crate::resolve::{Layer, Palette, resolve};
use crate::span::drawn_spans;
use cincel_scene::ShadedMesh;
use std::ops::Range;

/// Supersampling factor per axis: 2×2 ordered-grid samples per pixel.
pub(crate) const SAMPLES_PER_AXIS: usize = 2;

/// What every tile of one render shares.
struct RenderContext<'a> {
    scene: &'a PreparedScene<'a>,
    palette: Palette,
    overlays: &'a Overlays,
}

/// Working buffers reused from tile to tile and render to render.
#[derive(Default)]
struct Scratch {
    /// Projected vertices, one list per part.
    vertices: Vec<Vec<ScreenVertex>>,
    visible: GBuffer,
    visible_lines: Vec<Line>,
    visible_spans: Vec<Range<usize>>,
    /// Used only while a part is highlighted.
    highlighted: GBuffer,
    highlighted_lines: Vec<Line>,
    highlighted_spans: Vec<Range<usize>>,
}

pub(crate) fn render_tiles(scene: &PreparedScene, cameras: &[Camera], targets: Vec<TileTarget>, overlays: &Overlays) {
    let context = RenderContext { scene, palette: Palette::new(scene), overlays };
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        cameras.par_iter().zip(targets).for_each(|(camera, target)| {
            with_scratch(|scratch| render_tile(&context, camera, scratch, target));
        });
    }
    #[cfg(not(feature = "parallel"))]
    with_scratch(|scratch| {
        for (camera, target) in cameras.iter().zip(targets) {
            render_tile(&context, camera, scratch, target);
        }
    });
}

/// Buffers kept between renders: a fresh 1024² G-buffer costs more in first-touch page faults than
/// drawing into it. A pool rather than one per thread, because a thread waiting on nested parallel
/// work may start another tile meanwhile. Contents never leak: every pass resets what it reads.
static SCRATCH_POOL: std::sync::Mutex<Vec<Scratch>> = std::sync::Mutex::new(Vec::new());

fn with_scratch(work: impl FnOnce(&mut Scratch)) {
    let taken = SCRATCH_POOL.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop();
    let mut scratch = taken.unwrap_or_default();
    work(&mut scratch);
    SCRATCH_POOL.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(scratch);
}

fn render_tile(context: &RenderContext, camera: &Camera, scratch: &mut Scratch, mut target: TileTarget) {
    let scene = context.scene;
    let samples_wide = target.size_px * SAMPLES_PER_AXIS;
    rasterize(scene, camera, samples_wide, scratch);
    let units_per_sample = (1.0 / (camera.pixels_per_unit * SAMPLES_PER_AXIS as f64)) as f32;
    drawn_spans(&scratch.visible, &mut scratch.visible_spans);
    outline::detect(&scratch.visible, &scratch.visible_spans, scene, units_per_sample, &mut scratch.visible_lines);
    let visible = Layer { gbuffer: &scratch.visible, lines: &scratch.visible_lines, spans: &scratch.visible_spans };
    let xray = if scene.is_highlighting {
        drawn_spans(&scratch.highlighted, &mut scratch.highlighted_spans);
        let (gbuffer, spans) = (&scratch.highlighted, &scratch.highlighted_spans);
        outline::detect(gbuffer, spans, scene, units_per_sample, &mut scratch.highlighted_lines);
        Some(Layer { gbuffer, lines: &scratch.highlighted_lines, spans })
    } else {
        None
    };
    resolve(visible, xray, &context.palette, &mut target);
    overlay::draw(&mut target.rgba, camera, scene, context.overlays);
}

/// Rasterizes every part into the visible layer and, while a part is highlighted, the highlighted
/// parts alone into a second layer, so they can be shown through whatever hides them.
fn rasterize(scene: &PreparedScene, camera: &Camera, samples_wide: usize, scratch: &mut Scratch) {
    scratch.vertices.resize_with(scene.parts.len(), Vec::new);
    for (part, vertices) in scene.parts.iter().zip(&mut scratch.vertices) {
        project_vertices(camera, &part.mesh, vertices);
    }
    scratch.visible.resize(samples_wide, samples_wide);
    draw_layer(scene, &scratch.vertices, &mut scratch.visible, false);
    if scene.is_highlighting {
        scratch.highlighted.resize(samples_wide, samples_wide);
        draw_layer(scene, &scratch.vertices, &mut scratch.highlighted, true);
    }
}

/// Draws the parts (only the emphasized ones if `emphasized_only`) band by band; parts and their
/// triangles keep their order inside every band, so ties in depth resolve as in one pass.
fn draw_layer(scene: &PreparedScene, projected: &[Vec<ScreenVertex>], gbuffer: &mut GBuffer, emphasized_only: bool) {
    let draw_band = |band: &mut Band| {
        band.clear();
        for (index, part) in scene.parts.iter().enumerate() {
            if emphasized_only && !part.is_emphasized {
                continue;
            }
            // Validation caps the part count at u16::MAX, so index + 1 fits.
            band.draw_mesh(&projected[index], &part.mesh.triangles, index as u16 + 1);
        }
    };
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        let rows = gbuffer.height.div_ceil(rayon::current_num_threads() * BANDS_PER_THREAD).max(MIN_BAND_ROWS);
        gbuffer.bands(rows).par_iter_mut().for_each(draw_band);
    }
    #[cfg(not(feature = "parallel"))]
    gbuffer.bands(gbuffer.height).iter_mut().for_each(draw_band);
}

/// Several bands per thread even out uneven rows (a model rarely fills the frame evenly).
#[cfg(feature = "parallel")]
const BANDS_PER_THREAD: usize = 4;
/// Below this, per-band triangle scanning costs more than the parallelism saves.
#[cfg(feature = "parallel")]
const MIN_BAND_ROWS: usize = 16;

fn project_vertices(camera: &Camera, mesh: &ShadedMesh, vertices: &mut Vec<ScreenVertex>) {
    let samples_per_pixel = SAMPLES_PER_AXIS as f64;
    vertices.clear();
    vertices.extend(mesh.positions.iter().zip(&mesh.normals).map(|(&position, &normal)| {
        let [x, y, depth] = camera.project(position);
        ScreenVertex {
            x: x * samples_per_pixel,
            y: y * samples_per_pixel,
            depth: depth as f32,
            normal: camera.view_direction(normal),
        }
    }));
}
