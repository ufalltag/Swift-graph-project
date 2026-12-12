//
//  path.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::Scenario;
use crate::graph::{
    Certainty, Evidence, EvidenceKind, Location, NodeId, Record, Target, TransitionKind,
};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    ExactReceiver,
    Established,
    PossibleReceiver,
    Conformance,
    Possible,
    Unresolved,
}

impl Reason {
    fn classify(kind: &TransitionKind, certainty: &Certainty, evidence: &[Evidence]) -> Self {
        let binding = matches!(kind, TransitionKind::Call)
            && evidence
                .iter()
                .any(|e| matches!(e.kind, EvidenceKind::ReceiverBinding));
        match certainty {
            Certainty::Established if binding => Self::ExactReceiver,
            Certainty::Established => Self::Established,
            Certainty::Possible if binding => Self::PossibleReceiver,
            Certainty::Possible
                if evidence
                    .iter()
                    .any(|e| matches!(e.kind, EvidenceKind::ProtocolConformance)) =>
            {
                Self::Conformance
            }
            Certainty::Possible => Self::Possible,
            Certainty::Unresolved => Self::Unresolved,
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::Established | Self::ExactReceiver => 3,
            Self::PossibleReceiver => 2,
            Self::Possible | Self::Conformance => 1,
            Self::Unresolved => 0,
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::ExactReceiver => "Привязка получателя однозначно определяет цель.",
            Self::Established => "Цель перехода установлена.",
            Self::PossibleReceiver => {
                "Привязка допускает этот тип получателя, но выбор зависит от выполнения."
            }
            Self::Conformance => {
                "Тип реализует требование протокола. Конкретный получатель не установлен."
            }
            Self::Possible => "Переход возможен, его исполнение не подтверждено.",
            Self::Unresolved => "Цель перехода не разрешена.",
        }
    }
}

#[derive(Debug)]
pub struct Candidate<'g> {
    pub edge: &'g Record,
    pub target: &'g Target,
    pub reason: Reason,
}

/// One call site or independent transition. All preferred targets have equal priority.
#[derive(Debug)]
pub struct PathStep<'g> {
    pub source: &'g NodeId,
    pub location: &'g Location,
    pub conditions: Vec<&'g Evidence>,
    pub preferred: Vec<Candidate<'g>>,
    pub alternatives: Vec<Candidate<'g>>,
}

impl<'g> PathStep<'g> {
    fn add(&mut self, candidate: Candidate<'g>) {
        if let Some(best) = self.preferred.first() {
            let priority = candidate.reason.priority();
            if priority < best.reason.priority() {
                self.alternatives.push(candidate);
                return;
            }
            if priority > best.reason.priority() {
                self.alternatives.append(&mut self.preferred);
            }
        }
        self.preferred.push(candidate);
    }

    pub fn explanation(&self) -> &'static str {
        if self.ambiguous() {
            "Несколько целей одного вызова имеют равносильные доказательства. Выбрать одну нельзя."
        } else {
            self.preferred
                .first()
                .map_or("Нет переходов.", |c| c.reason.explanation())
        }
    }

    /// Duplicate proofs of one target do not make a call ambiguous.
    pub fn ambiguous(&self) -> bool {
        let mut targets = self.preferred.iter().filter_map(|c| match c.target {
            Target::Resolved { node } => Some(node),
            Target::Unresolved { .. } => None,
        });
        targets
            .next()
            .is_some_and(|first| targets.any(|node| node != first))
    }
}

impl<'g> Scenario<'g> {
    /// Select a reachable subgraph. Ties stay visible and no certainty is promoted.
    /// The full scenario retains the continuations of lower-priority alternatives.
    pub fn main_path(&self) -> Vec<PathStep<'g>> {
        let mut outgoing: HashMap<_, Vec<PathStep<'g>>> = HashMap::new();
        let mut calls = HashMap::new();
        for &edge in &self.edges {
            let Record::Execution {
                source,
                location,
                kind,
                evidence,
                certainty,
                target,
                ..
            } = edge
            else {
                continue;
            };
            let steps = outgoing.entry(source).or_default();
            // Deliveries, callbacks and control edges can share a span without competing.
            let index = if matches!(kind, TransitionKind::Call) {
                *calls.entry((source, location)).or_insert(steps.len())
            } else {
                steps.len()
            };
            if index == steps.len() {
                let conditions = evidence
                    .iter()
                    .filter(|e| {
                        matches!(
                            e.kind,
                            EvidenceKind::CallbackBinding
                                | EvidenceKind::GuardPassed
                                | EvidenceKind::IfTrue
                                | EvidenceKind::IfFalse
                                | EvidenceKind::SwitchCase
                        ) && matches!(kind, TransitionKind::Call | TransitionKind::InvokeCallback)
                    })
                    .collect();
                steps.push(PathStep {
                    source,
                    location,
                    conditions,
                    preferred: Vec::new(),
                    alternatives: Vec::new(),
                });
            }
            steps[index].add(Candidate {
                edge,
                target,
                reason: Reason::classify(kind, certainty, evidence),
            });
        }

        let mut path = Vec::new();
        let mut queue = VecDeque::from([self.entry]);
        let mut seen = HashSet::from([self.entry]);
        while let Some(source) = queue.pop_front() {
            for step in outgoing.remove(source).unwrap_or_default() {
                for candidate in &step.preferred {
                    if let Target::Resolved { node } = candidate.target {
                        if seen.insert(node) {
                            queue.push_back(node);
                        }
                    }
                }
                path.push(step);
            }
        }
        path
    }
}
