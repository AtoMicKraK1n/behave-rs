//! ptrace trace shape for Linux x86_64.
//!
//! A [`Trace`] holds completed calls that returned success, in completion order.
//! Bookkeeping calls (`close`, `dup`, `dup2`, `dup3`, and dup-style `fcntl`) are
//! part of the trace. The `*at` forms, `clone3`, and `execveat` map onto the
//! named operations. The ptrace loop that fills a trace is later work.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// `dirfd` value for the legacy `open`, `mkdir`, `unlink`, `rename`, `chmod`,
/// and `execve` forms.
pub const AT_FDCWD: i32 = -100;

/// `clone` flag: the child shares the parent's file descriptor table.
pub const CLONE_FILES: u64 = 0x400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SyscallKind {
    Openat,
    Read,
    Write,
    Connect,
    Socket,
    Execve,
    Clone,
    Fork,
    Unlink,
    Rename,
    Mkdir,
    Chmod,
    Close,
    Dup,
    Dup2,
    Dup3,
    Fcntl,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyscallDetail {
    Openat {
        dirfd: i32,
        path: PathBuf,
        flags: i32,
        newfd: i32,
    },
    Read {
        fd: i32,
    },
    Write {
        fd: i32,
    },
    Connect {
        fd: i32,
        addr: String,
    },
    Socket {
        newfd: i32,
    },
    Execve {
        dirfd: i32,
        path: PathBuf,
        argv: Vec<String>,
    },
    Clone {
        child: i32,
        shares_files: bool,
    },
    Fork {
        child: i32,
    },
    Unlink {
        dirfd: i32,
        path: PathBuf,
    },
    Rename {
        from_dirfd: i32,
        from: PathBuf,
        to_dirfd: i32,
        to: PathBuf,
    },
    Mkdir {
        dirfd: i32,
        path: PathBuf,
    },
    Chmod {
        dirfd: i32,
        path: PathBuf,
    },
    Close {
        fd: i32,
    },
    Dup {
        oldfd: i32,
        newfd: i32,
    },
    Dup2 {
        oldfd: i32,
        newfd: i32,
    },
    Dup3 {
        oldfd: i32,
        newfd: i32,
        cloexec: bool,
    },
    FcntlDup {
        oldfd: i32,
        newfd: i32,
        cloexec: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSyscall {
    pub pid: i32,
    pub number: u64,
    pub kind: SyscallKind,
    pub detail: SyscallDetail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trace {
    pub root_pid: i32,
    pub syscalls: Vec<RawSyscall>,
}

/// Map a Linux x86_64 syscall number onto a decoded kind.
///
/// `None` means the later tracer drops the call. Number 72 is `fcntl`; only
/// `F_DUPFD` and `F_DUPFD_CLOEXEC` are stored, as [`SyscallDetail::FcntlDup`].
pub fn syscall_kind(number: u64) -> Option<SyscallKind> {
    Some(match number {
        0 => SyscallKind::Read,
        1 => SyscallKind::Write,
        2 | 257 => SyscallKind::Openat,
        3 => SyscallKind::Close,
        32 => SyscallKind::Dup,
        33 => SyscallKind::Dup2,
        41 => SyscallKind::Socket,
        42 => SyscallKind::Connect,
        56 | 435 => SyscallKind::Clone,
        57 | 58 => SyscallKind::Fork,
        59 | 322 => SyscallKind::Execve,
        72 => SyscallKind::Fcntl,
        82 | 264 | 316 => SyscallKind::Rename,
        83 | 258 => SyscallKind::Mkdir,
        87 | 263 => SyscallKind::Unlink,
        90 | 268 | 452 => SyscallKind::Chmod,
        292 => SyscallKind::Dup3,
        _ => return None,
    })
}

pub fn shares_files(flags: u64) -> bool {
    flags & CLONE_FILES != 0
}

pub fn format_ipv4(octets: [u8; 4], port: u16) -> String {
    format!(
        "{}.{}.{}.{}:{port}",
        octets[0], octets[1], octets[2], octets[3]
    )
}

pub fn format_ipv6(octets: [u8; 16], port: u16) -> String {
    let groups = octets
        .chunks_exact(2)
        .map(|pair| format!("{:x}", u16::from_be_bytes([pair[0], pair[1]])))
        .collect::<Vec<_>>()
        .join(":");
    format!("[{groups}]:{port}")
}

pub fn format_unix(path: &str) -> String {
    if let Some(name) = path.strip_prefix('\0') {
        format!("unix:@{name}")
    } else {
        format!("unix:{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syscall_kind_covers_the_decoded_table() {
        let rows = [
            (0, SyscallKind::Read),
            (1, SyscallKind::Write),
            (2, SyscallKind::Openat),
            (3, SyscallKind::Close),
            (32, SyscallKind::Dup),
            (33, SyscallKind::Dup2),
            (41, SyscallKind::Socket),
            (42, SyscallKind::Connect),
            (56, SyscallKind::Clone),
            (57, SyscallKind::Fork),
            (58, SyscallKind::Fork),
            (59, SyscallKind::Execve),
            (72, SyscallKind::Fcntl),
            (82, SyscallKind::Rename),
            (83, SyscallKind::Mkdir),
            (87, SyscallKind::Unlink),
            (90, SyscallKind::Chmod),
            (257, SyscallKind::Openat),
            (258, SyscallKind::Mkdir),
            (263, SyscallKind::Unlink),
            (264, SyscallKind::Rename),
            (268, SyscallKind::Chmod),
            (292, SyscallKind::Dup3),
            (316, SyscallKind::Rename),
            (322, SyscallKind::Execve),
            (435, SyscallKind::Clone),
            (452, SyscallKind::Chmod),
        ];
        for (number, kind) in rows {
            assert_eq!(syscall_kind(number), Some(kind), "number {number}");
        }
        assert_eq!(syscall_kind(257), Some(SyscallKind::Openat));
        assert_eq!(syscall_kind(4), None);
    }

    #[test]
    fn formats_socket_addresses() {
        assert_eq!(format_ipv4([10, 0, 0, 5], 8080), "10.0.0.5:8080");
        let mut octets = [0u8; 16];
        octets[15] = 1;
        assert_eq!(format_ipv6(octets, 80), "[0:0:0:0:0:0:0:1]:80");
        assert_eq!(format_unix("/tmp/sock"), "unix:/tmp/sock");
        assert_eq!(format_unix("\0abstract"), "unix:@abstract");
    }

    #[test]
    fn clone_files_is_the_share_rule() {
        assert!(shares_files(CLONE_FILES));
        assert!(!shares_files(0));
    }
}
