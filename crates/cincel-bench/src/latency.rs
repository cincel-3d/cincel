//! Speed goals: recomputing a typical one-number edit in under 10 ms, and a 512 px preview in
//! under 5 ms. Each figure is the median of repeated runs on a warm session.

use crate::corpus::{EDITS, TURRET, edited_to};
use cincel_kernel::Resolution;
use cincel_render::{RenderOptions, View, render};
use cincel_scene::Units;
use cincel_script::run_script;
use cincel_session::Session;
use std::time::{Duration, Instant};

const REPEATS: usize = 21;
const PREVIEW_PX: u32 = 512;

pub fn median(mut samples: Vec<Duration>) -> f64 {
    samples.sort();
    samples[samples.len() / 2].as_secs_f64() * 1000.0
}

fn session() -> Session {
    Session::new(Units::Millimeter, Resolution::default())
}

fn timed(work: impl FnOnce()) -> Duration {
    let started = Instant::now();
    work();
    started.elapsed()
}

/// First run of a medium model in a fresh session, in milliseconds (median).
pub fn first_run_ms() -> f64 {
    median(
        (0..REPEATS)
            .map(|_| {
                let mut fresh = session();
                timed(|| {
                    run_script(&mut fresh, TURRET).expect("corpus script runs");
                })
            })
            .collect(),
    )
}

/// Share the edited number moves on each repeat, so no repeat finds its geometry cached.
const EDIT_STEP: f64 = 0.01;

/// Per edit: the median time to re-run the script with the edited number, a new value each time.
pub fn edit_ms() -> Vec<(&'static str, f64)> {
    EDITS
        .iter()
        .map(|edit| {
            let mut warm = session();
            run_script(&mut warm, edit.script).expect("corpus script runs");
            let samples = (0..REPEATS)
                .map(|repeat| {
                    let source = edited_to(edit, edit.value * (1.0 + EDIT_STEP * (repeat + 1) as f64));
                    timed(|| {
                        run_script(&mut warm, &source).expect("corpus edit runs");
                    })
                })
                .collect();
            (edit.name, median(samples))
        })
        .collect()
}

/// A single 512 px isometric view of the turret, in milliseconds (median).
pub fn preview_ms() -> f64 {
    let mut warm = session();
    run_script(&mut warm, TURRET).expect("corpus script runs");
    let scene = warm.scene().expect("scene of a run session");
    let options = RenderOptions { views: vec![View::Iso], view_size_px: PREVIEW_PX, ..RenderOptions::default() };
    median(
        (0..REPEATS)
            .map(|_| {
                timed(|| {
                    render(&scene, &options).expect("preview renders");
                })
            })
            .collect(),
    )
}
