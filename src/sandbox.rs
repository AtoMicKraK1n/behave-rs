//! External sandbox wrapper.
//!
//! Do not implement a sandbox. The target is wrapped with `bwrap` or `unshare`:
//! a new network namespace and a temp working directory. Connect attempts still
//! show up at syscall entry when the network is unavailable.
//!
//! Only run benign programs you wrote, or standard utilities. Do not point the
//! tool at malware.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SandboxBackend {
    Bwrap,
    Unshare,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxPlan {
    pub backend: SandboxBackend,
    pub work_dir: PathBuf,
    pub new_net_namespace: bool,
}
