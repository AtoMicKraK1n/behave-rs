//! Behavioral RE tool described in `Behavioral RE Tool: Minimal Project Scope`.
//!
//! Phase 1 locks the trace shape, syscall map, normalization, successive event
//! graph, and invariant/conditional classification. Phase 2 adds profile
//! building, report writing, and `trace_case`. `run` still stops before calling
//! them.

mod cli;
mod diff;
mod events;
mod inputs;
mod model;
mod report;
mod sandbox;
mod trace_run;
mod tracer;

pub use cli::Cli;
pub use diff::{CaseBehavior, Finding, InputDifference, case_behavior, classify};
pub use events::{Endpoint, Event, NormalizedRun, normalize};
pub use inputs::{InputCase, InputFile, Inputs};
pub use model::{Capability, EventEdge, EventGraph, Profile, profile_from_trace};
pub use report::{Report, ReportPaths, RunProfile, report_paths, write_report};
pub use sandbox::{SandboxBackend, SandboxPlan, select_backend};
pub use trace_run::trace_case;
pub use tracer::{
    AT_FDCWD, CLONE_FILES, RawSyscall, SyscallDetail, SyscallKind, Trace, format_ipv4, format_ipv6,
    format_unix, shares_files, syscall_kind,
};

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
