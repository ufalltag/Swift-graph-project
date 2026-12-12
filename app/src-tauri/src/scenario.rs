//
//  scenario.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

mod path;
pub use path::{Candidate, PathStep, Reason};

use crate::graph::{
    EvidenceKind, Graph, Location, NodeId, NodeKind, Record, Target, TransitionKind,
};
use std::collections::{HashMap, HashSet};

/// Reusable adjacency index over one validated snapshot.
pub struct Traversal<'g> {
    entries: Vec<&'g NodeId>,
    outgoing: HashMap<&'g NodeId, Vec<&'g Record>>,
}

/// Reachable subgraph in breadth-first order. Order does not imply runtime priority.
#[derive(Debug)]
pub struct Scenario<'g> {
    pub entry: &'g NodeId,
    pub nodes: Vec<&'g NodeId>,
    pub edges: Vec<&'g Record>,
    /// Registrations observed on this path do not trigger handler execution.
    pub registrations: Vec<&'g Record>,
}

fn callback_receiver(edge: &Record) -> Option<&Location> {
    let Record::Execution {
        kind: TransitionKind::InvokeCallback,
        evidence,
        ..
    } = edge
    else {
        return None;
    };
    if !evidence
        .iter()
        .any(|e| matches!(e.kind, EvidenceKind::CallbackBinding))
    {
        return None;
    }
    evidence
        .iter()
        .find(|e| matches!(e.kind, EvidenceKind::ReceiverBinding))
        .map(|e| &e.location)
}

impl<'g> Traversal<'g> {
    pub fn new(graph: &'g Graph) -> Self {
        let mut entries = Vec::new();
        let mut outgoing = HashMap::new();
        for row in graph.records() {
            if let Record::Node { id, kind, .. } = &row.payload {
                if matches!(kind, NodeKind::Event) {
                    entries.push(id);
                }
                outgoing.insert(id, Vec::new());
            }
        }
        for row in graph.records() {
            if let Record::Execution { source, .. } = &row.payload {
                if let Some(edges) = outgoing.get_mut(source) {
                    edges.push(&row.payload);
                }
            }
        }
        Self { entries, outgoing }
    }

    /// One independent scenario per event, including events reached by publication.
    pub fn events(&self) -> impl Iterator<Item = Scenario<'g>> + '_ {
        self.entries.iter().map(|entry| self.walk(entry, None))
    }

    /// Start at an explicit snapshot node. Unknown IDs have no scenario.
    pub fn from_node(&self, id: &NodeId) -> Option<Scenario<'g>> {
        self.outgoing
            .get_key_value(id)
            .map(|(&entry, _)| self.walk(entry, None))
    }

    /// One scenario per discovered allocation of the entry's callback receiver.
    /// The receiver is not propagated through unrelated downstream calls.
    pub fn by_receiver(
        &self,
        id: &NodeId,
    ) -> impl Iterator<Item = (&'g Location, Scenario<'g>)> + '_ {
        let mut seen = HashSet::new();
        self.outgoing
            .get_key_value(id)
            .into_iter()
            .flat_map(move |(&entry, edges)| {
                edges
                    .iter()
                    .filter_map(move |edge| callback_receiver(edge).map(|loc| (entry, loc)))
            })
            .filter(move |(_, loc)| seen.insert(*loc))
            .map(|(entry, loc)| (loc, self.walk(entry, Some(loc))))
    }

    fn walk(&self, entry: &'g NodeId, allocation: Option<&Location>) -> Scenario<'g> {
        let mut nodes = vec![entry];
        let mut seen = HashSet::from([entry]);
        let mut edges = Vec::new();
        let mut registrations = Vec::new();
        let mut cursor = 0;
        while let Some(&source) = nodes.get(cursor) {
            cursor += 1;
            for &edge in &self.outgoing[source] {
                let Record::Execution { kind, target, .. } = edge else {
                    continue;
                };
                if source == entry
                    && allocation.is_some_and(|loc| {
                        callback_receiver(edge).is_some_and(|receiver| receiver != loc)
                    })
                {
                    continue;
                }
                if matches!(kind, TransitionKind::RegisterCallback) {
                    registrations.push(edge);
                    continue;
                }
                // Retain every call site and back edge, expanding each node only once.
                edges.push(edge);
                if let Target::Resolved { node } = target {
                    if seen.insert(node) {
                        if let Some((&id, _)) = self.outgoing.get_key_value(node) {
                            nodes.push(id);
                        }
                    }
                }
            }
        }
        Scenario {
            entry,
            nodes,
            edges,
            registrations,
        }
    }
}
