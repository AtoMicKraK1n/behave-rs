//! Event normalization.
//!
//! Raw syscalls become the behavior vocabulary. File descriptors live in groups:
//! a `clone` with `CLONE_FILES` shares the parent's group, and `fork` copies it.
//! `read` and `write` emit file events only when the fd refers to a file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Capability;
use crate::tracer::{AT_FDCWD, SyscallDetail, Trace};

const O_CLOEXEC: i32 = 0o2_000_000;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Event {
    FileRead { path: PathBuf },
    FileWrite { path: PathBuf },
    FileDelete { path: PathBuf },
    NetConnect { addr: String },
    Exec { path: PathBuf, argv: Vec<String> },
    Spawn,
}

/// A file, a socket, or an fd whose endpoint is not known.
///
/// `Socket("")` is a socket whose address has not been seen yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Endpoint {
    File(PathBuf),
    Socket(String),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FdEntry {
    endpoint: Endpoint,
    cloexec: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedRun {
    pub events: Vec<Event>,
    pub resources: BTreeMap<Capability, BTreeSet<String>>,
}

struct Space {
    next_group: u64,
    group_of: BTreeMap<i32, u64>,
    fds: BTreeMap<u64, BTreeMap<i32, FdEntry>>,
}

impl Space {
    fn new(root: i32) -> Self {
        let mut space = Self {
            next_group: 0,
            group_of: BTreeMap::new(),
            fds: BTreeMap::new(),
        };
        space.ensure_pid(root);
        space
    }

    fn alloc(&mut self) -> u64 {
        let id = self.next_group;
        self.next_group += 1;
        self.fds.entry(id).or_default();
        id
    }

    fn ensure_pid(&mut self, pid: i32) {
        if !self.group_of.contains_key(&pid) {
            let id = self.alloc();
            self.group_of.insert(pid, id);
        }
    }

    fn endpoint(&self, pid: i32, fd: i32) -> Option<&Endpoint> {
        let group = self.group_of.get(&pid)?;
        self.fds.get(group)?.get(&fd).map(|entry| &entry.endpoint)
    }

    fn resolve(&self, pid: i32, dirfd: i32, path: &Path) -> PathBuf {
        if path.is_absolute() || dirfd == AT_FDCWD {
            return path.to_path_buf();
        }
        match self.endpoint(pid, dirfd) {
            Some(Endpoint::File(dir)) => dir.join(path),
            _ => path.to_path_buf(),
        }
    }

    fn insert(&mut self, pid: i32, fd: i32, entry: FdEntry) {
        let group = self.group_of[&pid];
        self.fds.get_mut(&group).unwrap().insert(fd, entry);
    }

    fn file_path(&self, pid: i32, fd: i32) -> Option<PathBuf> {
        match self.endpoint(pid, fd)? {
            Endpoint::File(path) => Some(path.clone()),
            _ => None,
        }
    }

    fn connect_socket(&mut self, pid: i32, fd: i32, addr: &str) -> bool {
        let group = self.group_of[&pid];
        let Some(entry) = self
            .fds
            .get_mut(&group)
            .and_then(|table| table.get_mut(&fd))
        else {
            return false;
        };
        if matches!(entry.endpoint, Endpoint::Socket(_)) {
            entry.endpoint = Endpoint::Socket(addr.to_string());
            true
        } else {
            false
        }
    }

    fn close(&mut self, pid: i32, fd: i32) {
        let group = self.group_of[&pid];
        if let Some(table) = self.fds.get_mut(&group) {
            table.remove(&fd);
        }
    }

    /// Copy `oldfd` onto `newfd`. `cloexec` replaces the source flag when set.
    /// A missing source leaves the table unchanged.
    fn dup_onto(&mut self, pid: i32, oldfd: i32, newfd: i32, cloexec: Option<bool>) {
        if oldfd == newfd && cloexec.is_none() {
            return;
        }
        let group = self.group_of[&pid];
        let Some(mut entry) = self
            .fds
            .get(&group)
            .and_then(|table| table.get(&oldfd))
            .cloned()
        else {
            return;
        };
        if let Some(flag) = cloexec {
            entry.cloexec = flag;
        }
        let table = self.fds.get_mut(&group).unwrap();
        if oldfd != newfd {
            table.remove(&newfd);
        }
        table.insert(newfd, entry);
    }

    fn assign_child(&mut self, parent: i32, child: i32, shares_files: bool) {
        self.ensure_pid(parent);
        let parent_group = self.group_of[&parent];
        if shares_files {
            self.group_of.insert(child, parent_group);
        } else {
            let new_id = self.alloc();
            let copy = self.fds.get(&parent_group).cloned().unwrap_or_default();
            self.fds.insert(new_id, copy);
            self.group_of.insert(child, new_id);
        }
    }

    fn drop_cloexec(&mut self, pid: i32) {
        let group = self.group_of[&pid];
        if let Some(table) = self.fds.get_mut(&group) {
            table.retain(|_, entry| !entry.cloexec);
        }
    }
}

pub fn normalize(trace: &Trace) -> NormalizedRun {
    let mut space = Space::new(trace.root_pid);
    let mut events = Vec::new();
    let mut resources = BTreeMap::new();

    for call in &trace.syscalls {
        space.ensure_pid(call.pid);
        apply(
            &mut space,
            call.pid,
            &call.detail,
            &mut events,
            &mut resources,
        );
    }

    NormalizedRun { events, resources }
}

fn apply(
    space: &mut Space,
    pid: i32,
    detail: &SyscallDetail,
    events: &mut Vec<Event>,
    resources: &mut BTreeMap<Capability, BTreeSet<String>>,
) {
    match detail {
        SyscallDetail::Openat {
            dirfd,
            path,
            flags,
            newfd,
        } => {
            let resolved = space.resolve(pid, *dirfd, path);
            space.insert(
                pid,
                *newfd,
                FdEntry {
                    endpoint: Endpoint::File(resolved),
                    cloexec: flags & O_CLOEXEC != 0,
                },
            );
        }
        SyscallDetail::Read { fd } => {
            if let Some(path) = space.file_path(pid, *fd) {
                add_fs(resources, &path);
                events.push(Event::FileRead { path });
            }
        }
        SyscallDetail::Write { fd } => {
            if let Some(path) = space.file_path(pid, *fd) {
                add_fs(resources, &path);
                events.push(Event::FileWrite { path });
            }
        }
        SyscallDetail::Socket { newfd } => {
            space.insert(
                pid,
                *newfd,
                FdEntry {
                    endpoint: Endpoint::Socket(String::new()),
                    cloexec: false,
                },
            );
        }
        SyscallDetail::Connect { fd, addr } => {
            if space.connect_socket(pid, *fd, addr) {
                add_resource(resources, Capability::Network, addr.clone());
                events.push(Event::NetConnect { addr: addr.clone() });
            }
        }
        SyscallDetail::Unlink { dirfd, path } => {
            let resolved = space.resolve(pid, *dirfd, path);
            add_fs(resources, &resolved);
            events.push(Event::FileDelete { path: resolved });
        }
        SyscallDetail::Rename {
            from_dirfd,
            from,
            to_dirfd,
            to,
        } => {
            let from = space.resolve(pid, *from_dirfd, from);
            let to = space.resolve(pid, *to_dirfd, to);
            add_fs(resources, &from);
            add_fs(resources, &to);
            events.push(Event::FileDelete { path: from });
            events.push(Event::FileWrite { path: to });
        }
        SyscallDetail::Mkdir { dirfd, path } | SyscallDetail::Chmod { dirfd, path } => {
            let resolved = space.resolve(pid, *dirfd, path);
            add_fs(resources, &resolved);
        }
        SyscallDetail::Execve { dirfd, path, argv } => {
            let resolved = space.resolve(pid, *dirfd, path);
            space.drop_cloexec(pid);
            add_resource(
                resources,
                Capability::Process,
                resolved.display().to_string(),
            );
            events.push(Event::Exec {
                path: resolved,
                argv: argv.clone(),
            });
        }
        SyscallDetail::Fork { child } => {
            space.assign_child(pid, *child, false);
            push_spawn(events, resources);
        }
        SyscallDetail::Clone {
            child,
            shares_files,
        } => {
            space.assign_child(pid, *child, *shares_files);
            push_spawn(events, resources);
        }
        SyscallDetail::Close { fd } => space.close(pid, *fd),
        SyscallDetail::Dup { oldfd, newfd } => space.dup_onto(pid, *oldfd, *newfd, None),
        SyscallDetail::Dup2 { oldfd, newfd } => space.dup_onto(pid, *oldfd, *newfd, None),
        SyscallDetail::Dup3 {
            oldfd,
            newfd,
            cloexec,
        } => space.dup_onto(pid, *oldfd, *newfd, Some(*cloexec)),
        SyscallDetail::FcntlDup {
            oldfd,
            newfd,
            cloexec,
        } => space.dup_onto(pid, *oldfd, *newfd, Some(*cloexec)),
    }
}

fn add_fs(resources: &mut BTreeMap<Capability, BTreeSet<String>>, path: &Path) {
    add_resource(
        resources,
        Capability::Filesystem,
        path.display().to_string(),
    );
}

fn add_resource(
    resources: &mut BTreeMap<Capability, BTreeSet<String>>,
    capability: Capability,
    key: String,
) {
    resources.entry(capability).or_default().insert(key);
}

fn push_spawn(events: &mut Vec<Event>, resources: &mut BTreeMap<Capability, BTreeSet<String>>) {
    events.push(Event::Spawn);
    add_resource(resources, Capability::Process, "spawn".to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracer::{AT_FDCWD, RawSyscall, SyscallKind};

    fn call(pid: i32, number: u64, kind: SyscallKind, detail: SyscallDetail) -> RawSyscall {
        RawSyscall {
            pid,
            number,
            kind,
            detail,
        }
    }

    fn open_at(pid: i32, dirfd: i32, path: &str, flags: i32, newfd: i32) -> RawSyscall {
        call(
            pid,
            257,
            SyscallKind::Openat,
            SyscallDetail::Openat {
                dirfd,
                path: PathBuf::from(path),
                flags,
                newfd,
            },
        )
    }

    fn read(pid: i32, fd: i32) -> RawSyscall {
        call(pid, 0, SyscallKind::Read, SyscallDetail::Read { fd })
    }

    fn write(pid: i32, fd: i32) -> RawSyscall {
        call(pid, 1, SyscallKind::Write, SyscallDetail::Write { fd })
    }

    fn run(pid: i32, syscalls: Vec<RawSyscall>) -> NormalizedRun {
        normalize(&Trace {
            root_pid: pid,
            syscalls,
        })
    }

    fn keys(run: &NormalizedRun, capability: Capability) -> BTreeSet<String> {
        run.resources.get(&capability).cloned().unwrap_or_default()
    }

    #[test]
    fn open_then_read_names_the_file() {
        let alone = run(1, vec![open_at(1, AT_FDCWD, "cfg", 0, 3)]);
        assert!(alone.events.is_empty());
        assert!(alone.resources.is_empty());

        let read_run = run(1, vec![open_at(1, AT_FDCWD, "cfg", 0, 3), read(1, 3)]);
        assert_eq!(
            read_run.events,
            vec![Event::FileRead {
                path: PathBuf::from("cfg")
            }]
        );
        assert_eq!(
            keys(&read_run, Capability::Filesystem),
            BTreeSet::from(["cfg".into()])
        );
    }

    #[test]
    fn write_flag_does_not_emit_until_write() {
        let alone = run(1, vec![open_at(1, AT_FDCWD, "cache", 1, 3)]);
        assert!(alone.events.is_empty());

        let wrote = run(1, vec![open_at(1, AT_FDCWD, "cache", 1, 3), write(1, 3)]);
        assert_eq!(
            wrote.events,
            vec![Event::FileWrite {
                path: PathBuf::from("cache")
            }]
        );
    }

    #[test]
    fn read_of_unknown_fd_or_socket_emits_nothing() {
        let unknown = run(1, vec![read(1, 0)]);
        assert!(unknown.events.is_empty());

        let socket = run(
            1,
            vec![
                call(
                    1,
                    41,
                    SyscallKind::Socket,
                    SyscallDetail::Socket { newfd: 5 },
                ),
                call(
                    1,
                    42,
                    SyscallKind::Connect,
                    SyscallDetail::Connect {
                        fd: 5,
                        addr: "10.0.0.5:8080".into(),
                    },
                ),
                read(1, 5),
            ],
        );
        assert_eq!(
            socket.events,
            vec![Event::NetConnect {
                addr: "10.0.0.5:8080".into()
            }]
        );
    }

    #[test]
    fn resolves_cwd_absolute_and_directory_fd() {
        let relative = run(1, vec![open_at(1, AT_FDCWD, "rel.txt", 0, 3), read(1, 3)]);
        assert_eq!(
            relative.events,
            vec![Event::FileRead {
                path: PathBuf::from("rel.txt")
            }]
        );

        let absolute = run(1, vec![open_at(1, AT_FDCWD, "/abs", 0, 3), read(1, 3)]);
        assert_eq!(
            absolute.events,
            vec![Event::FileRead {
                path: PathBuf::from("/abs")
            }]
        );

        let joined = run(
            1,
            vec![
                open_at(1, AT_FDCWD, "/tmp/dir", 0, 3),
                open_at(1, 3, "child", 0, 4),
                read(1, 4),
            ],
        );
        assert_eq!(
            joined.events,
            vec![Event::FileRead {
                path: PathBuf::from("/tmp/dir/child")
            }]
        );
    }

    #[test]
    fn unlink_emits_delete() {
        let run = run(
            1,
            vec![call(
                1,
                87,
                SyscallKind::Unlink,
                SyscallDetail::Unlink {
                    dirfd: AT_FDCWD,
                    path: PathBuf::from("gone"),
                },
            )],
        );
        assert_eq!(
            run.events,
            vec![Event::FileDelete {
                path: PathBuf::from("gone")
            }]
        );
        assert_eq!(
            keys(&run, Capability::Filesystem),
            BTreeSet::from(["gone".into()])
        );
    }

    #[test]
    fn rename_is_delete_then_write() {
        let run = run(
            1,
            vec![call(
                1,
                82,
                SyscallKind::Rename,
                SyscallDetail::Rename {
                    from_dirfd: AT_FDCWD,
                    from: PathBuf::from("old"),
                    to_dirfd: AT_FDCWD,
                    to: PathBuf::from("new"),
                },
            )],
        );
        assert_eq!(
            run.events,
            vec![
                Event::FileDelete {
                    path: PathBuf::from("old")
                },
                Event::FileWrite {
                    path: PathBuf::from("new")
                },
            ]
        );
        assert_eq!(
            keys(&run, Capability::Filesystem),
            BTreeSet::from(["old".into(), "new".into()])
        );
    }

    #[test]
    fn mkdir_and_chmod_are_resources_only() {
        let run = run(
            1,
            vec![
                call(
                    1,
                    83,
                    SyscallKind::Mkdir,
                    SyscallDetail::Mkdir {
                        dirfd: AT_FDCWD,
                        path: PathBuf::from("dir"),
                    },
                ),
                call(
                    1,
                    90,
                    SyscallKind::Chmod,
                    SyscallDetail::Chmod {
                        dirfd: AT_FDCWD,
                        path: PathBuf::from("dir"),
                    },
                ),
            ],
        );
        assert!(run.events.is_empty());
        assert_eq!(
            keys(&run, Capability::Filesystem),
            BTreeSet::from(["dir".into()])
        );
    }

    #[test]
    fn connect_records_the_address_and_ignores_socket_writes() {
        let run = run(
            1,
            vec![
                call(
                    1,
                    41,
                    SyscallKind::Socket,
                    SyscallDetail::Socket { newfd: 5 },
                ),
                call(
                    1,
                    42,
                    SyscallKind::Connect,
                    SyscallDetail::Connect {
                        fd: 5,
                        addr: "10.0.0.5:8080".into(),
                    },
                ),
                write(1, 5),
            ],
        );
        assert_eq!(
            run.events,
            vec![Event::NetConnect {
                addr: "10.0.0.5:8080".into()
            }]
        );
        assert_eq!(
            keys(&run, Capability::Network),
            BTreeSet::from(["10.0.0.5:8080".into()])
        );
        assert!(keys(&run, Capability::Filesystem).is_empty());
    }

    #[test]
    fn dup_keeps_the_path_until_the_last_close() {
        let run = run(
            1,
            vec![
                open_at(1, AT_FDCWD, "/tmp/a", 0, 5),
                call(
                    1,
                    32,
                    SyscallKind::Dup,
                    SyscallDetail::Dup { oldfd: 5, newfd: 6 },
                ),
                write(1, 6),
                call(1, 3, SyscallKind::Close, SyscallDetail::Close { fd: 5 }),
                write(1, 6),
                call(1, 3, SyscallKind::Close, SyscallDetail::Close { fd: 6 }),
                write(1, 6),
            ],
        );
        let write = Event::FileWrite {
            path: PathBuf::from("/tmp/a"),
        };
        assert_eq!(run.events, vec![write.clone(), write]);
    }

    #[test]
    fn dup2_replaces_the_destination() {
        let run = run(
            1,
            vec![
                open_at(1, AT_FDCWD, "/tmp/src", 0, 5),
                open_at(1, AT_FDCWD, "/tmp/dst", 0, 6),
                call(
                    1,
                    33,
                    SyscallKind::Dup2,
                    SyscallDetail::Dup2 { oldfd: 5, newfd: 6 },
                ),
                write(1, 6),
            ],
        );
        assert_eq!(
            run.events,
            vec![Event::FileWrite {
                path: PathBuf::from("/tmp/src")
            }]
        );
    }

    #[test]
    fn dup2_onto_itself_keeps_the_endpoint() {
        let run = run(
            1,
            vec![
                open_at(1, AT_FDCWD, "/tmp/keep", 0, 5),
                call(
                    1,
                    33,
                    SyscallKind::Dup2,
                    SyscallDetail::Dup2 { oldfd: 5, newfd: 5 },
                ),
                write(1, 5),
            ],
        );
        assert_eq!(
            run.events,
            vec![Event::FileWrite {
                path: PathBuf::from("/tmp/keep")
            }]
        );
    }

    #[test]
    fn fork_copies_the_fd_table() {
        let run = run(
            10,
            vec![
                open_at(10, AT_FDCWD, "/tmp/data", 0, 5),
                call(10, 57, SyscallKind::Fork, SyscallDetail::Fork { child: 11 }),
                call(10, 3, SyscallKind::Close, SyscallDetail::Close { fd: 5 }),
                write(11, 5),
            ],
        );
        assert_eq!(
            run.events,
            vec![
                Event::Spawn,
                Event::FileWrite {
                    path: PathBuf::from("/tmp/data")
                },
            ]
        );
    }

    #[test]
    fn clone_with_shared_files_shares_closes() {
        let run = run(
            10,
            vec![
                open_at(10, AT_FDCWD, "/tmp/data", 0, 5),
                call(
                    10,
                    56,
                    SyscallKind::Clone,
                    SyscallDetail::Clone {
                        child: 11,
                        shares_files: true,
                    },
                ),
                call(10, 3, SyscallKind::Close, SyscallDetail::Close { fd: 5 }),
                write(11, 5),
            ],
        );
        assert_eq!(run.events, vec![Event::Spawn]);
    }

    #[test]
    fn exec_drops_cloexec_and_keeps_the_other_fd() {
        let run = run(
            1,
            vec![
                open_at(1, AT_FDCWD, "/tmp/keep", 0, 3),
                open_at(1, AT_FDCWD, "/tmp/drop", O_CLOEXEC, 4),
                call(
                    1,
                    59,
                    SyscallKind::Execve,
                    SyscallDetail::Execve {
                        dirfd: AT_FDCWD,
                        path: PathBuf::from("/bin/sh"),
                        argv: vec!["sh".into(), "-c".into(), "true".into()],
                    },
                ),
                write(1, 3),
                write(1, 4),
            ],
        );
        assert_eq!(
            run.events,
            vec![
                Event::Exec {
                    path: PathBuf::from("/bin/sh"),
                    argv: vec!["sh".into(), "-c".into(), "true".into()],
                },
                Event::FileWrite {
                    path: PathBuf::from("/tmp/keep"),
                },
            ]
        );
        assert_eq!(
            keys(&run, Capability::Process),
            BTreeSet::from(["/bin/sh".into()])
        );
        assert_eq!(
            keys(&run, Capability::Filesystem),
            BTreeSet::from(["/tmp/keep".into()])
        );
    }

    #[test]
    fn two_spawns_share_one_process_resource() {
        let run = run(
            1,
            vec![
                call(1, 57, SyscallKind::Fork, SyscallDetail::Fork { child: 2 }),
                call(1, 57, SyscallKind::Fork, SyscallDetail::Fork { child: 3 }),
            ],
        );
        assert_eq!(run.events, vec![Event::Spawn, Event::Spawn]);
        assert_eq!(
            keys(&run, Capability::Process),
            BTreeSet::from(["spawn".into()])
        );
    }
}
