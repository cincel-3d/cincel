//! Runs every case through one kernel, each on its own thread so a panic is caught and a hang
//! is cut off by a time limit instead of stalling the suite.

use super::cases::Case;
use super::export::OutputDirs;
use super::judge::{self, Judgement};
use super::kernel::{BrepKernel, Failure};
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// A case still running after this long is reported as timed out and left behind.
pub const CASE_TIME_LIMIT: Duration = Duration::from_secs(120);

/// Deep recursion in surface intersection needs more than the default 2 MiB thread stack.
const CASE_STACK_BYTES: usize = 256 * 1024 * 1024;

/// What one kernel did with one case.
pub enum Outcome {
    Unavailable(String),
    Refused(String),
    Error(String),
    Panicked(String),
    TimedOut,
    Built(Box<Judgement>),
}

pub struct CaseRun {
    pub case: Case,
    pub outcome: Outcome,
    /// Time spent in the kernel's build, refusals included; `None` when it never returned.
    pub elapsed: Option<Duration>,
}

pub fn run_kernel<K: BrepKernel>(kernel: K, cases: &[Case], output: &OutputDirs) -> Vec<CaseRun> {
    cases.iter().map(|&case| run_case(kernel, case, output.clone())).collect()
}

fn run_case<K: BrepKernel>(kernel: K, case: Case, output: OutputDirs) -> CaseRun {
    let (sender, receiver) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name(format!("{}-{}", kernel.name(), case.slug))
        .stack_size(CASE_STACK_BYTES)
        .spawn(move || {
            // The receiver is gone only after a timeout, when nobody wants the result.
            let _ = sender.send(build_and_judge(kernel, case, &output));
        });
    if let Err(error) = spawned {
        return CaseRun { case, outcome: Outcome::Error(format!("no se pudo lanzar el hilo: {error}")), elapsed: None };
    }
    receiver.recv_timeout(CASE_TIME_LIMIT).unwrap_or(CaseRun { case, outcome: Outcome::TimedOut, elapsed: None })
}

fn build_and_judge<K: BrepKernel>(kernel: K, case: Case, output: &OutputDirs) -> CaseRun {
    let started = Instant::now();
    let built = catch_unwind(AssertUnwindSafe(|| kernel.build(case.id)));
    let elapsed = Some(started.elapsed());
    let part = match built {
        Ok(Ok(part)) => part,
        Ok(Err(failure)) => {
            return CaseRun { case, outcome: failure_outcome(failure), elapsed };
        }
        Err(payload) => {
            return CaseRun { case, outcome: Outcome::Panicked(panic_text(payload.as_ref())), elapsed };
        }
    };
    let outcome = match catch_unwind(AssertUnwindSafe(|| kernel.evidence(&part))) {
        Ok(evidence) => Outcome::Built(Box::new(judge::judge(&case, evidence, output))),
        Err(payload) => Outcome::Panicked(format!("al medir: {}", panic_text(payload.as_ref()))),
    };
    CaseRun { case, outcome, elapsed }
}

fn failure_outcome(failure: Failure) -> Outcome {
    match failure {
        Failure::Unavailable(reason) => Outcome::Unavailable(reason),
        Failure::Refused(reason) => Outcome::Refused(reason),
        Failure::Error(reason) => Outcome::Error(reason),
    }
}

fn panic_text(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .unwrap_or_else(|| "pánico sin mensaje".to_owned())
}
