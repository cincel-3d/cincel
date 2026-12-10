//! Runs the stripped script in a sandboxed QuickJS context (no file, network or module access) with
//! time and memory limits, recording graph nodes through one host function.

use crate::error::{ErrorKind, ScriptError};
use crate::hosted::{HostedRun, LIBRARIES, PRELUDE, PRELUDE_FILE, Recording, SCRIPT_FILE};
use rquickjs::context::EvalOptions;
use rquickjs::{Context, Ctx, Exception, Function, Runtime, Value};
use std::cell::RefCell;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// Generous for modeling scripts (loops of thousands of calls), short enough to stop runaway loops.
const TIME_LIMIT: Duration = Duration::from_secs(10);
const MEMORY_LIMIT_BYTES: usize = 256 * 1024 * 1024;
const STACK_LIMIT_BYTES: usize = 1024 * 1024;

pub(crate) fn execute(run: &HostedRun) -> Result<(), ScriptError> {
    let runtime = Runtime::new().map_err(|error| internal(&error))?;
    runtime.set_memory_limit(MEMORY_LIMIT_BYTES);
    runtime.set_max_stack_size(STACK_LIMIT_BYTES);
    let started = Instant::now();
    runtime.set_interrupt_handler(Some(Box::new(move || started.elapsed() > TIME_LIMIT)));
    let context = Context::full(&runtime).map_err(|error| internal(&error))?;
    context.with(|ctx| {
        install_host(&ctx, run.recording()).map_err(|error| internal(&error))?;
        ctx.globals().set("__specJson", run.spec_json()).map_err(|error| internal(&error))?;
        install_library_loader(&ctx).map_err(|error| internal(&error))?;
        evaluate(&ctx, PRELUDE, PRELUDE_FILE).map_err(|error| exception_to_error(&ctx, error, run, started))?;
        evaluate(&ctx, run.javascript(), SCRIPT_FILE).map_err(|error| exception_to_error(&ctx, error, run, started))
    })
}

fn evaluate(ctx: &Ctx<'_>, source: &str, file: &str) -> rquickjs::Result<()> {
    let mut options = EvalOptions::default();
    options.filename = Some(file.to_string());
    ctx.eval_with_options::<(), _>(source, options)
}

/// `__loadLibrary(name)` evaluates a namespace's preludes once and returns the namespace.
fn install_library_loader<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<()> {
    let loaded: RefCell<HashSet<&'static str>> = RefCell::default();
    let loader = Function::new(ctx.clone(), move |ctx: Ctx<'js>, name: String| -> rquickjs::Result<Value<'js>> {
        let Some(&(library, sources)) = LIBRARIES.iter().find(|(library, _)| *library == name) else {
            return Err(Exception::throw_message(&ctx, &format!("no library `{name}`")));
        };
        if loaded.borrow_mut().insert(library) {
            for (source, file) in sources {
                evaluate(&ctx, source, file)?;
            }
        }
        ctx.eval(library)
    })?;
    ctx.globals().set("__loadLibrary", loader)
}

fn install_host<'js>(ctx: &Ctx<'js>, recording: Recording) -> rquickjs::Result<()> {
    let calls = recording.clone();
    let host = Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, json: String, javascript_line: u32| -> rquickjs::Result<u32> {
            calls.record(&json, javascript_line).map_err(|message| Exception::throw_message(&ctx, &message))
        },
    )?;
    let print = Function::new(ctx.clone(), move |text: String| recording.print(text))?;
    ctx.globals().set("__host", host)?;
    ctx.globals().set("__print", print)
}

fn exception_to_error(ctx: &Ctx<'_>, error: rquickjs::Error, run: &HostedRun, started: Instant) -> ScriptError {
    if started.elapsed() > TIME_LIMIT {
        return ScriptError::new(
            ErrorKind::Limit,
            format!("script ran longer than {} s (endless loop?)", TIME_LIMIT.as_secs()),
            None,
        );
    }
    if !matches!(error, rquickjs::Error::Exception) {
        return ScriptError::new(ErrorKind::Limit, error.to_string(), None);
    }
    let caught = ctx.catch();
    let Some(exception) = caught.as_exception() else {
        let text = caught
            .as_string()
            .and_then(|text| text.to_string().ok())
            .unwrap_or_else(|| "a non-error value was thrown".into());
        return ScriptError::new(ErrorKind::Runtime, text, None);
    };
    let message = exception.message().unwrap_or_default();
    let stack = exception.stack().unwrap_or_default();
    run.thrown(&message, first_script_line(&stack))
}

/// QuickJS frames look like `at name (script.ts:12:5)`; the first one in the script is the culprit.
fn first_script_line(stack: &str) -> Option<u32> {
    let marker = format!("{SCRIPT_FILE}:");
    let start = stack.find(&marker)? + marker.len();
    stack[start..].split(|character: char| !character.is_ascii_digit()).next()?.parse().ok()
}

fn internal(error: &rquickjs::Error) -> ScriptError {
    ScriptError::new(ErrorKind::Runtime, format!("script engine failure: {error}"), None)
}
