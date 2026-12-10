//! Script errors as (what failed, where, how to fix): the three things an agent needs to repair a
//! script in one try instead of guessing.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct ScriptError {
    pub kind: ErrorKind,
    pub message: String,
    /// Line in the agent's TypeScript, when known.
    pub line: Option<u32>,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Syntax,
    Runtime,
    Geometry,
    Limit,
}

impl ScriptError {
    pub(crate) fn syntax(message: String, line: Option<u32>) -> Self {
        Self { kind: ErrorKind::Syntax, message, line, hint: None }
    }

    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>, line: Option<u32>) -> Self {
        Self { kind, message: message.into(), line, hint: None }
    }

    pub(crate) fn with_hint(mut self, hint: Option<String>) -> Self {
        self.hint = hint;
        self
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.kind {
            ErrorKind::Syntax => "syntax error",
            ErrorKind::Runtime => "error",
            ErrorKind::Geometry => "geometry error",
            ErrorKind::Limit => "limit exceeded",
        };
        match self.line {
            Some(line) => write!(formatter, "L{line} {kind}: {}", self.message)?,
            None => write!(formatter, "{kind}: {}", self.message)?,
        }
        match &self.hint {
            Some(hint) => write!(formatter, "\nfix: {hint}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for ScriptError {}
