//! Input cases for repeated runs.
//!
//! The brief says each run may differ in argv, environment variables, stdin,
//! and config files. The TOML shape below is the scaffold's reading of that
//! list. Differential comparison needs two or more cases; a single case is
//! still valid as one profile.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs {
    pub case: Vec<InputCase>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputCase {
    pub name: String,
    /// Arguments after the program name. The binary path is not part of this list.
    #[serde(default)]
    pub argv: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub stdin: Option<String>,
    /// Files planted in the sandbox working directory before the run.
    #[serde(default)]
    pub files: Vec<InputFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputFile {
    /// Relative path inside the temp working directory.
    pub path: String,
    pub contents: String,
}

impl Inputs {
    pub fn parse(text: &str) -> Result<Self> {
        let inputs: Self = toml::from_str(text).context("parse inputs TOML")?;
        inputs.validate()?;
        Ok(inputs)
    }

    fn validate(&self) -> Result<()> {
        if self.case.is_empty() {
            bail!("inputs need at least one [[case]]");
        }
        let mut seen = BTreeMap::<&str, ()>::new();
        for case in &self.case {
            if case.name.is_empty() {
                bail!("case name must be non-empty");
            }
            if seen.insert(case.name.as_str(), ()).is_some() {
                bail!("duplicate case name: {}", case.name);
            }
            for key in case.env.keys() {
                if key.is_empty() {
                    bail!("case {}: env key must be non-empty", case.name);
                }
            }
            for file in &case.files {
                if !is_work_dir_relative(&file.path) {
                    bail!(
                        "case {}: file path must stay inside the working directory: {}",
                        case.name,
                        file.path
                    );
                }
            }
        }
        Ok(())
    }
}

pub fn load(path: &Path) -> Result<Inputs> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Inputs::parse(&text)
}

/// Config files are planted in a temp working directory, so the path has to be
/// a relative path with only normal components.
fn is_work_dir_relative(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let path = PathBuf::from(path);
    if path.is_absolute() {
        return false;
    }
    path.components()
        .all(|component| matches!(component, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_file_parses() {
        let inputs = Inputs::parse(include_str!("../examples/inputs.toml")).unwrap();
        assert_eq!(inputs.case.len(), 2);
        assert_eq!(inputs.case[0].name, "baseline");
        assert!(inputs.case[0].argv.is_empty());
        assert_eq!(inputs.case[1].argv, vec!["--sync".to_string()]);
        assert_eq!(
            inputs.case[1].env.get("MODE").map(String::as_str),
            Some("on")
        );
        assert_eq!(inputs.case[1].files[0].path, "app.conf");
        assert_eq!(inputs.case[1].stdin.as_deref(), Some(""));
    }

    #[test]
    fn rejects_path_escape() {
        let text = r#"
[[case]]
name = "bad"

[[case.files]]
path = "../secret"
contents = "no"
"#;
        assert!(Inputs::parse(text).is_err());
    }
}
