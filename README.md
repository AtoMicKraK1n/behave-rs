# behavioral-re

Linux x86_64 tool. `behave` runs a benign binary under ptrace, once per input case, and writes a behavior report. A behavior seen in every case is invariant. A behavior seen in only some cases is conditional, with the input difference that separates those cases.

```bash
cargo run --bin behave -- ./target --inputs inputs.toml --out-dir out --dot
```

`--out-dir` defaults to `out`. `--dot` also writes `graph.dot`. Reports are `report.md` and `report.json`. Each `[[case]]` may set `argv`, `env`, `stdin`, and files planted in the sandbox working directory. The sandbox is `bwrap` when it runs, otherwise `unshare`, with a new network namespace. A failed `connect` is still recorded.

What a run records: file read, write, and delete; `mkdir` and `chmod` as filesystem resources; connect addresses; `exec`; and `spawn`. Children are followed. The graph edge is only from each event to the next one.

It does not do instruction tracing, symbolic execution, anti-sandbox evasion, non-Linux targets, or an LLM summary. It only sees syscalls the inputs trigger, it says nothing about internal logic, and a program that detects ptrace can skip the trace.

## Probe tests

`cargo test` covers three binaries.

| Probe | Result |
| --- | --- |
| `file_rw` | `FileRead in.txt` and `FileWrite out.txt` are invariant |
| `connect_sync` | `NetConnect 10.0.0.5:8080` only when argv is `["--sync"]` |
| `fork_exec` | `Spawn` and `Exec` of `sh` are invariant |

## Manual `tar` run

`examples/tar-inputs.toml` has one case, `create_archive`: `tar -czf backup.tar.gz data/` with `data/notes.txt` and `data/config.txt` planted. The report in `out/` shows:

- Invariant reads of `data/config.txt` and `data/notes.txt`.
- Invariant `Spawn`, `Exec /bin/sh`, and `Exec /usr/bin/gzip`.
- Loader and name-service noise on the same single run: libc and nss reads, and `NetConnect` to systemd userdb sockets. One case makes every event invariant, including that noise.
