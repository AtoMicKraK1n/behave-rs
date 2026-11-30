//! Event normalization.
//!
//! Raw syscalls become this vocabulary. A write or read on an fd is attributed
//! to the file or socket that fd refers to. Normalization is not implemented.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Event {
    FileRead { path: PathBuf },
    FileWrite { path: PathBuf },
    FileDelete { path: PathBuf },
    NetConnect { addr: String },
    Exec { path: PathBuf, argv: Vec<String> },
    Spawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Endpoint {
    File(PathBuf),
    Socket(String),
    Unknown,
}

/// pid -> fd -> endpoint. Lets a later `write` to fd 5 name the right resource.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FdTable {
    pub by_pid: BTreeMap<i32, BTreeMap<i32, Endpoint>>,
}
