//
//  direct.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

mod callbacks;
mod dispatch;
mod events;
mod external;

use crate::{graph::*, store::revision};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::BufRead,
    path::Path,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Graph(#[from] ReadError),
    #[error("Некорректные данные symbols: {0}")]
    Invalid(String),
}

/// One symbols stream per source and build target. Target keys must be unique
/// across projects even when Swift module names coincide.
pub struct Input<R> {
    pub target: String,
    pub module: String,
    pub facts: R,
}

#[derive(Deserialize)]
struct Row {
    version: u32,
    payload: Payload,
}
#[derive(Deserialize)]
struct Payload {
    file: String,
    revision: String,
    #[serde(flatten)]
    fact: ObservationOrFact,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum ObservationOrFact {
    Fact(Fact),
    Observation(dispatch::Observation),
}
#[derive(Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
enum Fact {
    CallbackAssignment(callbacks::Assignment),
    Syntax {
        kind: String,
        name: String,
        start_byte: u64,
        end_byte: u64,
        anchor_byte: u64,
        invocation: Option<events::Invocation>,
    },
    Index {
        module: String,
        name: String,
        usr: String,
        role: Role,
        line: usize,
        utf8_column: usize,
        dynamic: bool,
        implicit: bool,
    },
    Relation {
        module: String,
        kind: Relation,
        usr: String,
        related: String,
    },
    Diagnostic {
        message: String,
    },
}
#[derive(Deserialize, Hash, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Role {
    PropertyReference,
    MethodReference,
    TypeReference,
    Definition,
    Call,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Relation {
    ExtendedBy,
    BaseOf,
    OverrideOf,
}

#[derive(PartialEq)]
struct Symbol {
    name: String,
    usr: String,
    dynamic: bool,
}
struct Call {
    property: Option<String>,
    context: Vec<Evidence>,
    bindings: Option<Vec<dispatch::Binding>>,
    source: NodeId,
    location: Location,
    reference: String,
    symbol: Option<Symbol>,
    reason: String,
}
#[derive(Default)]
struct Builder {
    callbacks: callbacks::Callbacks,
    records: Vec<Record>,
    definitions: HashMap<String, Option<NodeId>>,
    protocols: HashSet<NodeId>,
    methods: HashSet<NodeId>,
    relations: Vec<(Relation, String, String)>,
    calls: Vec<Call>,
}

pub fn build(
    root: &Path,
    inputs: impl IntoIterator<Item = Input<impl BufRead>>,
) -> Result<Graph, Error> {
    let root = root.canonicalize()?;
    let mut builder = Builder::default();
    for input in inputs {
        builder.add_file(&root, input)?;
    }
    builder.finish()
}

fn offset(text: &str, starts: &[usize], line: usize, column: usize) -> Result<u64, Error> {
    let pos = line
        .checked_sub(1)
        .and_then(|i| starts.get(i))
        .and_then(|start| start.checked_add(column.checked_sub(1)?))
        .filter(|&p| {
            p < starts.get(line).copied().unwrap_or(text.len()) && text.is_char_boundary(p)
        });
    pos.map(|p| p as u64)
        .ok_or_else(|| Error::Invalid(format!("{line}:{column}")))
}

impl Builder {
    fn add_file(&mut self, root: &Path, input: Input<impl BufRead>) -> Result<(), Error> {
        let rows = input
            .facts
            .lines()
            .map(|line| Ok(serde_json::from_str::<Row>(&line?)?))
            .collect::<Result<Vec<_>, Error>>()?;
        let first = &rows
            .first()
            .ok_or_else(|| Error::Invalid("пустой поток".into()))?
            .payload;
        let path = Path::new(&first.file).canonicalize()?;
        let file = path
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| Error::Invalid(first.file.clone()))?
            .to_owned();
        let text = fs::read_to_string(path)?;
        let revision = revision(text.as_bytes());
        if rows.iter().any(|r| {
            r.version != 1 || r.payload.file != first.file || r.payload.revision != revision
        }) {
            return Err(Error::Invalid(file));
        }
        let starts: Vec<_> = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let mut boundaries = external::Boundaries::new(&input.target);
        let mut events = events::Events::default();
        let mut locals = dispatch::Locals::default();
        let mut index = HashMap::new();
        let mut syntax = Vec::new();
        let mut assignments = HashMap::new();
        let mut diagnostic = "Нет однозначной записи вызова в индексе".to_owned();
        for row in rows {
            let fact = match row.payload.fact {
                ObservationOrFact::Observation(o) => {
                    locals.add(o);
                    continue;
                }
                ObservationOrFact::Fact(f) => f,
            };
            match fact {
                Fact::CallbackAssignment(a) => {
                    locals.receiver(a.property_byte, a.block, &a.name);
                    assignments.insert(a.closure_byte, a);
                }
                Fact::Index {
                    module,
                    role,
                    name,
                    usr,
                    line,
                    utf8_column,
                    dynamic,
                    implicit,
                } if module == input.module && (!implicit || usr == events::DELEGATE) => {
                    let key = (role, offset(&text, &starts, line, utf8_column)?);
                    let symbol = Symbol { name, usr, dynamic };
                    index
                        .entry(key)
                        .and_modify(|old: &mut Option<Symbol>| {
                            if old.as_ref() != Some(&symbol) {
                                *old = None;
                            }
                        })
                        .or_insert(Some(symbol));
                }
                Fact::Relation {
                    module,
                    kind,
                    usr,
                    related,
                } if module == input.module => {
                    if matches!(kind, Relation::OverrideOf) {
                        events.framework_method(&usr, &related);
                    }
                    self.relations.push((kind, usr, related));
                }
                Fact::Syntax {
                    kind,
                    name,
                    start_byte,
                    end_byte,
                    anchor_byte,
                    invocation,
                } => {
                    syntax.push((start_byte, end_byte, anchor_byte, kind, name, invocation));
                }
                Fact::Diagnostic { message } => diagnostic = message,
                _ => {}
            }
        }
        let file_id = self.node(
            &input.target,
            format!("file:{file}"),
            file.clone(),
            NodeKind::File,
            None,
            None,
        );
        syntax.sort_by_key(|s| (s.0, std::cmp::Reverse(s.1)));
        let mut scopes: Vec<(u64, NodeId)> = vec![(u64::MAX, file_id)];
        for (start_byte, end_byte, anchor, kind, name, invocation) in syntax {
            let span = text
                .get(start_byte as usize..end_byte as usize)
                .filter(|_| (start_byte..end_byte).contains(&anchor))
                .ok_or_else(|| Error::Invalid(file.clone()))?;
            let location = Location {
                file: file.clone(),
                revision: revision.clone(),
                start_byte,
                end_byte,
            };
            while scopes.last().is_some_and(|s| s.0 <= start_byte) {
                scopes.pop();
            }
            let (_, parent) = scopes
                .last()
                .filter(|s| end_byte <= s.0)
                .ok_or_else(|| Error::Invalid(file.clone()))?;
            let node_kind = match kind.as_str() {
                "classDecl" | "structDecl" | "enumDecl" | "actorDecl" | "typeAliasDecl" => {
                    NodeKind::Type
                }
                "forStmt" => {
                    self.for_loop(&input.target, parent, location, anchor, span)?;
                    continue;
                }
                "protocolDecl" => NodeKind::Protocol,
                "extensionDecl" => NodeKind::Extension,
                "functionDecl" | "initializerDecl" | "deinitializerDecl" => NodeKind::Method,
                "closureExpr" => NodeKind::Closure,
                "functionCallExpr" | "sequenceExpr" => {
                    let symbol = index.remove(&(Role::Call, anchor)).flatten();
                    let mut invocation = invocation.unwrap_or_default();
                    if symbol
                        .as_ref()
                        .is_some_and(|s| s.usr == events::NOTIFICATION_NAME)
                    {
                        events.name(parent, &location, &invocation);
                    }
                    if let Some(api) = symbol.as_ref().filter(|s| events::recognized(&s.usr)) {
                        invocation.resolve_selector(&index);
                        let conditions = invocation.conditions(&location, &text)?;
                        events.site(parent, &location, api, invocation, conditions);
                        continue;
                    }
                    if kind == "sequenceExpr" {
                        continue;
                    }

                    let context = boundaries.context(parent, &location, &invocation, &text)?;
                    if let Some(api) = symbol.as_ref().and_then(|s| external::contract(&s.usr)) {
                        boundaries.register(self, parent, &location, api, invocation, context);
                        continue;
                    }
                    let property = invocation
                        .self_property_byte
                        .and_then(|pos| index.get(&(Role::PropertyReference, pos))?.as_ref())
                        .map(|symbol| symbol.usr.clone());
                    self.calls.push(Call {
                        property,
                        bindings: locals.bindings(anchor, &location, &text, &index),
                        source: parent.clone(),
                        location,
                        reference: span.into(),
                        symbol,
                        context,
                        reason: diagnostic.clone(),
                    });
                    continue;
                }
                _ => continue,
            };
            let definition = index.remove(&(Role::Definition, anchor)).flatten();
            let (identity, name) = match &definition {
                Some(d) => (d.usr.clone(), d.name.clone()),
                None => (format!("syntax:{file}:{revision}:{start_byte}"), name),
            };
            let id = self.node(
                &input.target,
                identity,
                name,
                node_kind,
                Some(location.clone()),
                None,
            );
            if kind == "closureExpr" {
                boundaries.closure(self, parent, &id, &location);
                if let Some(a) = assignments.remove(&start_byte) {
                    if let Some(edge) =
                        self.callbacks
                            .register(a, (parent, &id), &location, &locals, &index, &text)
                    {
                        self.records.push(edge);
                    }
                }
            }
            if self.methods.contains(&id) {
                if let Some(def) = &definition {
                    events.method(parent, &id, &def.usr, &location);
                }
            }
            if let Some(def) = definition {
                self.definitions
                    .entry(def.usr)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(id.clone()));
            }
            self.records.push(Record::Structural {
                source: parent.clone(),
                target: id.clone(),
                kind: StructuralKind::Declares,
            });
            scopes.push((end_byte, id));
        }
        events.emit(self, &input.target);
        Ok(())
    }

    fn for_loop(
        &mut self,
        module: &str,
        owner: &NodeId,
        location: Location,
        brace: u64,
        span: &str,
    ) -> Result<(), Error> {
        if brace == location.start_byte
            || span.as_bytes()[(brace - location.start_byte) as usize] != b'{'
            || !span.ends_with('}')
        {
            return Err(Error::Invalid(location.file));
        }
        let header = Location {
            end_byte: brace,
            ..location.clone()
        };
        let body = Location {
            start_byte: brace,
            ..location.clone()
        };
        let back = Location {
            start_byte: location.end_byte - 1,
            ..location
        };
        let identity = format!(
            "for:{}:{}:{}",
            header.file, header.revision, header.start_byte
        );
        let head = self.node(
            module,
            format!("{identity}:header"),
            "for".into(),
            NodeKind::LoopHeader,
            Some(header.clone()),
            None,
        );
        let block = self.node(
            module,
            format!("{identity}:body"),
            "for body".into(),
            NodeKind::LoopBody,
            Some(body.clone()),
            None,
        );
        for (source, target, kind, site, detail) in [
            (owner, &head, TransitionKind::LoopEnter, header, "for"),
            (
                &head,
                &block,
                TransitionKind::LoopIteration,
                body,
                "for: следующий элемент",
            ),
            (
                &block,
                &head,
                TransitionKind::LoopBack,
                back,
                "for: конец тела",
            ),
        ] {
            self.records.push(Record::Execution {
                source: source.clone(),
                target: Target::Resolved {
                    node: target.clone(),
                },
                kind,
                evidence: vec![Evidence {
                    kind: EvidenceKind::Syntax,
                    detail: detail.into(),
                    location: site.clone(),
                }],
                location: site,
                certainty: Certainty::Established,
                external_implementation: false,
            });
        }
        Ok(())
    }

    fn node(
        &mut self,
        module: &str,
        identity: String,
        name: String,
        kind: NodeKind,
        declaration: Option<Location>,
        api: Option<ApiDescription>,
    ) -> NodeId {
        let id = NodeId(format!("n{}", self.records.len()));
        if matches!(kind, NodeKind::Protocol) {
            self.protocols.insert(id.clone());
        }
        if matches!(kind, NodeKind::Method) {
            self.methods.insert(id.clone());
        }
        self.records.push(Record::Node {
            id: id.clone(),
            module: module.into(),
            identity,
            name,
            kind,
            declaration,
            api,
        });
        id
    }

    fn finish(mut self) -> Result<Graph, Error> {
        let lookup = |usr: &str| self.definitions.get(usr).and_then(Option::as_ref);
        let mut overrides = Vec::new();
        for (relation, usr, related) in std::mem::take(&mut self.relations) {
            let (Some(target), Some(source)) = (lookup(&usr), lookup(&related)) else {
                continue;
            };
            let kind = match relation {
                Relation::OverrideOf => {
                    if self.methods.contains(source) && self.methods.contains(target) {
                        overrides.push((source.clone(), target.clone()));
                    }
                    continue;
                }
                Relation::ExtendedBy => StructuralKind::Extends,
                Relation::BaseOf
                    if self.protocols.contains(target) && !self.protocols.contains(source) =>
                {
                    StructuralKind::ConformsTo
                }
                Relation::BaseOf => StructuralKind::Inherits,
            };
            self.records.push(Record::Structural {
                source: source.clone(),
                target: target.clone(),
                kind,
            });
        }
        let mut dispatch = dispatch::Dispatch::new(&self.records);
        for (source, target) in overrides {
            dispatch.register(&target, &source);
            if !dispatch.requirement(&target, &self.protocols) {
                self.records.push(Record::Structural {
                    source,
                    target,
                    kind: StructuralKind::Overrides,
                });
            }
        }
        for mut call in std::mem::take(&mut self.calls) {
            let mut evidence = vec![Evidence {
                kind: EvidenceKind::Syntax,
                detail: call.reference.clone(),
                location: call.location.clone(),
            }];
            evidence.append(&mut call.context);
            if let Some(edges) = self.callbacks.invocations(&call, &evidence) {
                self.records.extend(edges);
                continue;
            }
            let mut resolved = None;
            let mut reason = call.reason.clone();
            if let Some(s) = &call.symbol {
                evidence.push(Evidence {
                    kind: EvidenceKind::Index,
                    detail: format!("call USR {}", s.usr),
                    location: call.location.clone(),
                });
                let method = lookup(&s.usr).filter(|id| self.methods.contains(*id));
                if s.dynamic {
                    if let Some(edges) =
                        method.and_then(|base| dispatch.resolve(base, &call, &evidence, &self))
                    {
                        self.records.extend(edges);
                        continue;
                    }
                    reason = "Динамическая диспетчеризация".into();
                } else {
                    reason = "Нет единственного объявления с этим USR в снимке".into();
                    resolved = method.cloned();
                    if let Some([binding]) = call.bindings.as_deref() {
                        if method.is_some_and(|id| dispatch.owned_by(id, &binding.usr, &self)) {
                            evidence.push(binding.evidence.clone());
                        }
                    }
                }
            }
            let Call {
                source,
                location,
                reference,
                ..
            } = call;
            let (target, certainty) = match resolved {
                Some(node) => (Target::Resolved { node }, Certainty::Established),
                None => (
                    Target::Unresolved { reference, reason },
                    Certainty::Unresolved,
                ),
            };
            self.records.push(Record::Execution {
                source,
                target,
                kind: TransitionKind::Call,
                location,
                evidence,
                certainty,
                external_implementation: false,
            });
        }
        Ok(validate(self.records.into_iter().map(|payload| {
            Ok(Envelope {
                version: 1,
                payload,
            })
        }))?)
    }
}
