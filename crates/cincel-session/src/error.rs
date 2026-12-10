//! Session errors, each with the script line when one is known so the agent can jump straight to it.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct SessionError {
    pub message: String,
    pub line: Option<u32>,
}

impl SessionError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), line: None }
    }

    pub(crate) fn at(message: impl Into<String>, line: Option<u32>) -> Self {
        Self { message: message.into(), line }
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(formatter, "L{line}: {}", self.message),
            None => write!(formatter, "{}", self.message),
        }
    }
}

impl std::error::Error for SessionError {}
