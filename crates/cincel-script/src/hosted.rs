//! One script run whatever JavaScript engine executes it: QuickJS in native builds, the host's own
//! engine in the browser build. Cincel strips the types, the engine runs the prelude and the
//! script and hands each call to `Recording`, then `finish` evaluates the declared parts.

use crate::bridge::Recorder;
use crate::error::{ErrorKind, ScriptError};
use crate::strip::{Stripped, strip_types};
use crate::suggest::suggestion_for;
use cincel_scene::Spec;
use cincel_session::Session;
use std::cell::RefCell;
use std::rc::Rc;

/// The script API in JavaScript; it reads the globals `__host`, `__print`, `__specJson` and
/// `__loadLibrary`, and finds each call's line in stack frames named `script.ts`.
pub const PRELUDE: &str = include_str!("prelude.js");
pub const PRELUDE_FILE: &str = "prelude.js";
/// File name the script must run under, so the prelude can find its lines in stack traces.
pub const SCRIPT_FILE: &str = crate::strip::SCRIPT_FILE;
/// Namespaces loaded on first use (see the end of prelude.js): parsing them costs more than most
/// scripts' own run, and most scripts use neither. Each is (name, [(source, file)]); after its
/// sources run, the namespace is the global of the same name.
pub const LIBRARIES: &[(&str, &[(&str, &str)])] = &[
    ("field", &[(include_str!("prelude_field.js"), "prelude_field.js")]),
    (
        "lib",
        &[
            (include_str!("prelude_lib_hardware.js"), "prelude_lib_hardware.js"),
            (include_str!("prelude_lib_props.js"), "prelude_lib_props.js"),
        ],
    ),
];
const MAX_PRINTED_LINES: usize = 50;

/// The calls a run records; cheap to clone into an engine's host functions.
#[derive(Clone)]
pub struct Recording {
    recorder: Rc<RefCell<Recorder>>,
}

impl Recording {
    /// Records one call made on `javascript_line` (0 when unknown); returns the new shape's handle.
    pub fn record(&self, json: &str, javascript_line: u32) -> Result<u32, String> {
        let line = (javascript_line > 0).then_some(javascript_line);
        self.recorder.borrow_mut().record(json, line)
    }

    pub fn print(&self, text: String) {
        let mut recorder = self.recorder.borrow_mut();
        if recorder.printed.len() < MAX_PRINTED_LINES {
            recorder.printed.push(text);
        }
    }
}

/// A run in progress. It holds the session's graph until `finish` gives it back.
pub struct HostedRun {
    stripped: Stripped,
    recording: Recording,
    spec_json: String,
}

impl HostedRun {
    /// Strips the script's types and lends the run the session's graph. Fails, touching nothing,
    /// on a syntax error.
    pub fn start(session: &mut Session, source: &str, spec: &Spec) -> Result<Self, ScriptError> {
        let stripped = strip_types(source)?;
        let recorder = Recorder { graph: std::mem::take(session.graph_mut()), ..Recorder::default() };
        Ok(Self {
            stripped,
            recording: Recording { recorder: Rc::new(RefCell::new(recorder)) },
            spec_json: spec_json(spec),
        })
    }

    /// The script with its types blanked out; lines and columns are unchanged.
    pub fn javascript(&self) -> &str {
        &self.stripped.javascript
    }

    /// The reference spec as `{part: {size, center, min, max, color}}`, the value of `__specJson`.
    pub fn spec_json(&self) -> &str {
        &self.spec_json
    }

    pub fn recording(&self) -> Recording {
        self.recording.clone()
    }

    /// The error for an exception the script threw, at its line in the script when known.
    pub fn thrown(&self, message: &str, javascript_line: Option<u32>) -> ScriptError {
        let line = javascript_line.and_then(|line| self.stripped.source_line(line));
        ScriptError::new(ErrorKind::Runtime, message, line).with_hint(suggestion_for(message))
    }

    /// Gives the graph back to the session (also after a failed run) and, if the script ran,
    /// evaluates its parts into the session's report.
    pub fn finish(self, session: &mut Session, outcome: Result<(), ScriptError>) -> Result<String, ScriptError> {
        // Engines may still hold clones of the recording; the recorder's contents move out.
        let recorded = std::mem::take(&mut *self.recording.recorder.borrow_mut());
        *session.graph_mut() = recorded.graph;
        outcome?;
        if recorded.parts.is_empty() {
            return Err(ScriptError::new(ErrorKind::Runtime, "the script declared no parts", None)
                .with_hint(Some("end with part(\"name\", shape) for each output".into())));
        }
        let report = session
            .run(recorded.parts, recorded.lines, recorded.checks)
            .map_err(|error| ScriptError::new(ErrorKind::Geometry, error.message, error.line))?;
        Ok(with_printed(report, &recorded.printed))
    }
}

fn with_printed(report: String, printed: &[String]) -> String {
    if printed.is_empty() {
        return report;
    }
    format!("{report}\nprint: {}", printed.join(" | "))
}

fn spec_json(spec: &Spec) -> String {
    let parts: serde_json::Map<String, serde_json::Value> = spec
        .iter()
        .map(|(name, part)| {
            let entry =
                serde_json::json!({ "size": part.size(), "center": part.center(), "min": part.min, "max": part.max, "color": part.color_hex() });
            (name.clone(), entry)
        })
        .collect();
    serde_json::Value::Object(parts).to_string()
}
