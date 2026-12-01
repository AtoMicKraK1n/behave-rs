//! Per-run behavior profile.
//!
//! Resources are sets grouped by capability. The event graph is successive:
//! each edge means the event at `before` was observed immediately before the
//! event at `after`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::events::{Event, normalize};
use crate::tracer::Trace;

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

impl EventGraph {
    /// One edge from each event to the next. Index `i` points at `nodes[i]`.
    pub fn successive(nodes: Vec<Event>) -> Self {
        let edges = (0..nodes.len().saturating_sub(1))
            .map(|before| EventEdge {
                before,
                after: before + 1,
            })
            .collect();
        Self { nodes, edges }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Profile {
    pub resources: BTreeMap<Capability, BTreeSet<String>>,
    pub graph: EventGraph,
}

/// One `normalize` call: resource sets plus a successive event graph.
pub fn profile_from_trace(trace: &Trace) -> Profile {
    let normalized = normalize(trace);
    Profile {
        resources: normalized.resources,
        graph: EventGraph::successive(normalized.events),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::tracer::{AT_FDCWD, SyscallDetail, SyscallKind, Trace};

    fn read(path: &str) -> Event {
        Event::FileRead {
            path: PathBuf::from(path),
        }
    }

    #[test]
    fn successive_edges_link_neighbors_only() {
        let graph = EventGraph::successive(vec![read("a"), read("b"), read("c")]);
        assert_eq!(
            graph.edges,
            vec![
                EventEdge {
                    before: 0,
                    after: 1
                },
                EventEdge {
                    before: 1,
                    after: 2
                },
            ]
        );
    }

    #[test]
    fn empty_and_single_node_have_no_edges() {
        assert!(EventGraph::successive(vec![]).edges.is_empty());
        assert!(EventGraph::successive(vec![read("a")]).edges.is_empty());
    }

    #[test]
    fn repeated_events_stay_and_still_link() {
        let event = read("a");
        let graph = EventGraph::successive(vec![event.clone(), event]);
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(
            graph.edges,
            vec![EventEdge {
                before: 0,
                after: 1
            }]
        );
    }

    fn raw(detail: SyscallDetail) -> crate::tracer::RawSyscall {
        let kind = match &detail {
            SyscallDetail::Openat { .. } => SyscallKind::Openat,
            SyscallDetail::Read { .. } => SyscallKind::Read,
            SyscallDetail::Write { .. } => SyscallKind::Write,
            _ => unreachable!(),
        };
        crate::tracer::RawSyscall {
            pid: 1,
            number: 0,
            kind,
            detail,
        }
    }

    #[test]
    fn empty_trace_has_no_resources_or_edges() {
        let profile = profile_from_trace(&Trace {
            root_pid: 1,
            syscalls: vec![],
        });
        assert!(profile.resources.is_empty());
        assert!(profile.graph.nodes.is_empty());
        assert!(profile.graph.edges.is_empty());
    }

    #[test]
    fn one_event_has_no_edge() {
        let profile = profile_from_trace(&Trace {
            root_pid: 1,
            syscalls: vec![
                raw(SyscallDetail::Openat {
                    dirfd: AT_FDCWD,
                    path: PathBuf::from("cfg"),
                    flags: 0,
                    newfd: 3,
                }),
                raw(SyscallDetail::Read { fd: 3 }),
            ],
        });
        assert_eq!(profile.graph.nodes, vec![read("cfg")]);
        assert!(profile.graph.edges.is_empty());
    }

    #[test]
    fn two_events_have_one_successive_edge() {
        let profile = profile_from_trace(&Trace {
            root_pid: 1,
            syscalls: vec![
                raw(SyscallDetail::Openat {
                    dirfd: AT_FDCWD,
                    path: PathBuf::from("cfg"),
                    flags: 0,
                    newfd: 3,
                }),
                raw(SyscallDetail::Read { fd: 3 }),
                raw(SyscallDetail::Openat {
                    dirfd: AT_FDCWD,
                    path: PathBuf::from("out"),
                    flags: 0,
                    newfd: 4,
                }),
                raw(SyscallDetail::Write { fd: 4 }),
            ],
        });
        assert_eq!(
            profile.graph.edges,
            vec![EventEdge {
                before: 0,
                after: 1
            }]
        );
        assert_eq!(profile.graph.nodes.len(), 2);
    }
}
