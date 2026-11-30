//! Per-run behavior profile.
//!
//! One profile is the set of resources touched, grouped by capability, plus an
//! ordered event graph. An edge means "A was observed before B".
//!
//! The brief does not say whether that graph is only successive events or every
//! earlier/later pair. `EventGraph` can store either. The choice is still open.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::events::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Capability {
    Filesystem,
    Network,
    Process,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventEdge {
    pub before: usize,
    pub after: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EventGraph {
    pub nodes: Vec<Event>,
    pub edges: Vec<EventEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Profile {
    pub resources: BTreeMap<Capability, BTreeSet<String>>,
    pub graph: EventGraph,
}
