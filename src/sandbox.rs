//! External sandbox wrapper.
//!
//! Do not implement a sandbox. The later runner wraps the target with `bwrap`
//! or `unshare`: a new network namespace and a temp working directory. Connect
//! attempts still show up at syscall entry when the network is unavailable.
//!
//! [`select_backend`] only chooses the tool. It does not search `PATH` or spawn.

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

pub fn select_backend(bwrap_on_path: bool) -> SandboxBackend {
    if bwrap_on_path {
        SandboxBackend::Bwrap
    } else {
        SandboxBackend::Unshare
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_follows_the_bwrap_flag() {
        assert_eq!(select_backend(true), SandboxBackend::Bwrap);
        assert_eq!(select_backend(false), SandboxBackend::Unshare);
    }
}
