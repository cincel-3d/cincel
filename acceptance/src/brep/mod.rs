//! B-rep kernel acceptance suite: the same fixed parts built by arris, monstertruck and
//! solidcore, each result judged by closed-form volume, the kernel's own checker and our
//! independent mesh validator, and exported to STEP and STL under `acceptance/out`.

mod analytic;
mod arris_kernel;
mod cases;
mod export;
mod judge;
mod kernel;
mod monstertruck_kernel;
mod report;
mod runner;
mod sketch;
mod solidcore_kernel;
mod spec;
mod weld;

use arris_kernel::Arris;
use export::OutputDirs;
use kernel::BrepKernel;
use monstertruck_kernel::Monstertruck;
use report::KernelRuns;
use solidcore_kernel::Solidcore;
use std::panic;
use std::path::{Path, PathBuf};

pub fn run() {
    let cases = cases::all();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out");
    // Panics are caught and reported per case; the default hook would also spray them on stderr.
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let kernels = vec![
        run_kernel(Arris, &cases, OutputDirs::primary(&root)),
        run_kernel(Monstertruck, &cases, OutputDirs::for_kernel(&root, Monstertruck.name())),
        run_kernel(Solidcore, &cases, OutputDirs::for_kernel(&root, Solidcore.name())),
    ];
    panic::set_hook(default_hook);
    report::print(&cases, &kernels);
    println!("archivos: {}", Path::new(&root).display());
}

fn run_kernel<K: BrepKernel>(kernel: K, cases: &[cases::Case], output: OutputDirs) -> KernelRuns {
    eprintln!("B-rep: ejecutando {} ({} casos)…", kernel.name(), cases.len());
    KernelRuns { name: kernel.name(), runs: runner::run_kernel(kernel, cases, &output) }
}
