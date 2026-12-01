//! Per-run behavior profile.
//!
//! Resources are sets grouped by capability. The event graph is successive:
//! each edge means the event at `before` was observed immediately before the
//! event at `after`.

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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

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
}
