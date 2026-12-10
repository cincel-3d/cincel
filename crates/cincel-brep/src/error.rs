//! Why a B-rep operation produced no shape, worded for the agent: what failed and with which value.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum BrepError {
    /// arris declined or failed; its message names the entities involved.
    Kernel {
        operation: &'static str,
        message: String,
    },
    /// A face or edge selector matched nothing on the shape.
    Selection {
        operation: &'static str,
        selector: String,
        available: Vec<String>,
    },
    /// The operation has no exact (B-rep) form.
    Unsupported {
        operation: &'static str,
        reason: String,
    },
    InvalidParameter {
        operation: &'static str,
        parameter: &'static str,
        value: String,
        expected: &'static str,
    },
}

/// How many face labels a selection error lists before cutting the list short.
const LISTED_LABELS: usize = 16;

impl fmt::Display for BrepError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BrepError::Kernel { operation, message } => write!(formatter, "{operation} failed: {message}"),
            BrepError::Selection { operation, selector, available } => {
                let shown: Vec<&str> = available.iter().take(LISTED_LABELS).map(String::as_str).collect();
                let more = available.len().saturating_sub(LISTED_LABELS);
                let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
                write!(
                    formatter,
                    "{operation}: \"{selector}\" matches no edge or face; faces here: {}{tail}",
                    shown.join(", ")
                )
            }
            BrepError::Unsupported { operation, reason } => write!(formatter, "{operation}: {reason}"),
            BrepError::InvalidParameter { operation, parameter, value, expected } => {
                write!(formatter, "{operation}: {parameter} = {value}, expected {expected}")
            }
        }
    }
}

impl std::error::Error for BrepError {}

impl BrepError {
    pub(crate) fn kernel(operation: &'static str, error: impl fmt::Display) -> Self {
        BrepError::Kernel { operation, message: error.to_string() }
    }
}

pub(crate) fn require_positive(operation: &'static str, parameter: &'static str, value: f64) -> Result<f64, BrepError> {
    if value.is_finite() && value > 0.0 {
        return Ok(value);
    }
    Err(BrepError::InvalidParameter { operation, parameter, value: value.to_string(), expected: "a positive number" })
}
