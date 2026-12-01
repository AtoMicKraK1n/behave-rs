//! Differential analysis across runs of the same binary.
//!
//! An event present in every case is invariant. An event present in a proper
//! subset is conditional. The trigger note lists input fields that are constant
//! on the cases that have the event and different on the cases that do not.
//! [`classify`] does not call a statistical model.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::events::{Event, normalize};
use crate::inputs::InputCase;
use crate::tracer::Trace;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputDifference {
    pub present_in: Vec<String>,
    pub absent_from: Vec<String>,
    /// Short description of the argv, env, stdin, or config difference.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Finding {
    Invariant {
        behavior: Event,
    },
    Conditional {
        behavior: Event,
        trigger: InputDifference,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseBehavior {
    pub case: InputCase,
    pub events: BTreeSet<Event>,
}

/// Events from one trace, as a set. Repeated events count once.
pub fn case_behavior(case: &InputCase, trace: &Trace) -> CaseBehavior {
    CaseBehavior {
        case: case.clone(),
        events: normalize(trace).events.into_iter().collect(),
    }
}

pub fn classify(cases: &[CaseBehavior]) -> Vec<Finding> {
    let mut union = BTreeSet::new();
    for case in cases {
        union.extend(case.events.iter().cloned());
    }

    union
        .into_iter()
        .map(|event| {
            let mut present_in = Vec::new();
            let mut absent_from = Vec::new();
            for case in cases {
                if case.events.contains(&event) {
                    present_in.push(case.case.name.clone());
                } else {
                    absent_from.push(case.case.name.clone());
                }
            }
            present_in.sort();
            absent_from.sort();
            if absent_from.is_empty() {
                Finding::Invariant { behavior: event }
            } else {
                let note = trigger_note(cases, &present_in, &absent_from);
                Finding::Conditional {
                    behavior: event,
                    trigger: InputDifference {
                        present_in,
                        absent_from,
                        note,
                    },
                }
            }
        })
        .collect()
}

fn trigger_note(cases: &[CaseBehavior], present: &[String], absent: &[String]) -> String {
    let present_cases = lookup(cases, present);
    let absent_cases = lookup(cases, absent);
    let mut parts = Vec::new();

    if let Some(argv) = shared_argv(&present_cases) {
        if absent_cases.iter().all(|case| case.case.argv != argv) {
            parts.push(format!("argv={argv:?}"));
        }
    }

    let mut keys = BTreeSet::new();
    for case in present_cases.iter().chain(absent_cases.iter()) {
        keys.extend(case.case.env.keys().cloned());
    }
    for key in keys {
        let present_vals: BTreeSet<Option<&str>> = present_cases
            .iter()
            .map(|case| case.case.env.get(&key).map(String::as_str))
            .collect();
        if present_vals.len() == 1 {
            let value = present_vals.into_iter().next().unwrap();
            let separates = absent_cases
                .iter()
                .all(|case| case.case.env.get(&key).map(String::as_str) != value);
            if separates {
                match value {
                    Some(text) => parts.push(format!("env {key}={text}")),
                    None => parts.push(format!("env {key} unset")),
                }
            }
        }
    }

    let stdins: BTreeSet<Option<&str>> = present_cases
        .iter()
        .map(|case| case.case.stdin.as_deref())
        .collect();
    if stdins.len() == 1 {
        let value = stdins.into_iter().next().unwrap();
        if absent_cases
            .iter()
            .all(|case| case.case.stdin.as_deref() != value)
        {
            match value {
                Some(text) => parts.push(format!("stdin={text:?}")),
                None => parts.push("stdin unset".to_string()),
            }
        }
    }

    let mut paths = BTreeSet::new();
    for case in present_cases.iter().chain(absent_cases.iter()) {
        for file in &case.case.files {
            paths.insert(file.path.clone());
        }
    }
    for path in paths {
        let present_vals: BTreeSet<Option<&str>> = present_cases
            .iter()
            .map(|case| file_contents(&case.case, &path))
            .collect();
        if present_vals.len() == 1 {
            let value = present_vals.into_iter().next().unwrap();
            if absent_cases
                .iter()
                .all(|case| file_contents(&case.case, &path) != value)
            {
                match value {
                    Some(body) => parts.push(format!("file {path}={body:?}")),
                    None => parts.push(format!("file {path} absent")),
                }
            }
        }
    }

    if parts.is_empty() {
        "no single input field separates the runs".to_string()
    } else {
        parts.join("; ")
    }
}

fn lookup<'a>(cases: &'a [CaseBehavior], names: &[String]) -> Vec<&'a CaseBehavior> {
    names
        .iter()
        .filter_map(|name| cases.iter().find(|case| &case.case.name == name))
        .collect()
}

fn shared_argv(cases: &[&CaseBehavior]) -> Option<Vec<String>> {
    let first = cases.first()?.case.argv.clone();
    if cases.iter().all(|case| case.case.argv == first) {
        Some(first)
    } else {
        None
    }
}

fn file_contents<'a>(case: &'a InputCase, path: &str) -> Option<&'a str> {
    case.files
        .iter()
        .find(|file| file.path == path)
        .map(|file| file.contents.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inputs::InputFile;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn plain(name: &str, argv: &[&str]) -> InputCase {
        InputCase {
            name: name.to_string(),
            argv: argv.iter().map(|arg| (*arg).to_string()).collect(),
            env: BTreeMap::new(),
            stdin: None,
            files: Vec::new(),
        }
    }

    fn behavior(case: InputCase, events: Vec<Event>) -> CaseBehavior {
        CaseBehavior {
            case,
            events: events.into_iter().collect(),
        }
    }

    fn connect() -> Event {
        Event::NetConnect {
            addr: "10.0.0.5:8080".into(),
        }
    }

    #[test]
    fn repeated_event_is_stored_once() {
        use crate::tracer::{AT_FDCWD, RawSyscall, SyscallDetail, SyscallKind, Trace};
        let read = RawSyscall {
            pid: 1,
            number: 0,
            kind: SyscallKind::Read,
            detail: SyscallDetail::Read { fd: 3 },
        };
        let open = RawSyscall {
            pid: 1,
            number: 257,
            kind: SyscallKind::Openat,
            detail: SyscallDetail::Openat {
                dirfd: AT_FDCWD,
                path: PathBuf::from("cfg"),
                flags: 0,
                newfd: 3,
            },
        };
        let trace = Trace {
            root_pid: 1,
            syscalls: vec![open, read.clone(), read],
        };
        let behavior = case_behavior(&plain("once", &[]), &trace);
        assert_eq!(behavior.events.len(), 1);
        assert_eq!(behavior.case.name, "once");
    }

    #[test]
    fn sync_connect_is_conditional_on_argv() {
        let findings = classify(&[
            behavior(plain("baseline", &[]), vec![]),
            behavior(plain("sync", &["--sync"]), vec![connect()]),
        ]);
        assert_eq!(
            findings,
            vec![Finding::Conditional {
                behavior: connect(),
                trigger: InputDifference {
                    present_in: vec!["sync".into()],
                    absent_from: vec!["baseline".into()],
                    note: "argv=[\"--sync\"]".into(),
                },
            }]
        );
    }

    #[test]
    fn event_in_every_case_is_invariant() {
        let event = Event::FileRead {
            path: PathBuf::from("cfg"),
        };
        let findings = classify(&[
            behavior(plain("a", &[]), vec![event.clone()]),
            behavior(plain("b", &[]), vec![event.clone()]),
        ]);
        assert_eq!(
            findings,
            vec![Finding::Invariant {
                behavior: event.clone()
            }]
        );

        let alone = classify(&[behavior(plain("only", &[]), vec![event.clone()])]);
        assert_eq!(alone, vec![Finding::Invariant { behavior: event }]);
    }

    #[test]
    fn shared_env_is_the_trigger() {
        let mut with_env = plain("with", &[]);
        with_env.env.insert("MODE".into(), "on".into());
        let without = plain("without", &[]);
        let findings = classify(&[
            behavior(with_env, vec![Event::Spawn]),
            behavior(without, vec![]),
        ]);
        match &findings[0] {
            Finding::Conditional { trigger, .. } => {
                assert_eq!(trigger.note, "env MODE=on");
            }
            other => panic!("expected conditional, got {other:?}"),
        }
    }

    #[test]
    fn disagreeing_fields_have_no_single_separator() {
        let event = Event::Spawn;
        let a = InputCase {
            name: "a".into(),
            argv: vec!["one".into()],
            env: BTreeMap::from([("MODE".into(), "on".into())]),
            stdin: Some("a".into()),
            files: vec![InputFile {
                path: "app.conf".into(),
                contents: "a".into(),
            }],
        };
        let b = InputCase {
            name: "b".into(),
            argv: vec!["two".into()],
            env: BTreeMap::from([("MODE".into(), "off".into())]),
            stdin: Some("b".into()),
            files: vec![InputFile {
                path: "app.conf".into(),
                contents: "b".into(),
            }],
        };
        let c = InputCase {
            name: "c".into(),
            argv: vec!["three".into()],
            env: BTreeMap::from([("MODE".into(), "other".into())]),
            stdin: Some("c".into()),
            files: vec![InputFile {
                path: "app.conf".into(),
                contents: "c".into(),
            }],
        };
        let findings = classify(&[
            behavior(a, vec![event.clone()]),
            behavior(b, vec![event]),
            behavior(c, vec![]),
        ]);
        match &findings[0] {
            Finding::Conditional { trigger, .. } => {
                assert_eq!(trigger.note, "no single input field separates the runs");
            }
            other => panic!("expected conditional, got {other:?}"),
        }
    }

    #[test]
    fn findings_follow_event_order_and_sorted_case_names() {
        let read = Event::FileRead {
            path: PathBuf::from("f"),
        };
        let write = Event::FileWrite {
            path: PathBuf::from("f"),
        };
        let findings = classify(&[
            behavior(plain("p", &[]), vec![read.clone(), write.clone()]),
            behavior(plain("b", &[]), vec![write.clone()]),
            behavior(plain("a", &[]), vec![write.clone()]),
        ]);
        assert_eq!(
            findings,
            vec![
                Finding::Conditional {
                    behavior: read,
                    trigger: InputDifference {
                        present_in: vec!["p".into()],
                        absent_from: vec!["a".into(), "b".into()],
                        note: "no single input field separates the runs".into(),
                    },
                },
                Finding::Invariant { behavior: write },
            ]
        );
    }
}
