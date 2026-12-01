# Phase 1 execution

Status: carried out. The types, pure functions, and tests below are in the crate. `run` still returns the scaffold error.

This file is the implementation plan for Phase 1 in `docs/work-division.md`. Phase 1 locks the seam in types and pure functions. It does not trace a process, spawn a sandbox, or write a report.

Phase 1 is done when `cargo test` passes, `run` still returns the scaffold error, and every test in [Tests](#tests) exists.

## Who writes what

Fill the names in `docs/work-division.md` before editing Rust. Then:

| Work | Owner |
| --- | --- |
| `SyscallKind`, `SyscallDetail`, `Trace.root_pid`, syscall numbers, address helpers, `CLONE_FILES` | Runtime |
| `normalize`, `EventGraph::successive`, `classify` | Behavior |
| `report_paths`, `select_backend` | Runtime |
| Read the other track's diff before merging | Both |

No new crate dependencies.

## Files to edit

- `src/tracer.rs`
- `src/events.rs`
- `src/model.rs`
- `src/diff.rs`
- `src/report.rs`
- `src/sandbox.rs`
- `src/lib.rs` exports and crate docs

Leave `src/main.rs`, `src/cli.rs`, `src/inputs.rs`, and `run` alone. `run` keeps loading inputs and then bailing. It does not call the new functions.

## 1. Trace shape

Replace the loose `name` and `args` fields. Delete `SyscallArg`. A `Trace` contains only completed calls that returned success. The later tracer drops failed calls and calls whose number is not in the table below. Order is the order the calls completed.

`dirfd` is `AT_FDCWD` (`-100`) for the legacy forms `open`, `mkdir`, `unlink`, `rename`, `chmod`, and `execve`.

```rust
pub const AT_FDCWD: i32 = -100;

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
    Openat { dirfd: i32, path: PathBuf, flags: i32, newfd: i32 },
    Read { fd: i32 },
    Write { fd: i32 },
    Connect { fd: i32, addr: String },
    Socket { newfd: i32 },
    Execve { dirfd: i32, path: PathBuf, argv: Vec<String> },
    Clone { child: i32, shares_files: bool },
    Fork { child: i32 },
    Unlink { dirfd: i32, path: PathBuf },
    Rename { from_dirfd: i32, from: PathBuf, to_dirfd: i32, to: PathBuf },
    Mkdir { dirfd: i32, path: PathBuf },
    Chmod { dirfd: i32, path: PathBuf },
    Close { fd: i32 },
    Dup { oldfd: i32, newfd: i32 },
    Dup2 { oldfd: i32, newfd: i32 },
    Dup3 { oldfd: i32, newfd: i32, cloexec: bool },
    FcntlDup { oldfd: i32, newfd: i32, cloexec: bool },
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
```

`kind` and `detail` are the same operation. `number` is the Linux x86_64 number that was actually seen, so `open` and `openat` can both carry `SyscallKind::Openat`.

Update the module docs: bookkeeping calls are part of the trace, and `*at` / `clone3` numbers map onto the named operations.

## 2. Syscall numbers

Implement this table as `syscall_kind(number: u64) -> Option<SyscallKind>`. Any other number returns `None`. Rust `std` uses the `*at` forms, so those numbers are the same operations the brief named.

| Number | Name | Kind |
| --- | --- | --- |
| 0 | read | Read |
| 1 | write | Write |
| 2 | open | Openat |
| 3 | close | Close |
| 32 | dup | Dup |
| 33 | dup2 | Dup2 |
| 41 | socket | Socket |
| 42 | connect | Connect |
| 56 | clone | Clone |
| 57 | fork | Fork |
| 58 | vfork | Fork |
| 59 | execve | Execve |
| 72 | fcntl | Fcntl |
| 82 | rename | Rename |
| 83 | mkdir | Mkdir |
| 87 | unlink | Unlink |
| 90 | chmod | Chmod |
| 257 | openat | Openat |
| 258 | mkdirat | Mkdir |
| 263 | unlinkat | Unlink |
| 264 | renameat | Rename |
| 268 | fchmodat | Chmod |
| 292 | dup3 | Dup3 |
| 316 | renameat2 | Rename |
| 322 | execveat | Execve |
| 435 | clone3 | Clone |
| 452 | fchmodat2 | Chmod |

`fcntl` is recorded only when the command is `F_DUPFD` (0) or `F_DUPFD_CLOEXEC` (1030). Other `fcntl` commands are omitted from the trace. The detail is `FcntlDup`, with `cloexec` true only for `F_DUPFD_CLOEXEC`.

## 3. Address text and CLONE_FILES

The later tracer formats addresses before it builds `SyscallDetail::Connect`. Phase 1 adds the formatters so that text has one spelling.

```rust
pub const CLONE_FILES: u64 = 0x400;

pub fn shares_files(flags: u64) -> bool {
    flags & CLONE_FILES != 0
}

pub fn format_ipv4(octets: [u8; 4], port: u16) -> String {
    format!("{}.{}.{}.{}:{port}", octets[0], octets[1], octets[2], octets[3])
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
```

IPv4 looks like `10.0.0.5:8080`. IPv6 is eight lowercase hex groups with no compression, inside brackets. A pathname socket is `unix:/tmp/sock`. An abstract socket whose first byte is NUL is `unix:@name`.

`shares_files` is the whole thread rule. `CLONE_FILES` set means the child shares the parent's fd table. Clear means the child gets a copy. `fork` and `vfork` are `Fork` and always copy.

## 4. Successive event graph

Add this to `EventGraph` and delete the module sentence that says the edge rule is still open.

```rust
impl EventGraph {
    /// One edge from each event to the next. Index `i` points at `nodes[i]`.
    pub fn successive(nodes: Vec<Event>) -> Self {
        let edges = (0..nodes.len().saturating_sub(1))
            .map(|before| EventEdge {
                before,
                after: before + 1,
            })
            .collect();
        Self { nodes, edges }
    }
}
```

Repeats stay in `nodes`. An empty list and a single node have no edges. No other function inserts edges.

## 5. Normalize

Replace the public `FdTable` with a private group table inside `events.rs`. Two pids that share files point at one group. A forked child gets a cloned group. Remove `FdTable` from `lib.rs`.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
struct FdEntry {
    endpoint: Endpoint,
    cloexec: bool,
}

pub struct NormalizedRun {
    pub events: Vec<Event>,
    pub resources: BTreeMap<Capability, BTreeSet<String>>,
}

pub fn normalize(trace: &Trace) -> NormalizedRun { /* steps below */ }
```

`Endpoint::Socket("")` means a socket with no address yet. `connect` replaces that string.

Constants used here:

```rust
const O_CLOEXEC: i32 = 0o2_000_000;
```

Path resolution, used for every path detail:

1. An absolute path is stored as given.
2. `dirfd == AT_FDCWD` stores the path as given, including a relative path. Do not canonicalize and do not touch the filesystem.
3. Any other `dirfd` whose endpoint is `File(dir)` stores `dir.join(path)`.
4. Any other `dirfd` stores the path argument as given.

Processing state starts with `root_pid` on an empty group. Walk `syscalls` in order. The first time a pid is seen, give it an empty group, then apply the call. The later tracer has to emit the parent's completed `fork` or `clone` before any syscall of that child. `assign_child` overwrites the child's group when the clone record arrives.

For each detail:

| Detail | Fd table | Events, in this order | Resources |
| --- | --- | --- | --- |
| `Openat` | `newfd` becomes `File(resolved path)`. `cloexec` is `flags & O_CLOEXEC != 0`. | none | none |
| `Read` on `File(path)` | unchanged | `FileRead { path }` | filesystem: that path |
| `Write` on `File(path)` | unchanged | `FileWrite { path }` | filesystem: that path |
| `Read` or `Write` on a socket, unknown fd, or missing fd | unchanged | none | none |
| `Socket` | `newfd` becomes `Socket("")`, `cloexec` false | none | none |
| `Connect` when `fd` is a socket | set the address | `NetConnect { addr }` | network: `addr` |
| `Connect` when `fd` is not a socket | unchanged | none | none |
| `Unlink` | unchanged | `FileDelete { path: resolved }` | filesystem: that path |
| `Rename` | unchanged | `FileDelete { from }` then `FileWrite { to }`, both resolved | filesystem: both paths |
| `Mkdir`, `Chmod` | unchanged | none | filesystem: resolved path |
| `Execve` | drop entries in that pid's group with `cloexec` | `Exec { path: resolved, argv }` | process: resolved path |
| `Fork` | child group is a copy of the parent's | `Spawn` | process: `spawn` |
| `Clone` and `shares_files` | child group id equals the parent's | `Spawn` | process: `spawn` |
| `Clone` and not `shares_files` | child group is a copy | `Spawn` | process: `spawn` |
| `Close` | remove `fd` from the pid's group | none | none |
| `Dup` | `newfd` copies `oldfd`'s entry, including `cloexec` | none | none |
| `Dup2` with `oldfd == newfd` | unchanged | none | none |
| `Dup2` with different fds | remove `newfd`, then copy `oldfd` onto it | none | none |
| `Dup3` | same as `Dup2`, then set the new entry's `cloexec` from the detail | none | none |
| `FcntlDup` | copy `oldfd` onto `newfd` and set `cloexec` from the detail | none | none |

If `Dup`, `Dup2`, `Dup3`, or `FcntlDup` names an `oldfd` that is not in the table, leave the table unchanged and emit nothing. `dup2` and `dup3` still remove `newfd` only when the source exists.

Resource keys are `path.display()` strings, the connect address string, and the literal `spawn`. One `spawn` entry covers every `Spawn` event. Exec paths are separate keys. `BTreeMap` / `BTreeSet` give the order.

`mkdir` and `chmod` never become events. Differential findings later will not mention them. They are visible only on `NormalizedRun.resources`.

## 6. Classify

Add `CaseBehavior` and `classify` to `diff.rs`. Findings are about events, compared as sets. Order inside one run does not matter here. The graph keeps order.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseBehavior {
    pub case: InputCase,
    pub events: BTreeSet<Event>,
}

pub fn classify(cases: &[CaseBehavior]) -> Vec<Finding> { /* rules below */ }
```

1. Take the union of every case's events. Walk that union in `Event`'s `Ord` order.
2. `present_in` is the case names whose set contains the event. `absent_from` is the rest. Sort each name list.
3. No absent cases means `Finding::Invariant`. One input case makes every event invariant.
4. Both lists non-empty means `Finding::Conditional` with an `InputDifference`.
5. An event in no case does not appear.

Trigger note, built only from fields that are constant across every present case and different in every absent case:

| Field | When it is included | Text |
| --- | --- | --- |
| `argv` | all present cases have the same argv, and every absent case has some other argv | `argv={:?}` of that `Vec` |
| each env key, keys sorted | all present cases have the same value for that key (missing counts as a value), and every absent case differs | `env KEY=VALUE` or `env KEY unset` |
| `stdin` | same rule as one env key | `stdin={:?}` or `stdin unset` |
| each file path, paths sorted | same rule, missing file counts as a value | `file PATH={:?}` of the contents, or `file PATH absent` |

Join the included pieces with `"; "` in the order argv, env, stdin, files. When no field qualifies, the note is `no single input field separates the runs`.

The brief's example is two cases, `baseline` with `argv = []` and `sync` with `argv = ["--sync"]`, and `NetConnect { addr: "10.0.0.5:8080" }` only in `sync`. The finding is conditional, `present_in == ["sync"]`, `absent_from == ["baseline"]`, note `argv=["--sync"]`.

## 7. Report paths

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPaths {
    pub json: PathBuf,
    pub markdown: PathBuf,
    pub dot: Option<PathBuf>,
}

pub fn report_paths(out_dir: &Path, dot: bool) -> ReportPaths {
    ReportPaths {
        json: out_dir.join("report.json"),
        markdown: out_dir.join("report.md"),
        dot: dot.then(|| out_dir.join("graph.dot")),
    }
}
```

This creates no directories and writes no files.

## 8. Sandbox choice

```rust
pub fn select_backend(bwrap_on_path: bool) -> SandboxBackend {
    if bwrap_on_path {
        SandboxBackend::Bwrap
    } else {
        SandboxBackend::Unshare
    }
}
```

The bool is an argument so this function stays pure. Phase 1 does not search `PATH` and does not spawn.

## Exports

`lib.rs` exports the new items: `syscall_kind`, `shares_files`, `format_ipv4`, `format_ipv6`, `format_unix`, `AT_FDCWD`, `CLONE_FILES`, `SyscallKind`, `SyscallDetail`, `normalize`, `NormalizedRun`, `CaseBehavior`, `classify`, `ReportPaths`, `report_paths`, `select_backend`.

Stop exporting `FdTable` and `SyscallArg`.

## Tests

Put each test next to the function it covers.

Tracer:

- `syscall_kind(257) == Some(Openat)`, and the same for every row in the number table.
- `syscall_kind(4) == None` (`stat`).
- `format_ipv4([10, 0, 0, 5], 8080) == "10.0.0.5:8080"`.
- `format_ipv6` of sixteen zero bytes with the last byte `1` and port `80` is `[0:0:0:0:0:0:0:1]:80`.
- `format_unix("/tmp/sock")` is `unix:/tmp/sock`. `format_unix("\0abstract")` is `unix:@abstract`.
- `shares_files(CLONE_FILES)` is true. `shares_files(0)` is false.

Model:

- Three events produce edges `(0, 1)` and `(1, 2)`.
- An empty graph and a one-node graph have no edges.
- Two equal events in a row both stay, with one edge between them.

Normalize, each on a hand-built `Trace`:

- `openat` then `read` emits `FileRead` and a filesystem resource. `openat` alone emits no event and no resource.
- `openat` with a write flag then `write` emits `FileWrite`. The flag does not emit `FileWrite` by itself.
- `read` on fd 0, or on a socket fd, emits nothing.
- Relative `openat` with `AT_FDCWD` keeps the relative path. Absolute path stays absolute. Relative `openat` against a directory fd joins onto that directory.
- `unlink` emits `FileDelete`.
- `rename` emits `FileDelete` of the old path, then `FileWrite` of the new path.
- `mkdir` and `chmod` add filesystem resources and no events.
- `socket` then `connect` emits `NetConnect` with the address and a network resource. A later `write` on that fd adds nothing.
- `dup` then `write` on the new fd emits `FileWrite` of the original path. `close` of the original fd leaves the dup usable. `close` of the last fd makes a later `write` emit nothing.
- `dup2` onto an existing fd attributes a later write to the source path.
- `dup2` with `oldfd == newfd` keeps the existing endpoint.
- `fork`: parent `close` does not remove the child's fd. A child `write` still names the file. One `Spawn` is emitted.
- `clone` with `shares_files`: parent `close` removes the fd for the child too. One `Spawn` is emitted.
- `execve` emits `Exec` with its argv, adds the path as a process resource, drops an `O_CLOEXEC` fd, and a later `write` on a non-cloexec fd still emits `FileWrite`.
- Two spawns leave a single process resource, `spawn`.

Diff:

- The `--sync` connect example above.
- An event present in every case is `Invariant`, including when there is only one case.
- Present cases that share `env MODE=on`, with the absent case missing `MODE`, produce a note that contains `env MODE=on`.
- Present cases that disagree on argv, env, stdin, and files produce `no single input field separates the runs`.
- Findings come out in `Event` sort order.

Report and sandbox:

- `report_paths(Path::new("out"), false)` is `out/report.json`, `out/report.md`, and no dot path.
- `report_paths(Path::new("out"), true)` also has `out/graph.dot`.
- `select_backend(true)` is `Bwrap`. `select_backend(false)` is `Unshare`.

## Later code, after Phase 1

These call the functions above. They are not part of carrying out this file.

Phase 2 Runtime, in `sandbox.rs` and `tracer.rs`:

- Decide `bwrap_on_path` by running `bwrap --version` and passing that bool to `select_backend`. On failure, the backend is `Unshare`.
- For one input case, create a temp working directory, plant `files`, set argv, env, and stdin, and wrap the target with the chosen external tool. New network namespace. Wait until the process tree exits.
- ptrace the tree. On a completed syscall, call `syscall_kind`. `None` means do not append. A negative return means do not append.
- Build `SyscallDetail` from registers and tracee memory. Paths and `execve` argv are read from the tracee. Connect addresses go through `format_ipv4`, `format_ipv6`, or `format_unix`. Clone flags go through `shares_files`. `vfork` is stored as `Fork`.
- Append one `RawSyscall` per kept call, in completion order, and set `Trace.root_pid` to the first process.

Phase 2 Behavior, in `model.rs`, `diff.rs`, and `report.rs`:

- Build a `Profile` by putting `normalize(...).resources` on the profile and `EventGraph::successive(normalize(...).events)` on the profile. One `normalize` call, then both outputs.
- Build one `CaseBehavior` per case from that event list, collected into a `BTreeSet`, plus the `InputCase`. Call `classify`.
- Write JSON and Markdown to the paths from `report_paths`. Write DOT only when `dot` is `Some`. Markdown uses the trigger note as the reason a conditional behavior appeared. The `--sync` note is the sentence "only when argv is `[\"--sync\"]`".

Phase 3, in `run`:

- Replace the scaffold bail. For each case, sandbox, trace, normalize, profile. Then `classify` once. Write the report files.
- Keep the decoded set and the event enum fixed.

Phase 4 and Phase 5 use this pipeline unchanged. Proof programs need to stick to calls in the number table: `std::fs` read/write, `TcpStream::connect`, `Command`, `rename`, `mkdir`, `chmod`, and `unlink` do that on current glibc. A program whose only read is `pread64`, `readv`, or `sendto` will show no file or network event for that operation.

## Locked limits

Phase 2 does not widen these.

- `pread64`, `pwrite64`, `readv`, `writev`, `sendto`, `recvfrom`, `sendmsg`, and `recvmsg` are outside the table.
- `F_SETFD` after an open is invisible. `cloexec` is only the flag from `open`, `dup3`, or `F_DUPFD_CLOEXEC`.
- `mkdir` and `chmod` do not appear in findings.
- Connect text is the formatter output above, not a reverse-DNS name.
- Ignored syscalls are absent from `Trace`, not stored with an empty name.
