//
//  graph.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::BufRead};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub file: String,
    pub revision: String,
    pub start_byte: u64,
    pub end_byte: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Module,
    Folder,
    File,
    Type,
    Protocol,
    Extension,
    Method,
    Closure,
    Event,
    ExternalOperation,
    LoopHeader,
    LoopBody,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StructuralKind {
    Contains,
    Declares,
    DependsOn,
    Inherits,
    Extends,
    ConformsTo,
    Overrides,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    Call,
    RegisterCallback,
    InvokeCallback,
    AsyncStart,
    EventDelivery,
    PublishEvent,
    LoopEnter,
    LoopIteration,
    LoopBack,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Certainty {
    Established,
    Possible,
    Unresolved,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Resolved { node: NodeId },
    Unresolved { reference: String, reason: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    Syntax,
    Index,
    ReceiverBinding,
    ProtocolConformance,
    ApiContract,
    CallbackArgument,
    Await,
    AfterAwait,
    CallbackBinding,
    GuardPassed,
    IfTrue,
    IfFalse,
    SwitchCase,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub kind: EvidenceKind,
    pub detail: String,
    pub location: Location,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiDescription {
    pub summary: String,
    pub sdk: String,
    pub path: String,
    pub line: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case", deny_unknown_fields)]
pub enum Record {
    Node {
        id: NodeId,
        module: String,
        identity: String,
        name: String,
        kind: NodeKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        declaration: Option<Location>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api: Option<ApiDescription>,
    },
    Structural {
        source: NodeId,
        target: NodeId,
        kind: StructuralKind,
    },
    Execution {
        source: NodeId,
        target: Target,
        kind: TransitionKind,
        location: Location,
        evidence: Vec<Evidence>,
        certainty: Certainty,
        external_implementation: bool,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub version: u32,
    pub payload: Record,
}

/// Validated snapshot. Records can be inspected but not mutated after validation.
#[derive(Debug)]
pub struct Graph {
    records: Vec<Envelope>,
}
impl Graph {
    pub fn records(&self) -> &[Envelope] {
        &self.records
    }
}

#[derive(Debug)]
pub struct ReadError {
    pub line: usize,
    pub message: String,
}
impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "JSONL line {}: {}", self.line, self.message)
    }
}
impl std::error::Error for ReadError {}

fn location_valid(value: &Location) -> bool {
    !value.file.trim().is_empty()
        && !value.revision.trim().is_empty()
        && value.start_byte < value.end_byte
}

/// Reads one versioned record per nonempty line; forward references are supported.
/// No partial graph is returned on malformed input or invalid references.
pub fn read_json_lines(reader: impl BufRead) -> Result<Graph, ReadError> {
    validate(reader.lines().enumerate().map(|(index, line)| {
        let error = |message| ReadError {
            line: index + 1,
            message,
        };
        let line = line.map_err(|e| error(e.to_string()))?;
        serde_json::from_str(&line).map_err(|e| error(e.to_string()))
    }))
}

pub(crate) fn validate(
    input: impl Iterator<Item = Result<Envelope, ReadError>>,
) -> Result<Graph, ReadError> {
    let mut records = Vec::new();
    let mut ids = HashSet::new();
    let mut identities = HashSet::new();
    for (index, envelope) in input.enumerate() {
        let envelope = envelope?;
        let error = |message| ReadError {
            line: index + 1,
            message,
        };
        if envelope.version != 1 {
            return Err(error("unsupported version".into()));
        }
        if let Record::Node {
            id,
            module,
            identity,
            name,
            ..
        } = &envelope.payload
        {
            if [id.0.as_str(), module, identity, name]
                .iter()
                .any(|s| s.trim().is_empty())
                || !ids.insert(id.clone())
                || !identities.insert((module.clone(), identity.clone()))
            {
                return Err(error("empty or duplicate node identity".into()));
            }
        }
        records.push(envelope);
    }
    if records.is_empty() {
        return Err(ReadError {
            line: 1,
            message: "empty stream".into(),
        });
    }
    for (index, envelope) in records.iter().enumerate() {
        let valid = match &envelope.payload {
            Record::Node {
                declaration,
                api,
                kind,
                ..
            } => {
                declaration.as_ref().is_none_or(location_valid)
                    && api.as_ref().is_none_or(|a| {
                        matches!(kind, NodeKind::ExternalOperation)
                            && a.line > 0
                            && [&a.summary, &a.sdk, &a.path]
                                .iter()
                                .all(|v| !v.trim().is_empty())
                            && std::path::Path::new(&a.path)
                                .components()
                                .all(|c| matches!(c, std::path::Component::Normal(_)))
                    })
            }
            Record::Structural { source, target, .. } => {
                ids.contains(source) && ids.contains(target)
            }
            Record::Execution {
                source,
                target,
                location,
                evidence,
                certainty,
                ..
            } => {
                let target_valid = match target {
                    Target::Resolved { node } => {
                        ids.contains(node) && *certainty != Certainty::Unresolved
                    }
                    Target::Unresolved { reference, reason } => {
                        !reference.trim().is_empty()
                            && !reason.trim().is_empty()
                            && *certainty == Certainty::Unresolved
                    }
                };
                ids.contains(source)
                    && target_valid
                    && location_valid(location)
                    && !evidence.is_empty()
                    && evidence
                        .iter()
                        .all(|e| !e.detail.trim().is_empty() && location_valid(&e.location))
            }
        };
        if !valid {
            return Err(ReadError {
                line: index + 1,
                message: "invalid reference, evidence, location or certainty".into(),
            });
        }
    }
    Ok(Graph { records })
}
