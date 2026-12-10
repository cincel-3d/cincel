//! Prints the suite's results in Spanish: one compact line per case with a cell per kernel,
//! the totals per kernel, then the reason behind every result that is not a clean pass.

use super::cases::Case;
use super::judge::{Judgement, VolumeSource};
use super::kernel::Probe;
use super::runner::{CASE_TIME_LIMIT, CaseRun, Outcome};
use std::time::Duration;

const LABEL_WIDTH: usize = 30;
const CELL_WIDTH: usize = 30;
/// Longest reason printed per line; kernel messages can run to pages.
const REASON_CHARACTERS: usize = 220;

/// One kernel's runs, in the order of the case list.
pub struct KernelRuns {
    pub name: &'static str,
    pub runs: Vec<CaseRun>,
}

pub fn print(cases: &[Case], kernels: &[KernelRuns]) {
    let names: Vec<String> = kernels.iter().map(|kernel| format!("{:<CELL_WIDTH$}", kernel.name)).collect();
    println!("== B-rep: {} ==", kernels.iter().map(|kernel| kernel.name).collect::<Vec<_>>().join(" / "));
    println!("{:<LABEL_WIDTH$} │ {}", "caso", names.join(" │ "));
    for (index, case) in cases.iter().enumerate() {
        let cells: Vec<String> = kernels.iter().map(|kernel| cell(&kernel.runs[index])).collect();
        println!("{:<LABEL_WIDTH$} │ {}", case.label, cells.join(" │ "));
    }
    println!("leyenda: estado, tiempo de construcción, e = error relativo de volumen frente a la fórmula exacta");
    println!("         (~ = medido sobre la malla), k = comprobador propio, m = malla estanca y de volumen correcto;");
    println!("         ✓ pasa, ✗ falla, · no disponible. «mal» = construyó pero falla algún criterio.");
    for kernel in kernels {
        print_totals(kernel, cases.len());
    }
    for kernel in kernels {
        print_reasons(kernel);
    }
}

fn cell(run: &CaseRun) -> String {
    let time = run.elapsed.map(duration_text).unwrap_or_default();
    let text = match &run.outcome {
        Outcome::Unavailable(_) => "no disponible".to_owned(),
        Outcome::Refused(_) => format!("{:<8}{time:>8}", "rechazo"),
        Outcome::Error(_) => format!("{:<8}{time:>8}", "fallo"),
        Outcome::Panicked(_) => format!("{:<8}{time:>8}", "pánico"),
        Outcome::TimedOut => format!("agotado >{}s", CASE_TIME_LIMIT.as_secs()),
        Outcome::Built(judgement) => {
            let status = if judgement.problems().is_empty() { "ok" } else { "mal" };
            format!("{status:<8}{time:>8} {:>7} {}", error_text(judgement), marks(judgement))
        }
    };
    format!("{text:<CELL_WIDTH$}")
}

fn duration_text(duration: Duration) -> String {
    let seconds = duration.as_secs_f64();
    match seconds {
        _ if seconds < 0.01 => format!("{:.1}ms", seconds * 1e3),
        _ if seconds < 1.0 => format!("{:.0}ms", seconds * 1e3),
        _ => format!("{seconds:.1}s"),
    }
}

fn error_text(judgement: &Judgement) -> String {
    let Some(error) = judgement.analytic_error else {
        return "e —".to_owned();
    };
    let approximate = matches!(judgement.volume, Some((_, VolumeSource::Mesh)));
    let value = if error == 0.0 { "0".to_owned() } else { format!("{error:.0e}") };
    format!("e{}{value}", if approximate { "~" } else { "" })
}

fn marks(judgement: &Judgement) -> String {
    let check = match judgement.self_check {
        Probe::Done(()) => '✓',
        Probe::Failed(_) => '✗',
        Probe::Unavailable => '·',
    };
    let mesh = match &judgement.mesh {
        Probe::Done(mesh)
            if mesh.report.is_valid_solid()
                && mesh.gap_to_exact.is_none_or(|gap| gap <= super::judge::MESH_VOLUME_TOLERANCE) =>
        {
            '✓'
        }
        Probe::Done(_) | Probe::Failed(_) => '✗',
        Probe::Unavailable => '·',
    };
    format!("k{check} m{mesh}")
}

fn print_totals(kernel: &KernelRuns, case_count: usize) {
    let count = |wanted: fn(&Outcome) -> bool| kernel.runs.iter().filter(|run| wanted(&run.outcome)).count();
    let correct = count(|outcome| matches!(outcome, Outcome::Built(judgement) if judgement.problems().is_empty()));
    let flawed = count(|outcome| matches!(outcome, Outcome::Built(judgement) if !judgement.problems().is_empty()));
    let steps =
        count(|outcome| matches!(outcome, Outcome::Built(judgement) if matches!(judgement.step_file, Probe::Done(_))));
    let total_time: Duration = kernel.runs.iter().filter_map(|run| run.elapsed).sum();
    println!(
        "{:<13} correctos {correct:>2}/{case_count} | defectuosos {flawed} | rechazos {} | fallos {} | pánicos {} | agotados {} | no disponibles {} | STEP {steps} | tiempo {}",
        kernel.name,
        count(|outcome| matches!(outcome, Outcome::Refused(_))),
        count(|outcome| matches!(outcome, Outcome::Error(_))),
        count(|outcome| matches!(outcome, Outcome::Panicked(_))),
        count(|outcome| matches!(outcome, Outcome::TimedOut)),
        count(|outcome| matches!(outcome, Outcome::Unavailable(_))),
        duration_text(total_time),
    );
}

fn print_reasons(kernel: &KernelRuns) {
    for run in &kernel.runs {
        let reason = match &run.outcome {
            Outcome::Unavailable(reason) => format!("no disponible: {reason}"),
            Outcome::Refused(reason) => format!("rechazo: {reason}"),
            Outcome::Error(reason) => format!("fallo: {reason}"),
            Outcome::Panicked(reason) => format!("pánico: {reason}"),
            Outcome::TimedOut => format!("sin respuesta tras {} s", CASE_TIME_LIMIT.as_secs()),
            Outcome::Built(judgement) => match judgement.problems() {
                problems if problems.is_empty() => continue,
                problems => format!("mal: {}", problems.join("; ")),
            },
        };
        let one_line: String = reason.split_whitespace().collect::<Vec<_>>().join(" ");
        let shown: String = one_line.chars().take(REASON_CHARACTERS).collect();
        println!("    ↳ {} · {}: {shown}", kernel.name, run.case.label);
    }
}
