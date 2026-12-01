# Phase 3 execution

Status: carried out. `behave` writes the report.

Wire `run`. Do not change `normalize`, `classify`, `syscall_kind`, the event enum, or the sandbox tools. `trace_case` already waits only for its own pids.

Phase 3 is done when `cargo test` passes with the default thread count, and `behave ./probe --inputs inputs.toml` writes a report instead of the scaffold error.

## `run` in `src/lib.rs`

Delete the scaffold bail. Keep the "target is a file" check and `inputs::load`.

For each case, in order:

1. `trace_case(&request.binary, case)`
2. `profile_from_trace(&trace)` into a `RunProfile` named `case.name`
3. `case_behavior(case, &trace)` saved for the diff

Then one `classify` on that list. Build a `Report` with `target: request.binary` and those runs and findings. `write_report(&report, &request.out_dir, request.dot)`. Return the report.

Trace every case before writing. If a later case fails, leave `out_dir` untouched.

`main` stays `run(RunRequest::from(cli))`.

## Tests

`tests/pipeline.rs`. Allow extra loader events. Do not require the finding list to be only the events below.

| Invocation | Assert |
| --- | --- |
| `run` on `file_rw`, one case, planted `in.txt` | `FileRead in.txt` and `FileWrite out.txt` are invariant findings. `report.json` and `report.md` exist. `graph.dot` does not. |
| `run` on `connect_sync`, cases `baseline` with `argv = []` and `sync` with `argv = ["--sync"]` | One conditional finding: `NetConnect` `10.0.0.5:8080`, `present_in == ["sync"]`, `absent_from == ["baseline"]`, note `argv=["--sync"]`. Markdown contains `only when argv=["--sync"]: NetConnect 10.0.0.5:8080`. |
| `run` on `fork_exec`, one case, `--dot` | `Spawn` is invariant. An `Exec` whose path ends in `sh` is invariant. `graph.dot` contains `->`. |
| `behave` binary on `file_rw` with a temp `inputs.toml` and `--out-dir` | exit 0, and `report.md` contains `FileRead in.txt` |

Same input files as `tests/trace_probes.rs`. Parse `report.json` with `serde_json` into `Report`.

## Later

Phase 4 adds the ground-truth programs and the precision/recall table. Phase 5 adds `curl`, `git`, and the README limitations. Neither belongs in this change.
