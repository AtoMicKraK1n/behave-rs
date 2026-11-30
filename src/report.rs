//! Report types.
//!
//! Required outputs are JSON and Markdown. A Graphviz DOT file of the event
//! graph is optional. Writers are not implemented.

use std::path::PathBuf;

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
