//! Scaffold for the behavioral RE tool described in
//! `Behavioral RE Tool: Minimal Project Scope`.
//!
//! The pipeline is intentionally not implemented. This crate locks the module
//! boundaries, the event vocabulary, the input-file schema, and the `behave` CLI.

mod cli;
mod diff;
mod events;
mod inputs;
mod model;
mod report;
mod sandbox;
mod tracer;

pub use cli::Cli;
pub use diff::{Finding, InputDifference};
pub use events::{Endpoint, Event, FdTable};
pub use inputs::{InputCase, InputFile, Inputs};
pub use model::{Capability, EventEdge, EventGraph, Profile};
pub use report::{Report, RunProfile};
pub use sandbox::{SandboxBackend, SandboxPlan};
pub use tracer::{RawSyscall, SyscallArg, Trace};

use std::path::PathBuf;

use anyhow::{Context, Result, bail};

/// One invocation of `behave`.
#[derive(Debug, Clone)]
pub struct RunRequest {
    pub binary: PathBuf,
    pub inputs: PathBuf,
    pub out_dir: PathBuf,
    pub dot: bool,
}

impl From<Cli> for RunRequest {
    fn from(cli: Cli) -> Self {
        Self {
            binary: cli.binary,
            inputs: cli.inputs,
            out_dir: cli.out_dir,
            dot: cli.dot,
        }
    }
}

/// Load and check the input file, then stop.
///
/// Tracing, normalization, the behavior model, differential analysis, and
/// report writers are not implemented.
pub fn run(request: RunRequest) -> Result<Report> {
    if !request.binary.is_file() {
        bail!("target is not a file: {}", request.binary.display());
    }
    let inputs = inputs::load(&request.inputs)
        .with_context(|| format!("load inputs {}", request.inputs.display()))?;
    let _ = (inputs, request.out_dir, request.dot);
    bail!(
        "scaffold only: tracer, normalization, behavior model, differential analysis, and report writers are not implemented"
    )
}
