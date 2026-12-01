# Phase 2 execution

Status: carried out. `run` still returns the scaffold error.

One person owns both tracks. Do the Behavior section first. It only needs hand-built `Trace` values. Then do Runtime. Do not change `normalize`, `classify`, `syscall_kind`, the address formatters, `shares_files`, `select_backend`, or `report_paths`. Do not replace the scaffold `bail` in `run`. That is Phase 3.

Phase 2 is done when `cargo test` passes, including the three probe tests, and `behave` still exits with the scaffold error.

## Behavior

### `profile_from_trace` in `src/model.rs`

```rust
pub fn profile_from_trace(trace: &Trace) -> Profile
```

Call `normalize` once. Put `resources` on the profile and `EventGraph::successive(events)` on the graph.

Tests: an empty trace has no edges and no resources. `openat` plus `read` yields one `FileRead` node and no edge. Two events yield one edge from 0 to 1.

### `case_behavior` in `src/diff.rs`

```rust
pub fn case_behavior(case: &InputCase, trace: &Trace) -> CaseBehavior
```

Events are `normalize(trace).events` collected into a `BTreeSet`. The case is cloned. Order does not matter here.

Test: the same event twice in the trace appears once in the set.

### `write_report` in `src/report.rs`

```rust
pub fn write_report(report: &Report, out_dir: &Path, dot: bool) -> Result<ReportPaths>
```

Create `out_dir`. Write pretty JSON of the whole `Report` to `report_paths(...).json`. Write Markdown to the markdown path. Write DOT only when `dot` is true, to `graph.dot`.

Markdown, in this order:

1. A line `target: {path}`.
2. For each run, a heading with the case name, then one line per capability that has resources (`filesystem: a, b` with the set's order), then one line per graph node in order (`FileRead {path}`, `FileWrite {path}`, `FileDelete {path}`, `NetConnect {addr}`, `Exec {path}`, `Spawn`).
3. For each finding, `always: {event}` or `only when {note}: {event}` using that same event text.

The `--sync` finding line is `only when argv=["--sync"]: NetConnect 10.0.0.5:8080`.

DOT is one `digraph` with a `subgraph cluster_{i}` per run. Node ids are `n{i}_{k}`. The label is the event text. Edges are the successive edges only.

Tests, on a temp dir: JSON contains the target and the event; markdown contains the `only when argv=["--sync"]` line; `dot: false` leaves no `graph.dot`; `dot: true` writes a file that contains `->`.

## Runtime

### Launch

Add `src/trace_run.rs` (keep `tracer.rs` for the Phase 1 types). Export `trace_case` from the crate.

```rust
pub fn trace_case(binary: &Path, case: &InputCase) -> Result<Trace>
```

1. `bwrap --version` with stdout and stderr discarded. Pass the success bit to `select_backend`.
2. Create a temp dir. Write each `case.files` entry under it, creating parent dirs. Refuse a path that escapes the temp dir.
3. Fork. The child calls `ptrace::traceme()`, raises `SIGSTOP`, then execs the wrapper. The parent sets `PTRACE_O_TRACESYSGOOD | TRACEFORK | TRACECLONE | TRACEEXEC | EXITKILL` and runs the syscall loop.
4. Child env is `case.env` only (`env_clear`, then those pairs). Stdin is the case string, or null. The wrapper's cwd is the temp dir.
5. `Bwrap` argv: `bwrap --unshare-net --die-with-parent --bind / / --bind {work} {work} --chdir {work} -- {binary} {argv...}`.
6. `Unshare` argv: `unshare --user --map-root-user --net --fork -- {binary} {argv...}` with `current_dir` set to the work dir.
7. `Trace.root_pid` is the forked child. Delete the temp dir after the wait loop.

`kernel.yama.ptrace_scope` must be 0 or 1 so a parent may trace its child.

### What gets recorded

Use `nix::sys::ptrace::{getregs, syscall, setoptions, getevent}` and `nix::sys::wait::waitpid(None)`.

Per pid, the first syscall-stop (`SIGTRAP|0x80`) is the entry. The next is the exit. Decode only on exit. On `PTRACE_EVENT_EXEC`, clear that pid's entry/exit flag.

Drop the call when `syscall_kind(orig_rax)` is `None` or `rax < 0`, except `connect`: record a `connect` even when it fails. The address is still in the tracee's memory. This is the one exception to the Phase 1 success rule, because a blocked network must still show the attempt.

Do not record the launch `execve` of `binary`. Start recording a pid when an `execve` path is that binary, and do not append that launch call. Also record descendants. On `fork` or `clone`, append a record only for the parent completion (`rax > 0`), then mark the child as recording. Drop the child's zero return so `Spawn` is not doubled.

x86_64 exit registers: `orig_rax` number, `rax` return, args `rdi`, `rsi`, `rdx`, `r10`, `r8`, `r9`. Read path and argv bytes with `process_vm_readv`. Stop a path or argv string at NUL or 4096 bytes. Stop argv at a NULL pointer or 256 entries.

`dirfd` is `AT_FDCWD` for `open`, `unlink`, `rename`, `mkdir`, `chmod`, and `execve`.

| Kind | Detail |
| --- | --- |
| `open` | path `rdi`, flags `rsi`, `newfd = rax` |
| `openat` | dirfd `rdi`, path `rsi`, flags `rdx`, `newfd = rax` |
| `read` / `write` / `close` | fd `rdi` |
| `dup` | oldfd `rdi`, `newfd = rax` |
| `dup2` | oldfd `rdi`, newfd `rsi` |
| `dup3` | oldfd `rdi`, newfd `rsi`, `cloexec` from `rdx & O_CLOEXEC` |
| `socket` | `newfd = rax` |
| `connect` | fd `rdi`, sockaddr at `rsi` for `rdx` bytes |
| `execve` | path `rdi`, argv `rsi`, dirfd `AT_FDCWD` |
| `execveat` | dirfd `rdi`, path `rsi`, argv `rdx` |
| `clone` | flags `rdi`, child `rax`, `shares_files(flags)` |
| `clone3` | flags at the first `u64` of the struct at `rdi`, child `rax` |
| `fork` / `vfork` | child `rax` |
| `unlink` / `mkdir` / `chmod` | path `rdi` |
| `unlinkat` / `mkdirat` / `fchmodat` / `fchmodat2` | dirfd `rdi`, path `rsi` |
| `rename` | from `rdi`, to `rsi`, both dirfds `AT_FDCWD` |
| `renameat` / `renameat2` | from dirfd `rdi`, from `rsi`, to dirfd `rdx`, to `r10` |
| `fcntl` | keep only cmd `rsi` of `F_DUPFD` (0) or `F_DUPFD_CLOEXEC` (1030). oldfd `rdi`, newfd `rax`, cloexec only for 1030. Drop other commands. |

Sockaddr: family `u16` at 0. `AF_INET` (2): port at offset 2, address at 4, through `format_ipv4`. `AF_INET6` (10): port at 2, 16 bytes at 8, through `format_ipv6`. `AF_UNIX` (1): path at offset 2, through `format_unix`. Any other family: drop the connect.

`kind` on the `RawSyscall` is `syscall_kind(number)`.

Put decode behind a small trait with a fake memory so the table above is tested without ptrace. One test per row is unnecessary. Cover `openat`+path, a failed `connect` that is kept, a failed `open` that is dropped, `fcntl` dup versus `fcntl` getfl dropped, `clone` flags through `shares_files`, and `fork` with `rax == 0` dropped.

### Probe tests

Three bins under `probes/`, named `file_rw`, `connect_sync`, and `fork_exec`. Integration test `tests/trace_probes.rs`. Assert with `normalize`, and allow extra loader events.

| Bin | Behavior | Assert |
| --- | --- | --- |
| `file_rw` | read planted `in.txt`, write `out.txt` | events include that `FileRead` and `FileWrite` |
| `connect_sync` | `TcpStream::connect("10.0.0.5:8080")` only if argv contains `--sync`; ignore the error | with `--sync`, events include `NetConnect` `10.0.0.5:8080`; without it, they do not |
| `fork_exec` | `Command::new("sh").arg("-c").arg("true")` | events include `Spawn` and `Exec` whose path ends in `sh` |

## Later

Phase 3 calls `trace_case`, `profile_from_trace`, `case_behavior`, `classify`, and `write_report` from `run`, once per input case, one diff across the cases, and deletes the scaffold bail. Phase 2 stops before that call.