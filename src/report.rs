//! Report types.
//!
//! Required outputs are JSON and Markdown. A Graphviz DOT file of the event
//! graph is optional. [`report_paths`] names those files. Writers are later work.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::diff::Finding;
use crate::model::Profile;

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
}
