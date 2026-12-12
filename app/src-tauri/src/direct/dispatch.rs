//
//  dispatch.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::*;

#[derive(Deserialize)]
pub(super) struct Assignment {
    start_byte: u64,
    end_byte: u64,
    value_byte: Option<u64>,
}

#[derive(Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
pub(super) enum Observation {
    Receiver {
        block: i64,
        name: String,
        call_byte: u64,
    },
    Local {
        block: i64,
        name: String,
        initialized: bool,
        #[serde(flatten)]
        assignment: Assignment,
    },
    Choice {
        block: i64,
        name: String,
        condition: String,
        alternatives: [Assignment; 2],
    },
}

type LocalKey = (i64, String);
#[derive(Default)]
pub(super) struct Locals {
    receivers: HashMap<u64, LocalKey>,
    declarations: HashMap<LocalKey, (bool, Assignment)>,
    choices: HashMap<LocalKey, (String, [Assignment; 2])>,
}

pub(super) struct Binding {
    pub usr: String,
    pub evidence: Evidence,
}

impl Locals {
    pub fn receiver(&mut self, pos: u64, block: i64, name: &str) {
        self.receivers.insert(pos, (block, name.into()));
    }

    pub fn add(&mut self, fact: Observation) {
        match fact {
            Observation::Receiver {
                block,
                name,
                call_byte,
            } => {
                self.receivers.insert(call_byte, (block, name));
            }
            Observation::Local {
                block,
                name,
                initialized,
                assignment,
            } => {
                self.declarations
                    .insert((block, name), (initialized, assignment));
            }
            Observation::Choice {
                block,
                name,
                condition,
                alternatives,
            } => {
                self.choices
                    .insert((block, name), (condition, alternatives));
            }
        }
    }

    pub fn bindings(
        &self,
        anchor: u64,
        call: &Location,
        text: &str,
        index: &HashMap<(Role, u64), Option<Symbol>>,
    ) -> Option<Vec<Binding>> {
        let key = self.receivers.get(&anchor)?;
        let (initialized, decl) = self.declarations.get(key)?;
        if decl.end_byte > call.start_byte {
            return None;
        }
        let (assignments, condition): (&[Assignment], Option<&str>) = if *initialized {
            (std::slice::from_ref(decl), None)
        } else {
            let (condition, choices) = self.choices.get(key)?;
            (choices, Some(condition))
        };
        // A missing type on either branch must never strengthen the other one.
        assignments
            .iter()
            .enumerate()
            .map(|(branch, a)| {
                let pos = a.value_byte?;
                if a.start_byte < decl.start_byte
                    || a.end_byte > call.start_byte
                    || !(a.start_byte..a.end_byte).contains(&pos)
                {
                    return None;
                }
                let ty = index.get(&(Role::TypeReference, pos))?.as_ref()?;
                let detail = text.get(a.start_byte as usize..a.end_byte as usize)?;
                let detail = match condition {
                    Some(test) => format!("if {test} ({}) → {detail} → {}", branch == 0, ty.usr),
                    None => format!("{detail} → {}", ty.usr),
                };
                Some(Binding {
                    usr: ty.usr.clone(),
                    evidence: Evidence {
                        kind: EvidenceKind::ReceiverBinding,
                        detail,
                        location: Location {
                            start_byte: a.start_byte,
                            end_byte: a.end_byte,
                            ..call.clone()
                        },
                    },
                })
            })
            .collect()
    }
}

#[derive(Default)]
pub(super) struct Dispatch {
    owners: HashMap<NodeId, NodeId>,
    extensions: HashMap<NodeId, NodeId>,
    methods: HashMap<NodeId, (String, Location)>,
    implementations: HashMap<NodeId, Vec<NodeId>>,
}

impl Dispatch {
    pub fn new(records: &[Record]) -> Self {
        let mut result = Self::default();
        for row in records {
            match row {
                Record::Node {
                    id,
                    kind: NodeKind::Method,
                    identity,
                    declaration: Some(loc),
                    ..
                } => {
                    result
                        .methods
                        .insert(id.clone(), (identity.clone(), loc.clone()));
                }
                Record::Structural {
                    source,
                    target,
                    kind: StructuralKind::Declares,
                } => {
                    result.owners.insert(target.clone(), source.clone());
                }
                Record::Structural {
                    source,
                    target,
                    kind: StructuralKind::Extends,
                } => {
                    result.extensions.insert(source.clone(), target.clone());
                }
                _ => {}
            }
        }
        result
    }

    pub fn owned_by(&self, method: &NodeId, usr: &str, builder: &Builder) -> bool {
        self.owners.get(method).is_some_and(|owner| {
            builder.definitions.get(usr).and_then(Option::as_ref)
                == Some(self.extensions.get(owner).unwrap_or(owner))
        })
    }

    pub fn requirement(&self, id: &NodeId, protocols: &HashSet<NodeId>) -> bool {
        self.owners
            .get(id)
            .is_some_and(|owner| protocols.contains(owner))
    }

    pub fn register(&mut self, base: &NodeId, implementation: &NodeId) {
        let candidates = self.implementations.entry(base.clone()).or_default();
        if !candidates.contains(implementation) {
            candidates.push(implementation.clone());
        }
    }

    pub fn resolve(
        &self,
        base: &NodeId,
        call: &Call,
        common: &[Evidence],
        builder: &Builder,
    ) -> Option<Vec<Record>> {
        let protocol = self.requirement(base, &builder.protocols);
        let candidates = self.implementations.get(base)?;
        let mut selected: Vec<(&NodeId, Vec<Evidence>)> = Vec::new();
        if let Some(bindings) = &call.bindings {
            for binding in bindings {
                let ty = builder.definitions.get(&binding.usr)?.as_ref()?;
                let mut matching = candidates.iter().filter(|id| {
                    self.owners
                        .get(*id)
                        .is_some_and(|owner| self.extensions.get(owner).unwrap_or(owner) == ty)
                });
                let method = matching.next()?;
                if matching.next().is_some() {
                    return None;
                }
                if let Some((_, sites)) = selected.iter_mut().find(|(id, _)| *id == method) {
                    sites.push(binding.evidence.clone());
                } else {
                    selected.push((method, vec![binding.evidence.clone()]));
                }
            }
        } else if protocol {
            selected.extend(candidates.iter().map(|id| (id, Vec::new())));
        } else {
            return None;
        }
        let established = selected.len() == 1 && call.bindings.is_some();
        selected
            .into_iter()
            .map(|(id, sites)| {
                let (usr, location) = self.methods.get(id)?;
                let mut evidence = common.to_vec();
                evidence.extend(sites);
                evidence.push(Evidence {
                    kind: if protocol {
                        EvidenceKind::ProtocolConformance
                    } else {
                        EvidenceKind::Index
                    },
                    detail: if protocol {
                        format!("Реализация требования протокола: {usr}")
                    } else {
                        format!("Переопределение: {usr}")
                    },
                    location: location.clone(),
                });
                Some(Record::Execution {
                    source: call.source.clone(),
                    target: Target::Resolved { node: id.clone() },
                    kind: TransitionKind::Call,
                    location: call.location.clone(),
                    evidence,
                    certainty: if established {
                        Certainty::Established
                    } else {
                        Certainty::Possible
                    },
                    external_implementation: false,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_branch_type_cannot_prove_a_single_receiver() {
        let mut locals = Locals::default();
        let assignment = |start_byte, end_byte, value_byte| Assignment {
            start_byte,
            end_byte,
            value_byte,
        };
        locals.add(Observation::Local {
            block: 0,
            name: "x".into(),
            initialized: false,
            assignment: assignment(0, 5, None),
        });
        locals.add(Observation::Choice {
            block: 0,
            name: "x".into(),
            condition: "a".into(),
            alternatives: [assignment(14, 19, Some(16)), assignment(29, 34, Some(31))],
        });
        locals.add(Observation::Receiver {
            block: 0,
            name: "x".into(),
            call_byte: 39,
        });
        let call = Location {
            file: "test.swift".into(),
            revision: "v1".into(),
            start_byte: 37,
            end_byte: 42,
        };
        let text = "let x; if a { x=B() } else { x=C() };x.f()";
        let symbol = |name: &str| {
            Some(Symbol {
                name: name.to_owned(),
                usr: name.to_owned(),
                dynamic: false,
            })
        };
        let mut index = HashMap::from([((Role::TypeReference, 16), symbol("B"))]);
        assert!(locals.bindings(39, &call, text, &index).is_none());
        index.insert((Role::TypeReference, 31), symbol("C"));
        let bindings = locals.bindings(39, &call, text, &index).unwrap();
        assert_eq!(bindings.len(), 2);
        assert!(bindings[0].evidence.detail.contains("x=B()"));
        assert!(bindings[1].evidence.detail.contains("x=C()"));
    }
}
