//
//  verification.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-26.
//

use super::{Draft, Error, Fragment, NodeId, Store, Transition};
use crate::graph::{Certainty, Evidence, EvidenceKind, Location};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

/// Kept locally. Model input can omit or clip evidence, so it cannot be the authority.
#[derive(Serialize)]
pub(super) struct Edge {
    pub source: NodeId,
    pub target: Option<NodeId>,
    pub certainty: Certainty,
    pub location: Location,
    pub evidence: Vec<Evidence>,
    pub call: bool,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Status {
    target: Certainty,
    path: Certainty,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bound {
    snapshot: i64,
    entry: NodeId,
    scope: String,
    status: BTreeMap<i64, Status>,
    draft: Draft,
}

/// Can only be constructed through Fragment verification, including after decoding.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Explanation(Bound);

impl Explanation {
    pub fn restore(
        db: &std::path::Path,
        snapshot: i64,
        entry: &NodeId,
    ) -> Result<Option<Self>, Error> {
        let Some(bytes) = Store::open_read_only(db)?.explanation(snapshot, entry)? else {
            return Ok(None);
        };
        let bound: Bound = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
        let fragment = Fragment::prepare(
            db.to_owned(),
            snapshot,
            entry.clone(),
            bound.status.into_keys().collect(),
        )?;
        fragment.recheck(&bytes).map(Some)
    }

    pub fn save(&self, db: &std::path::Path) -> Result<(), Error> {
        let b = &self.0;
        // The database or its sources may have changed during generation.
        let fragment = Fragment::prepare(
            db.to_owned(),
            b.snapshot,
            b.entry.clone(),
            b.status.keys().copied().collect(),
        )?;
        fragment.recheck(&serde_json::to_vec(self).map_err(|_| Error::Invalid)?)?;
        Ok(Store::open(db)?.save_explanation(b.snapshot, &b.entry, self)?)
    }

    pub fn draft(&self) -> &Draft {
        &self.0.draft
    }

    pub fn certainty(&self, edge: i64) -> Option<(Certainty, Certainty)> {
        self.0.status.get(&edge).map(|s| (s.target, s.path))
    }
}

impl Fragment {
    pub fn entry(&self) -> &NodeId {
        &self.entry
    }

    /// Independent of generation and its result. Store checks the file revision.
    pub fn call_line(&self, edge: i64) -> Result<(usize, String), Error> {
        if !self.basis.contains_key(&edge) {
            return Err(Error::Invalid);
        }
        Ok(Store::open_read_only(&self.db)?.call_line(self.snapshot, edge)?)
    }

    fn scope(&self) -> Result<String, Error> {
        let bytes = serde_json::to_vec(&(
            &self.db,
            self.snapshot,
            &self.entry,
            &self.basis,
            &self.facts,
        ))
        .map_err(|_| Error::Invalid)?;
        Ok(crate::store::revision(&bytes))
    }

    /// A later resolved call cannot turn a possible prefix into a guaranteed path.
    fn status(&self) -> BTreeMap<i64, Status> {
        let mut uncertain = HashSet::new();
        loop {
            let count = uncertain.len();
            for e in self.basis.values() {
                if e.certainty == Certainty::Possible || uncertain.contains(&e.source) {
                    uncertain.extend(e.target.iter());
                }
            }
            if uncertain.len() == count {
                break;
            }
        }
        self.basis
            .iter()
            .map(|(&id, e)| {
                let path = match e.certainty {
                    Certainty::Established if uncertain.contains(&e.source) => Certainty::Possible,
                    other => other,
                };
                (
                    id,
                    Status {
                        target: e.certainty,
                        path,
                    },
                )
            })
            .collect()
    }

    pub fn recheck(&self, bytes: &[u8]) -> Result<Explanation, Error> {
        let bound: Bound = serde_json::from_slice(bytes).map_err(|_| Error::Invalid)?;
        if bound.snapshot != self.snapshot
            || bound.entry != self.entry
            || bound.scope != self.scope()?
            || bound.status != self.status()
        {
            return Err(Error::Invalid);
        }
        self.verify(bound.draft)
    }

    pub(crate) fn verify(&self, draft: Draft) -> Result<Explanation, Error> {
        let draft = self.check_draft(draft)?;
        let outline = self.context()["outline"].take();
        if draft.start != self.entry.0
            || self.basis.is_empty()
            || draft.steps.len() != outline["steps"].as_array().ok_or(Error::Invalid)?.len()
            || draft.transitions.len()
                != outline["transitions"]
                    .as_array()
                    .ok_or(Error::Invalid)?
                    .len()
            || claims_guarantee(&draft.boundary)
        {
            return Err(Error::Invalid);
        }
        let mut ids = HashSet::new();
        for step in &draft.steps {
            let expected = json!({"id":step.id,"nodes":step.nodes,"operations":step.operations});
            if !ids.insert(&step.id)
                || claims_guarantee(&step.title)
                || !outline["steps"]
                    .as_array()
                    .ok_or(Error::Invalid)?
                    .contains(&expected)
            {
                return Err(Error::Invalid);
            }
        }
        for t in &draft.transitions {
            let edge = self.basis.get(&t.edge).ok_or(Error::Invalid)?;
            let expected = outline["transitions"]
                .as_array()
                .ok_or(Error::Invalid)?
                .iter()
                .find(|row| row["edge"] == t.edge)
                .ok_or(Error::Invalid)?;
            let label = t.condition.to_lowercase().replace('ё', "е");
            let row = self
                .facts
                .iter()
                .find(|f| f["edge"] == t.edge)
                .and_then(|f| f["Номер строки"].as_u64());
            if row.is_some_and(|number| !matches_row(&label, number))
                || (expected["Начало условия"].is_string()
                    && !label.split_whitespace().any(|w| w == "не"))
                || expected["from"] != t.from
                || expected["to"] != json!(t.to)
                || expected["evidence"] != json!(t.evidence)
                || claims_guarantee(&t.condition)
                || (!t.evidence.is_empty() && t.condition.trim().is_empty())
                || !contains_node(&draft, &t.from, &edge.source)
                || !match (&t.to, &edge.target) {
                    (Some(id), Some(node)) => contains_node(&draft, id, node),
                    (None, None) => edge.certainty == Certainty::Unresolved,
                    _ => false,
                }
            {
                return Err(Error::Invalid);
            }
        }
        self.check_choices(&draft)?;
        Ok(Explanation(Bound {
            snapshot: self.snapshot,
            entry: self.entry.clone(),
            scope: self.scope()?,
            status: self.status(),
            draft,
        }))
    }
}

fn contains_node(draft: &Draft, id: &str, node: &NodeId) -> bool {
    draft
        .steps
        .iter()
        .any(|s| s.id == id && s.nodes.contains(node))
}

// Conservative wording guard. The structured status remains authoritative.
fn claims_guarantee(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("100%")
        || lower.split(|c: char| !c.is_alphabetic()).any(|word| {
            word.starts_with("гарантир")
                || matches!(
                    word,
                    "обязательно"
                        | "непременно"
                        | "всегда"
                        | "точно"
                        | "неизбежно"
                        | "безусловно"
                        | "наверняка"
                )
        })
}

// The prompt numbers table rows from one. Accept digits or Russian ordinals.
fn matches_row(label: &str, expected: u64) -> bool {
    let ordinals = [
        "первая",
        "вторая",
        "третья",
        "четвертая",
        "пятая",
        "шестая",
        "седьмая",
        "восьмая",
        "девятая",
        "десятая",
    ];
    let mut numbers = label
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| {
            word.parse::<u64>().ok().or_else(|| {
                ordinals
                    .iter()
                    .position(|&s| s == word)
                    .map(|i| i as u64 + 1)
            })
        });
    numbers.next() == Some(expected) && numbers.next().is_none()
}

fn opposite(a: &Edge, b: &Edge) -> bool {
    if a.source != b.source {
        return false;
    }
    a.evidence.iter().any(|left| {
        b.evidence.iter().any(|right| {
            use EvidenceKind::*;
            match (&left.kind, &right.kind) {
                (IfTrue, IfFalse) | (IfFalse, IfTrue) => {
                    left.location == right.location && left.detail == right.detail
                }
                (ReceiverBinding, ReceiverBinding) if a.location == b.location => {
                    let x = left.detail.split_once(" → ").map(|p| p.0);
                    let y = right.detail.split_once(" → ").map(|p| p.0);
                    matches!((x,y),(Some(x),Some(y)) if x!=y && x.starts_with("if ")
                    && (x.replace(" (true)", " (false)")==y || y.replace(" (true)", " (false)")==x))
                }
                _ => false,
            }
        })
    })
}

impl Fragment {
    fn check_choices(&self, draft: &Draft) -> Result<(), Error> {
        let mut pairs = Vec::new();
        for (i, a) in draft.transitions.iter().enumerate() {
            for b in &draft.transitions[i + 1..] {
                if a.from == b.from && opposite(&self.basis[&a.edge], &self.basis[&b.edge]) {
                    pairs.push((a, b));
                }
            }
        }
        for choice in &draft.choices {
            let index = pairs
                .iter()
                .position(|(a, b)| {
                    choice.at == a.from
                        && (choice.alternatives == [a.edge, b.edge]
                            || choice.alternatives == [b.edge, a.edge])
                })
                .ok_or(Error::Invalid)?;
            let (a, b) = pairs.swap_remove(index);
            let inputs: Vec<_> = draft
                .transitions
                .iter()
                .filter(|t| t.to.as_ref() == Some(&choice.at))
                .collect();
            if match choice.input {
                Some(id) => !inputs.iter().any(|t| t.edge == id),
                None => !inputs.is_empty(),
            } {
                return Err(Error::Invalid);
            }
            let first = &self.basis[&a.edge];
            let second = &self.basis[&b.edge];
            let after = first.location.end_byte.max(second.location.end_byte);
            let tails: Vec<_> = draft
                .transitions
                .iter()
                .filter(|t| {
                    let e = &self.basis[&t.edge];
                    t.from == choice.at
                        && e.call
                        && e.source == first.source
                        && t.evidence.is_empty()
                        && e.location.file == first.location.file
                        && e.location.start_byte >= after
                })
                .collect();
            if match choice.continuation {
                Some(id) => !tails.iter().any(|t| t.edge == id),
                None => !tails.is_empty(),
            } {
                return Err(Error::Invalid);
            }
            if a.condition.trim() == b.condition.trim() {
                return Err(Error::Invalid);
            }
            for t in [a, b] {
                self.check_polarity(t, choice.input)?;
            }
        }
        if !pairs.is_empty() {
            return Err(Error::Invalid);
        }
        Ok(())
    }

    fn check_polarity(&self, t: &Transition, input: Option<i64>) -> Result<(), Error> {
        let label = t.condition.to_lowercase().replace('ё', "е");
        let from_switch = self.facts.iter().any(|f| {
            f["edge"] == json!(input) && f["code"].as_str().is_some_and(|s| s.contains(".isOn"))
        });
        for proof in &self.basis[&t.edge].evidence {
            let positive = match proof.kind {
                EvidenceKind::IfTrue => true,
                EvidenceKind::IfFalse => false,
                EvidenceKind::ReceiverBinding if proof.detail.contains(" (true) → ") => true,
                EvidenceKind::ReceiverBinding if proof.detail.contains(" (false) → ") => false,
                _ => continue,
            };
            if from_switch {
                let expected = if positive {
                    "включен"
                } else {
                    "выключен"
                };
                if !label.contains(expected)
                    || label.contains("не включен")
                    || label.contains("не выключен")
                {
                    return Err(Error::Invalid);
                }
            } else if proof.detail.starts_with("let ")
                && (label.contains("не задан")
                    || label.contains("отсутств")
                    || label
                        .split(|c: char| !c.is_alphabetic())
                        .any(|w| w == "нет")
                    || label.contains("не назначен"))
                    == positive
            {
                return Err(Error::Invalid);
            }
        }
        Ok(())
    }
}
