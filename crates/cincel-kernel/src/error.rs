//! Kernel errors. Each names the operation, the offending value and what would fix it.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum KernelError {
    InvalidParameter {
        operation: &'static str,
        parameter: &'static str,
        value: String,
        expected: &'static str,
    },
    EmptyResult {
        operation: &'static str,
        reason: String,
    },
    KernelFailure {
        operation: &'static str,
        status: String,
    },
    /// Another kernel (exact B-rep, implicit surfaces) declined; its message names why.
    Refused {
        operation: &'static str,
        message: String,
    },
}

impl fmt::Display for KernelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KernelError::InvalidParameter { operation, parameter, value, expected } => {
                write!(formatter, "{operation}: `{parameter}` = {value} is invalid; expected {expected}")
            }
            KernelError::EmptyResult { operation, reason } => write!(formatter, "{operation}: empty result ({reason})"),
            KernelError::KernelFailure { operation, status } => {
                write!(formatter, "{operation}: kernel failure ({status})")
            }
            // The message already names the operation it comes from.
            KernelError::Refused { message, .. } => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for KernelError {}

pub(crate) fn require_positive(
    operation: &'static str,
    parameter: &'static str,
    value: f64,
) -> Result<f64, KernelError> {
    if value.is_finite() && value > 0.0 {
        return Ok(value);
    }
    Err(KernelError::InvalidParameter {
        operation,
        parameter,
        value: value.to_string(),
        expected: "a finite number > 0",
    })
}

pub(crate) fn require_finite(operation: &'static str, parameter: &'static str, value: f64) -> Result<f64, KernelError> {
    if value.is_finite() {
        return Ok(value);
    }
    Err(KernelError::InvalidParameter { operation, parameter, value: value.to_string(), expected: "a finite number" })
}
