//! Phase-0 acceptance run: measures the candidate geometry kernels before Cincel commits to them.

mod boolean_policy;
mod boolean_suite;
mod brep;
mod manifold_adapter;
mod mesh_check;
mod random;
mod stress_cases;

use boolean_policy::BooleanFn;
use boolean_suite::SuiteTally;
use manifold_rust::types::BooleanEngine;

fn print_tally(title: &str, tally: &SuiteTally) {
    println!(
        "{title:<44} ops {:>5} | fallos {:>3} (núcleo {}, malla {}, volumen {}, residuo {}) | peor deriva {:.1e} | {:.2?}",
        tally.operations,
        tally.failures(),
        tally.kernel_errors,
        tally.invalid_meshes,
        tally.volume_drifts,
        tally.slivers_instead_of_empty,
        tally.worst_relative_drift,
        tally.elapsed,
    );
    for failure in &tally.first_failures {
        println!("    ↳ {failure}");
    }
}

fn run_boolean_policy(name: &str, boolean: &BooleanFn, include_one_by_one: bool) {
    print_tally(
        &format!("{name}: cajas alineadas ({} pares × 3)", boolean_suite::PAIR_COUNT),
        &boolean_suite::run_axis_aligned(boolean),
    );
    print_tally(
        &format!("{name}: cajas rotadas ({} pares × 3)", boolean_suite::PAIR_COUNT),
        &boolean_suite::run_rotated(boolean),
    );
    print_tally(&format!("{name}: casos de issues de Sculta"), &stress_cases::run_named_cases(boolean));
    let plate = stress_cases::run_holed_plate(boolean, include_one_by_one);
    print_tally(&format!("{name}: placa de 400 agujeros"), &plate.tally);
    match plate.one_by_one {
        Some(one_by_one) => println!("    tiempo en lote {:.3?} | uno a uno {one_by_one:.3?}", plate.batch),
        None => println!("    tiempo en lote {:.3?} | uno a uno omitido (minutos)", plate.batch),
    }
}

/// Command-line argument that runs only the B-rep suite.
const BREP_ONLY: &str = "brep";

fn main() {
    let brep_only = std::env::args().nth(1).is_some_and(|argument| argument == BREP_ONLY);
    if !brep_only {
        run_manifold_suite();
    }
    brep::run();
}

fn run_manifold_suite() {
    println!("== manifold-rust 0.19.6: booleanos ==");
    run_boolean_policy("Exact", &boolean_policy::engine(BooleanEngine::Exact), true);
    run_boolean_policy("Auto", &boolean_policy::engine(BooleanEngine::Auto), false);
    run_boolean_policy("Robust", &boolean_policy::engine(BooleanEngine::Robust), false);
    run_boolean_policy("Exacto→Robusto", &boolean_policy::exact_then_robust, true);
}
