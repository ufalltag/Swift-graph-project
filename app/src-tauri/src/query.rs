//
//  query.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use crate::description::Description;
use crate::{
    graph::{Graph, NodeId, Record},
    scenario::Traversal,
    store::{Direction, Store, StoreError},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashMap};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum QueryError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("Unknown node")]
    UnknownNode,
    #[error("Invalid query or page size")]
    Invalid,
    #[error("Result exceeds 65536 bytes. Reduce limit.")]
    TooLarge,
}

#[derive(Deserialize)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Query {
    Search {
        query: String,
        limit: Option<u32>,
        offset: Option<u32>,
    },
    GetScenario {
        id: NodeId,
        limit: Option<u32>,
        offset: Option<u32>,
    },
    GetNode {
        id: NodeId,
    },
    GetNeighbors {
        id: NodeId,
        direction: Option<EdgeDirection>,
        limit: Option<u32>,
        offset: Option<u32>,
    },
    GetSource {
        edge_id: i64,
        limit: Option<u32>,
        offset: Option<u32>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeDirection {
    Incoming,
    Outgoing,
}

pub struct Snapshot {
    store: Store,
    id: i64,
    graph: Graph,
    index: RefCell<DescriptionIndex>,
}

struct DescriptionIndex {
    version: i64,
    descriptions: HashMap<NodeId, Description>,
}

fn page_limit(limit: Option<u32>) -> Result<u32, QueryError> {
    let limit = limit.unwrap_or(10);
    if !(1..=50).contains(&limit) {
        return Err(QueryError::Invalid);
    }
    Ok(limit)
}

fn page(items: impl Iterator<Item = Value>, limit: u32, offset: u32) -> Value {
    let mut items: Vec<_> = items.take(limit as usize + 1).collect();
    let next = if items.len() > limit as usize {
        items.pop();
        Some(u64::from(offset) + u64::from(limit))
    } else {
        None
    };
    json!({"items":items,"next_offset":next})
}

impl Snapshot {
    pub(crate) fn source_line(
        &self,
        location: &crate::graph::Location,
    ) -> Result<(usize, String), StoreError> {
        self.store.source_line(self.id, location)
    }

    pub fn new(store: Store, id: i64) -> Result<Self, StoreError> {
        let graph = store.graph(id)?;
        let version = store.data_version()?;
        let descriptions = store.descriptions(id)?;
        store.index_names(&graph, &descriptions)?;
        Ok(Self {
            store,
            id,
            graph,
            index: RefCell::new(DescriptionIndex {
                version,
                descriptions,
            }),
        })
    }

    fn refresh(&self) -> Result<(), StoreError> {
        let version = self.store.data_version()?;
        if self.index.borrow().version != version {
            let descriptions = self.store.descriptions(self.id)?;
            let mut index = self.index.borrow_mut();
            if index.descriptions.len() != descriptions.len() {
                self.store.index_names(&self.graph, &descriptions)?;
                index.descriptions = descriptions;
            }
            index.version = version;
        }
        Ok(())
    }

    pub fn execute(&self, query: Query) -> Result<Value, QueryError> {
        let result = match query {
            Query::Search {
                query,
                limit,
                offset,
            } => {
                let needle = query.trim().to_lowercase();
                if needle.is_empty() {
                    return Err(QueryError::Invalid);
                }
                let offset = offset.unwrap_or_default();
                let limit = page_limit(limit)?;
                self.refresh()?;
                let index_data = self.index.borrow();
                let indices = self.store.search_names(&needle, limit + 1, offset)?;
                let hits = indices.into_iter().filter_map(|index| {
                    match &self.graph.records()[index].payload {
                        Record::Node {
                            id,
                            name,
                            module,
                            kind,
                            ..
                        } => {
                            let mut hit = json!({"id":id,"name":name,"module":module,"kind":kind});
                            if let Some(d) = index_data.descriptions.get(id) {
                                hit["title"] = json!(d.title);
                                hit["summary"] = json!(d.summary);
                                hit["uncertain"] = json!(d.uncertain);
                                hit["truncated"] = json!(d.truncated);
                            }
                            Some(hit)
                        }
                        _ => None,
                    }
                });
                page(hits, limit, offset)
            }
            Query::GetScenario { id, limit, offset } => {
                let limit = page_limit(limit)?;
                let traversal = Traversal::new(&self.graph);
                let scenario = traversal.from_node(&id).ok_or(QueryError::UnknownNode)?;
                let offset = offset.unwrap_or_default();
                let mut result = page(
                    scenario
                        .nodes
                        .iter()
                        .skip(offset as usize)
                        .map(|id| json!(id)),
                    limit,
                    offset,
                );
                self.refresh()?;
                if let Some(d) = self.index.borrow().descriptions.get(&id) {
                    result["description"] = json!(d);
                }
                result["entry"] = json!(scenario.entry);
                result["edge_count"] = json!(scenario.edges.len());
                result
            }
            Query::GetNode { id } => json!(self.node(&id)?),
            Query::GetNeighbors {
                id,
                direction,
                limit,
                offset,
            } => {
                self.node(&id)?;
                let direction = match direction {
                    Some(EdgeDirection::Incoming) => Direction::Incoming,
                    _ => Direction::Outgoing,
                };
                let offset = offset.unwrap_or_default();
                let limit = page_limit(limit)?;
                let edges =
                    self.store
                        .edge_page(self.id, &id, direction, i64::from(limit) + 1, offset)?;
                page(
                    edges
                        .iter()
                        .map(|edge| json!({"edge_id":edge.id,"edge":edge.record.payload})),
                    limit,
                    offset,
                )
            }
            Query::GetSource {
                edge_id,
                limit,
                offset,
            } => {
                let limit = limit.unwrap_or(1024);
                if !(1..=4096).contains(&limit) {
                    return Err(QueryError::Invalid);
                }
                let source = self.store.call_source(self.id, edge_id)?;
                let offset = offset.unwrap_or_default();
                let mut chars = source.chars().skip(offset as usize);
                let text: String = chars.by_ref().take(limit as usize).collect();
                let next = chars.next().map(|_| u64::from(offset) + u64::from(limit));
                json!({"text":text,"next_offset":next})
            }
        };
        if result.to_string().len() > 65536 {
            return Err(QueryError::TooLarge);
        }
        Ok(result)
    }

    fn node(&self, id: &NodeId) -> Result<Record, QueryError> {
        Ok(self
            .store
            .node(self.id, id)?
            .ok_or(QueryError::UnknownNode)?
            .payload)
    }
}

pub fn tools() -> Vec<Value> {
    let mut list = Vec::new();
    let definitions = [
        ("search","Find nodes by name, scenario title or summary substring. Event IDs identify scenarios.","query"),
        ("get_scenario","Get the scenario description and sources when available, plus reachable IDs in breadth-first order.","id"),
        ("get_node","Read a node by ID.","id"),
        ("get_neighbors","Read edges with evidence and edge_id. Defaults to outgoing.","id"),
        ("get_source","Read verified call text by execution edge_id. Offset and limit count Unicode characters.","edge_id"),
    ];
    for (name, description, key) in definitions {
        let mut properties = json!({});
        properties[key] = if key == "edge_id" {
            json!({"type":"integer"})
        } else {
            json!({"type":"string"})
        };
        if name != "get_node" {
            let maximum = if name == "get_source" { 4096 } else { 50 };
            properties["limit"] = json!({"type":"integer","minimum":1,"maximum":maximum});
            properties["offset"] = json!({"type":"integer","minimum":0,"description":"Start at 0, then use next_offset until null."});
        }
        if name == "get_neighbors" {
            properties["direction"] = json!({"type":"string","enum":["incoming","outgoing"]});
        }
        list.push(json!({"name":name,"description":description,"inputSchema":{
            "type":"object","properties":properties,"required":[key],"additionalProperties":false
        }}));
    }
    list
}
