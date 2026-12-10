//! Times the default 4-view render (384 px tiles) of a ~20k-triangle assembly, PNG encode included.
//! Run with `cargo run --release -p cincel-render --example bench` (add `--features parallel` to
//! render views on a thread pool).

mod scene_kit;

use cincel_render::{RenderOptions, encode_png, render};
use std::error::Error;
use std::time::{Duration, Instant};

const WARMUP_RUNS: usize = 5;
const TIMED_RUNS: usize = 40;
/// About 20k triangles: two 512-segment cylinders and a 64 × 128 sphere.
const BENCH_DETAIL: scene_kit::Detail =
    scene_kit::Detail { cylinder_segments: 512, sphere_rings: 64, sphere_segments: 128 };

fn main() -> Result<(), Box<dyn Error>> {
    let scene = scene_kit::sample_scene(BENCH_DETAIL);
    let options = RenderOptions::default();
    let mut render_times = Vec::with_capacity(TIMED_RUNS);
    let mut encode_times = Vec::with_capacity(TIMED_RUNS);
    let mut png_size = 0;
    for run in 0..WARMUP_RUNS + TIMED_RUNS {
        let started = Instant::now();
        let image = render(&scene, &options)?;
        let rendered = Instant::now();
        let png = encode_png(&image)?;
        let encoded = Instant::now();
        png_size = png.len();
        if run >= WARMUP_RUNS {
            render_times.push(rendered - started);
            encode_times.push(encoded - rendered);
        }
    }
    let totals: Vec<Duration> = render_times.iter().zip(&encode_times).map(|(r, e)| *r + *e).collect();
    println!("scene: {} triangles, {} parts", scene_kit::triangle_count(&scene), scene.parts.len());
    println!("parallel feature: {}", cfg!(feature = "parallel"));
    report("render", render_times);
    report("encode_png", encode_times);
    report("total", totals);
    println!("png size: {png_size} bytes");
    Ok(())
}

fn report(name: &str, mut times: Vec<Duration>) {
    times.sort();
    let milliseconds = |duration: Duration| duration.as_secs_f64() * 1000.0;
    println!(
        "{name:>10}: min {:6.2} ms   median {:6.2} ms",
        milliseconds(times[0]),
        milliseconds(times[times.len() / 2])
    );
}
