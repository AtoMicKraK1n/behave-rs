# Work division

Two people. One track is **Runtime**. The other is **Behavior**. Assign the tracks in Phase 1 and keep them. The scaffold already has the crate, the `behave` CLI, the `inputs.toml` schema, and the empty module types. Do not redo that.

The handoff type is `Trace` in `src/tracer.rs`. Behavior builds and tests against saved traces. Runtime is not required for Behavior to start, and the report writers are not required for Runtime to start.

Review together at the end of each phase before starting the next one.

## Phase 1 — Lock the seam

Do this together, first. It is short and it blocks both tracks.

1. Assign Runtime and Behavior. One person owns both tracks.
2. Event graph: each edge is only the next normalized event in that run. Resources stay sets. Do not store every earlier/later pair.
3. Conditional rule: a behavior present in every case is invariant. A behavior present in a proper subset is conditional. The trigger text is the argv, env, stdin, or config fields that are shared by the cases that have it and differ in the cases that do not. No statistical model.
4. Processes: follow `fork`, `clone`, and `execve`. A thread shares the parent's fd table. A forked child gets its own copy. `execve` keeps that process's fd table.
5. Fd bookkeeping outside the behavior vocabulary: also record `close`, `dup`, `dup2`, `dup3`, and `fcntl` when it duplicates an fd. Use them only to update the fd table. Do not emit events for them. The brief's decoded list is what can become behavior; without close/dup, a reused fd is attributed to the wrong file.
6. Syscall-to-event map:
   - `openat` updates the fd table from the path and flags. It does not by itself emit `FileRead` or `FileWrite`.
   - `read` on a file fd emits `FileRead`. `write` on a file fd emits `FileWrite`.
   - `unlink` emits `FileDelete`.
   - `rename` emits `FileDelete` of the old path and `FileWrite` of the new path. The vocabulary has no rename event.
   - `mkdir` and `chmod` add filesystem resources and do not add a new event kind.
   - `socket` puts an unknown socket on that fd. `connect` emits `NetConnect` and records the address on that fd.
   - `execve` emits `Exec`. `fork` / `clone` emits `Spawn`.
   - A read or write on an fd with no known endpoint is dropped, not given a fake path.
7. Output files in `--out-dir`: `report.json`, `report.md`, and `graph.dot` only when `--dot` is set.
8. Sandbox tool: `bwrap` when it is installed, otherwise `unshare`. The wrapper stays external. New network namespace, temp working directory. Connect is still recorded at syscall entry when the network is down.

## Phase 2 — Build the two tracks

These run in parallel after Phase 1.

### Runtime

Owns `src/sandbox.rs`, `src/tracer.rs`, and the process side of `run`.

1. Run one input case with no ptrace: create the temp working directory, plant `files`, set argv, env, and stdin, wrap the process with `bwrap` or `unshare`, and wait until it exits.
2. Run every case in the inputs file the same way, each in its own working directory.
3. Add a single-process ptrace loop. Stop on syscall entry. Record the syscall number, pid, and arguments for the decoded set plus the fd-bookkeeping calls from Phase 1. Ignore every other syscall.
4. Read path strings and `execve` argv out of the tracee's memory.
5. Follow children. Attach on `fork` / `clone`, keep the trace going across `execve`, and stop only when the whole tree has exited.
6. Return one `Trace` per case.
7. Prove it on three tiny programs: one file read and write, one `connect`, one `fork` plus `execve`. Keep these programs; Phase 4 can reuse them.

### Behavior

Owns `src/events.rs`, `src/model.rs`, `src/diff.rs`, and `src/report.rs`.

1. Turn one `Trace` into events with the Phase 1 map, updating the fd table as the syscalls stream past.
2. Build one `Profile` per trace: filesystem, network, and process resource sets, plus the successive event graph.
3. Diff a list of profiles. Emit invariant and conditional findings, including the trigger note. The target case is the brief's example: `NetConnect` to `10.0.0.5:8080` only on the case whose argv contains `--sync`.
4. Write JSON and Markdown for a `Report`. Write DOT for the event graph when asked. Markdown states the per-run resources and the findings in sentences.
5. Test all of the above on hand-written `Trace` values, including an empty trace for the negative control. Do not wait for a live ptrace run.

## Phase 3 — One pipeline

Do this together. Both tracks have to be real before it starts.

1. Replace the scaffold stop in `run`. For each case: sandbox, trace, normalize, profile. Then diff once across the cases.
2. Write `report.json` and `report.md`, and `graph.dot` when `--dot` is set.
3. Run the three Runtime programs from Phase 2 through `behave` and check that the findings match the hand-written traces from Behavior.
4. Fix attribution only at the `Trace` boundary. Do not add syscalls, event kinds, or a sandbox implementation that Phase 1 did not allow.

## Phase 4 — Ground truth, scored blind

The brief wants five or six programs with known behavior, then a blind run. The author of a program does not score it.

Write an answer key beside each program before the other person runs it: the events that must appear, the events that must not appear, and the conditional trigger if there is one. The scorer writes `inputs.toml`, runs `behave`, and records hits and misses before reading the program source.

| Program | Author | What it must do |
| --- | --- | --- |
| Config and cache | Behavior | Read a config file and write a cache file on every run |
| Sync connect | Runtime | Connect to a local port only when argv contains `--sync` |
| Env spawn | Runtime | Spawn `sh -c` only when a named env var is set |
| Cache drop | Behavior | Create a file under `~/.cache`, then delete it |
| Negative control | Runtime | Exit without any event in the vocabulary |
| Rename or mkdir | Behavior, only if time remains | Exercise `rename` or `mkdir` using the Phase 1 map |

Scoring tasks, in order:

1. Score event recovery per program as sets, not as a full ordered transcript. Precision is recovered events that are in the answer key. Recall is answer-key events that were recovered.
2. Score conditional findings separately: the behavior and the triggering input are either both right or the finding is wrong.
3. Put the numbers in one table: program, precision, recall, conditional result.
4. Where a miss is a dynamic-linker open or another syscall outside the decoded set, record that in the table notes. Do not expand the decoded set to hide it.

## Phase 5 — Demo and writeup

Do this after the table exists. Split the runs, write the text together.

1. Runtime: one `curl` inputs file with two cases that should differ at `NetConnect`. Run it and save the report.
2. Behavior: one `git` inputs file with two cases that should differ in process or filesystem events. Run it and save the report.
3. Together: read both reports. If loader and library opens drown the demo, add one explicit denylist for those path prefixes and say in the report that it is a demo filter. Skip the filter if the profiles are already readable.
4. Together: update the project README with how to run `behave`, the Phase 4 table, the `curl` and `git` profiles, and the four limitations from the brief. Linux x86_64 only. Coverage is only the input set. Syscall level says nothing about internal logic. ptrace is slow, and a program that detects it can evade it.
5. Together: a short demo order. One proof program with a conditional finding, then `curl` or `git`, then the limitations.

## Leave undone

Instruction-level tracing, symbolic execution, anti-sandbox evasion, Windows or macOS, any LLM component, a custom sandbox, and any run against malware.
