# behavioral-re

Scaffold for a college project. The binary is `behave`. Nothing in the analysis pipeline is implemented.

Scope source: `~/Documents/Behavioral RE Tool Minimal Project Scope.pdf` (2 pages).

## What the tool is

A Linux x86_64 Rust tool that runs an unknown benign binary under ptrace, records syscall-level behavior, and builds a profile. It runs the same binary under several inputs and diffs the runs, so a report can separate behavior that is always present from behavior that shows up only under some inputs.

```text
behave ./target-binary --inputs inputs.toml
```

That command is specified. `--out-dir` (default `out`) and `--dot` are scaffold flags for the output directory and the optional Graphviz file.

## In scope

1. **Tracer.** `ptrace` through the `nix` crate. Follow fork, clone, and exec so children are captured. Read syscall arguments, including path strings, from the tracee's memory. Decode only `openat`, `read`, `write`, `connect`, `socket`, `execve`, `clone` / `fork`, `unlink`, `rename`, `mkdir`, and `chmod`.
2. **Event normalization.** `FileRead(path)`, `FileWrite(path)`, `FileDelete(path)`, `NetConnect(addr)`, `Exec(path, argv)`, `Spawn`. Track fds so a write to an fd is attributed to the file or socket it refers to.
3. **Behavior model.** Per run: resources touched, grouped into filesystem, network, and process, plus an ordered event graph. An edge means "A was observed before B". The brief does not choose a successive-only chain versus all earlier/later pairs.
4. **Differential analysis.** N runs from the inputs file, varying argv, env, stdin, and config files. Invariant means present in every run. Conditional means present in only some runs, with the input difference that correlates. Example: connects to `10.0.0.5:8080` only with `--sync`.
5. **Output.** JSON, Markdown, and an optional Graphviz DOT event graph.
6. **Sandbox.** External `bwrap` or `unshare` only: new network namespace, temp working directory. Connect still appears at syscall entry if the network is down. Targets are benign programs you wrote, or standard utilities.

Rust stack named by the brief: `nix`, `libc`, `clap`, `serde` / `serde_json`, `anyhow`, `toml`.

## Proof, when implementation starts

Five or six small programs with known behavior, then a blind run:

- reads a config file and writes a cache file
- connects to a local port only when argv contains `--sync`
- spawns `sh -c` only when an env var is set
- drops a file into `~/.cache` and then deletes it
- does nothing interesting (negative control)

Report a table of events recovered (precision and recall) and conditional behaviors identified with the triggering input. A qualitative demo also runs the tool on `curl` and `git`.

Those programs are not in this scaffold.

## Out of scope

Instruction-level tracing, symbolic execution, anti-sandbox evasion, Windows or macOS, and any LLM component. A custom sandbox is also out. Do not point the tool at malware.

## Limitations to keep visible

- Linux x86_64 only.
- It only sees behavior the inputs trigger. Coverage is the input set.
- Syscall level says nothing about internal logic.
- ptrace is slow, and a program that detects ptrace can evade it.

## Layout

```text
src/cli.rs       behave arguments
src/inputs.rs    inputs.toml schema
src/tracer.rs    raw ptrace syscalls
src/events.rs    normalized events and fd table
src/model.rs     per-run profile and event graph
src/diff.rs      invariant vs conditional findings
src/report.rs    JSON, Markdown, optional DOT
src/sandbox.rs   external bwrap / unshare plan
examples/inputs.toml
```

`behave` currently checks that the target is a file, loads the inputs, and exits. It does not trace anything.

## Inputs file

See `examples/inputs.toml`. Each `[[case]]` is one run. `argv` is the arguments after the program name. `files` are planted in the temp working directory and must be relative paths with no `..`.
