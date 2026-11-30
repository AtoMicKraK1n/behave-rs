//! Differential analysis across runs of the same binary.
//!
//! Invariant: the behavior is present in every run.
//! Conditional: the behavior is present only in some runs, together with the
//! input difference that separates those runs from the others.
//!
//! Example the brief asks the tool to be able to state:
//! connects to 10.0.0.5:8080 only when run with `--sync`.
//!
//! How a correlation is computed is not specified beyond that comparison.
//! This module does not implement it.

use serde::{Deserialize, Serialize};

use crate::events::Event;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputDifference {
    pub present_in: Vec<String>,
    pub absent_from: Vec<String>,
    /// Short description of the argv, env, stdin, or config difference.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Finding {
    Invariant {
        behavior: Event,
    },
    Conditional {
        behavior: Event,
        trigger: InputDifference,
    },
}
