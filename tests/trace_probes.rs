use std::collections::BTreeMap;
use std::path::PathBuf;

use behavioral_re::{Event, InputCase, InputFile, normalize, trace_case};

fn case(argv: &[&str], files: Vec<InputFile>) -> InputCase {
    InputCase {
        name: "probe".into(),
        argv: argv.iter().map(|arg| (*arg).to_string()).collect(),
        env: BTreeMap::new(),
        stdin: None,
        files,
    }
}

#[test]
fn file_rw_reads_and_writes() {
    let trace = trace_case(
        PathBuf::from(env!("CARGO_BIN_EXE_file_rw")).as_path(),
        &case(
            &[],
            vec![InputFile {
                path: "in.txt".into(),
                contents: "hi".into(),
            }],
        ),
    )
    .unwrap();
    let events = normalize(&trace).events;
    assert!(
        events.contains(&Event::FileRead {
            path: PathBuf::from("in.txt")
        }),
        "events: {events:?}"
    );
    assert!(
        events.contains(&Event::FileWrite {
            path: PathBuf::from("out.txt")
        }),
        "events: {events:?}"
    );
}

#[test]
fn connect_sync_only_with_the_flag() {
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_connect_sync"));
    let with = normalize(&trace_case(binary.as_path(), &case(&["--sync"], vec![])).unwrap()).events;
    let without = normalize(&trace_case(binary.as_path(), &case(&[], vec![])).unwrap()).events;
    let connect = Event::NetConnect {
        addr: "10.0.0.5:8080".into(),
    };
    assert!(with.contains(&connect), "events: {with:?}");
    assert!(!without.contains(&connect), "events: {without:?}");
}

#[test]
fn fork_exec_spawns_sh() {
    let trace = trace_case(
        PathBuf::from(env!("CARGO_BIN_EXE_fork_exec")).as_path(),
        &case(&[], vec![]),
    )
    .unwrap();
    let events = normalize(&trace).events;
    assert!(events.contains(&Event::Spawn), "events: {events:?}");
    assert!(
        events.iter().any(|event| match event {
            Event::Exec { path, .. } => path.ends_with("sh"),
            _ => false,
        }),
        "events: {events:?}"
    );
}
