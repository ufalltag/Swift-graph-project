//
//  callbacks.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::*;

#[derive(Deserialize)]
pub(super) struct Assignment {
    pub name: String,
    pub block: i64,
    pub property_byte: u64,
    pub closure_byte: u64,
    start_byte: u64,
}

#[derive(Default)]
pub(super) struct Callbacks {
    by_property: HashMap<String, Vec<(NodeId, Vec<Evidence>)>>,
}

impl Callbacks {
    pub fn register(
        &mut self,
        assignment: Assignment,
        endpoints: (&NodeId, &NodeId),
        span: &Location,
        locals: &dispatch::Locals,
        index: &HashMap<(Role, u64), Option<Symbol>>,
        text: &str,
    ) -> Option<Record> {
        let (owner, closure) = endpoints;
        if !(assignment.start_byte..span.start_byte).contains(&assignment.property_byte) {
            return None;
        }
        let property = index
            .get(&(Role::PropertyReference, assignment.property_byte))?
            .as_ref()?;
        let location = Location {
            start_byte: assignment.start_byte,
            ..span.clone()
        };
        let lhs = text.get(assignment.start_byte as usize..span.start_byte as usize)?;
        let bindings = locals.bindings(assignment.property_byte, &location, text, index)?;
        let [binding] = bindings.as_slice() else {
            return None;
        };
        let evidence = vec![
            binding.evidence.clone(),
            Evidence {
                kind: EvidenceKind::CallbackBinding,
                detail: format!(
                    "Если self — экземпляр {} и действует присваивание {}… ({})",
                    assignment.name,
                    lhs.trim(),
                    property.usr
                ),
                location: location.clone(),
            },
        ];
        self.by_property
            .entry(property.usr.clone())
            .or_default()
            .push((closure.clone(), evidence.clone()));
        Some(Record::Execution {
            source: owner.clone(),
            target: Target::Resolved {
                node: closure.clone(),
            },
            kind: TransitionKind::RegisterCallback,
            location,
            evidence,
            certainty: Certainty::Established,
            external_implementation: false,
        })
    }

    pub fn invocations(&self, call: &Call, common: &[Evidence]) -> Option<Vec<Record>> {
        let usr = call.property.as_ref()?;
        let assignments = self.by_property.get(usr)?;
        Some(
            assignments
                .iter()
                .map(|(closure, binding)| {
                    let mut evidence = common.to_vec();
                    evidence.push(Evidence {
                        kind: EvidenceKind::Index,
                        detail: format!("property USR {usr}"),
                        location: call.location.clone(),
                    });
                    evidence.extend_from_slice(binding);
                    Record::Execution {
                        source: call.source.clone(),
                        target: Target::Resolved {
                            node: closure.clone(),
                        },
                        kind: TransitionKind::InvokeCallback,
                        location: call.location.clone(),
                        evidence,
                        certainty: Certainty::Possible,
                        external_implementation: false,
                    }
                })
                .collect(),
        )
    }
}
