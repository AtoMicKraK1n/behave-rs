//! Report types and writers.
//!
//! Required outputs are JSON and Markdown. A Graphviz DOT file of the event
//! graph is written only when requested. [`report_paths`] names the files.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::diff::Finding;
use crate::events::Event;
use crate::model::{Capability, Profile};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunProfile {
    pub case_name: String,
    pub profile: Profile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub target: PathBuf,
    pub runs: Vec<RunProfile>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPaths {
    pub json: PathBuf,
    pub markdown: PathBuf,
    pub dot: Option<PathBuf>,
}

/// Paths inside `out_dir`. Creates nothing and writes nothing.
pub fn report_paths(out_dir: &Path, dot: bool) -> ReportPaths {
    ReportPaths {
        json: out_dir.join("report.json"),
        markdown: out_dir.join("report.md"),
        dot: dot.then(|| out_dir.join("graph.dot")),
    }
}

/// Create `out_dir` and write JSON, Markdown, and DOT when `dot` is set.
pub fn write_report(report: &Report, out_dir: &Path, dot: bool) -> Result<ReportPaths> {
    fs::create_dir_all(out_dir).with_context(|| format!("create {}", out_dir.display()))?;
    let paths = report_paths(out_dir, dot);
    let json = serde_json::to_string_pretty(report).context("serialize report")?;
    fs::write(&paths.json, json + "\n")
        .with_context(|| format!("write {}", paths.json.display()))?;
    fs::write(&paths.markdown, to_markdown(report))
        .with_context(|| format!("write {}", paths.markdown.display()))?;
    if let Some(dot_path) = &paths.dot {
        fs::write(dot_path, to_dot(report))
            .with_context(|| format!("write {}", dot_path.display()))?;
    }
    Ok(paths)
}

fn event_text(event: &Event) -> String {
    match event {
        Event::FileRead { path } => format!("FileRead {}", path.display()),
        Event::FileWrite { path } => format!("FileWrite {}", path.display()),
        Event::FileDelete { path } => format!("FileDelete {}", path.display()),
        Event::NetConnect { addr } => format!("NetConnect {addr}"),
        Event::Exec { path, .. } => format!("Exec {}", path.display()),
        Event::Spawn => "Spawn".to_string(),
    }
}

fn capability_name(capability: Capability) -> &'static str {
    match capability {
        Capability::Filesystem => "filesystem",
        Capability::Network => "network",
        Capability::Process => "process",
    }
}

fn to_markdown(report: &Report) -> String {
    let mut out = format!("target: {}\n", report.target.display());
    for run in &report.runs {
        out.push_str(&format!("\n## {}\n", run.case_name));
        for (capability, resources) in &run.profile.resources {
            if resources.is_empty() {
                continue;
            }
            let listed = resources.iter().cloned().collect::<Vec<_>>().join(", ");
            out.push_str(&format!("{}: {listed}\n", capability_name(*capability)));
        }
        for event in &run.profile.graph.nodes {
            out.push_str(&event_text(event));
            out.push('\n');
        }
    }
    out.push('\n');
    for finding in &report.findings {
        match finding {
            Finding::Invariant { behavior } => {
                out.push_str(&format!("always: {}\n", event_text(behavior)));
            }
            Finding::Conditional { behavior, trigger } => {
                out.push_str(&format!(
                    "only when {}: {}\n",
                    trigger.note,
                    event_text(behavior)
                ));
            }
        }
    }
    out
}

fn dot_escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn to_dot(report: &Report) -> String {
    let mut out = String::from("digraph behavior {\n");
    for (index, run) in report.runs.iter().enumerate() {
        out.push_str(&format!("  subgraph cluster_{index} {{\n"));
        for (node, event) in run.profile.graph.nodes.iter().enumerate() {
            out.push_str(&format!(
                "    n{index}_{node} [label=\"{}\"];\n",
                dot_escape(&event_text(event))
            ));
        }
        for edge in &run.profile.graph.edges {
            out.push_str(&format!(
                "    n{index}_{} -> n{index}_{};\n",
                edge.before, edge.after
            ));
        }
        out.push_str("  }\n");
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn report_paths_include_dot_only_when_asked() {
        let plain = report_paths(Path::new("out"), false);
        assert_eq!(plain.json, PathBuf::from("out/report.json"));
        assert_eq!(plain.markdown, PathBuf::from("out/report.md"));
        assert!(plain.dot.is_none());

        let with_dot = report_paths(Path::new("out"), true);
        assert_eq!(with_dot.dot, Some(PathBuf::from("out/graph.dot")));
    }

    #[test]
    fn write_report_writes_json_markdown_and_optional_dot() {
        use std::collections::{BTreeMap, BTreeSet};
        use std::time::{SystemTime, UNIX_EPOCH};

        use crate::diff::{Finding, InputDifference};
        use crate::events::Event;
        use crate::model::{Capability, EventGraph};

        let connect = Event::NetConnect {
            addr: "10.0.0.5:8080".into(),
        };
        let spawn = Event::Spawn;
        let report = Report {
            target: PathBuf::from("/tmp/bin"),
            runs: vec![RunProfile {
                case_name: "sync".into(),
                profile: Profile {
                    resources: BTreeMap::from([(
                        Capability::Network,
                        BTreeSet::from(["10.0.0.5:8080".into()]),
                    )]),
                    graph: EventGraph::successive(vec![connect.clone(), spawn]),
                },
            }],
            findings: vec![Finding::Conditional {
                behavior: connect,
                trigger: InputDifference {
                    present_in: vec!["sync".into()],
                    absent_from: vec!["baseline".into()],
                    note: "argv=[\"--sync\"]".into(),
                },
            }],
        };

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("behavioral-re-report-{nanos}"));
        let _ = fs::remove_dir_all(&dir);

        let without = write_report(&report, &dir, false).unwrap();
        let json = fs::read_to_string(&without.json).unwrap();
        assert!(json.contains("/tmp/bin"));
        assert!(json.contains("10.0.0.5:8080"));
        let markdown = fs::read_to_string(&without.markdown).unwrap();
        assert!(markdown.contains("only when argv=[\"--sync\"]: NetConnect 10.0.0.5:8080"));
        assert!(!dir.join("graph.dot").exists());

        let with = write_report(&report, &dir, true).unwrap();
        let dot = fs::read_to_string(with.dot.unwrap()).unwrap();
        assert!(dot.contains("->"));
        let _ = fs::remove_dir_all(&dir);
    }
}
