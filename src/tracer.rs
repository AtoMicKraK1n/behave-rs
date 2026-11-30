//! ptrace tracer.
//!
//! Planned behavior, not implemented:
//! follow fork, clone, and exec so child processes are captured; read syscall
//! arguments, including path strings, from the tracee's memory; decode only
//! `openat`, `read`, `write`, `connect`, `socket`, `execve`, `clone` / `fork`,
//! `unlink`, `rename`, `mkdir`, and `chmod`. Other syscalls are ignored.
//!
//! Linux x86_64 only. Use `nix` for ptrace. Do not build anti-ptrace evasion.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trace {
    pub syscalls: Vec<RawSyscall>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSyscall {
    pub pid: i32,
    /// `libc` syscall number on x86_64.
    pub number: u64,
    /// Set only for the decoded subset. Empty when the syscall is ignored.
    pub name: String,
    pub args: Vec<SyscallArg>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyscallArg {
    Int(i64),
    Ptr(u64),
    Path(PathBuf),
    Bytes(Vec<u8>),
}
