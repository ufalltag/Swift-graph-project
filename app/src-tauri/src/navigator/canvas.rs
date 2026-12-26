//
//  canvas.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

use super::{Index, Navigator};
use crate::{
    graph::{NodeId, Record, StructuralKind},
    scenario::Traversal,
    store::Direction,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use tauri::{Manager, ResourceId, Webview};
use tokio::task::spawn_blocking;

fn link(id: i64, edge: &Record, preferred: Option<&str>) -> Option<Value> {
    let Record::Execution {
        source,
        target,
        kind,
        certainty,
        external_implementation,
        ..
    } = edge
    else {
        return None;
    };
    Some(json!({
        "id": id, "source": source, "target": target, "kind": kind,
        "certainty": certainty, "external": external_implementation, "preferred": preferred
    }))
}

impl Index {
    fn tree(&self) -> Value {
        let mut parents = HashMap::new();
        for row in self.graph.records() {
            if let Record::Structural {
                source,
                target,
                kind: StructuralKind::Declares | StructuralKind::Contains,
            } = &row.payload
            {
                parents.entry(target).or_insert(source);
            }
        }
        Value::Array(
            self.graph
                .records()
                .iter()
                .filter_map(|row| {
                    let Record::Node {
                        id,
                        name,
                        module,
                        kind,
                        declaration,
                        api,
                        ..
                    } = &row.payload
                    else {
                        return None;
                    };
                    Some(json!({
                        "id": id, "name": name, "module": module, "kind": kind,
                        "parent": parents.get(id), "file": declaration.as_ref().map(|d| &d.file), "api": api
                    }))
                })
                .collect(),
        )
    }

    pub(super) fn canvas(&self, entry: &NodeId) -> Option<Value> {
        let traversal = Traversal::new(&self.graph);
        let scenario = traversal.from_node(entry)?;
        // Traversal borrows these exact records. Equal-looking parallel calls still
        // have distinct SQLite IDs, including repeated occurrences of one call.
        let ids: HashMap<_, _> = self
            .graph
            .records()
            .iter()
            .zip(&self.ids)
            .map(|(row, id)| (std::ptr::from_ref(&row.payload), *id))
            .collect();
        let mut preferred = HashMap::new();
        for step in scenario.main_path() {
            for candidate in &step.preferred {
                preferred.insert(ids[&std::ptr::from_ref(candidate.edge)], step.explanation());
            }
        }
        let edges: Vec<_> = scenario
            .edges
            .iter()
            .filter_map(|&edge| {
                let id = ids[&std::ptr::from_ref(edge)];
                link(id, edge, preferred.get(&id).copied())
            })
            .collect();
        Some(json!({"edges":edges}))
    }

    pub(crate) fn action_edges(&self, entry: &NodeId) -> Result<Vec<i64>, String> {
        let canvas = self.canvas(entry).ok_or("Узел не найден.")?;
        let edges = canvas["edges"].as_array().ok_or("Нет переходов.")?;
        edges
            .iter()
            .take(32)
            .map(|edge| {
                edge["id"]
                    .as_i64()
                    .ok_or_else(|| "Нет номера перехода.".into())
            })
            .collect()
    }

    fn inspect(&self, edge: i64) -> Result<Value, String> {
        let i = self
            .ids
            .binary_search(&edge)
            .map_err(|_| "Ребро не входит в снимок.")?;
        let Record::Execution {
            location, evidence, ..
        } = &self.graph.records()[i].payload
        else {
            return Err("Выберите переход исполнения.".into());
        };
        let source = match self.store.inspected_source(self.snapshot, edge) {
            Ok((line, text)) => json!({"line":line,"text":text}),
            Err(reason) => json!({"error":reason.to_string()}),
        };
        Ok(json!({"location":location,"evidence":evidence,"source":source}))
    }

    fn calls(&self, node: &NodeId, direction: Direction) -> Result<Vec<Value>, String> {
        let edges = self
            .store
            .edges(self.snapshot, node, direction)
            .map_err(|e| e.to_string())?;
        Ok(edges
            .into_iter()
            .filter_map(|edge| link(edge.id, &edge.record.payload, None))
            .collect())
    }
}

async fn read(
    webview: Webview,
    rid: ResourceId,
    query: impl FnOnce(&Index) -> Result<Value, String> + Send + 'static,
) -> Result<Value, String> {
    let nav = webview
        .resources_table()
        .get::<Navigator>(rid)
        .map_err(|e| e.to_string())?;
    spawn_blocking(move || {
        let index = nav.index.lock().map_err(|_| "Снимок недоступен.")?;
        query(&index)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn project_tree(webview: Webview, rid: ResourceId) -> Result<Value, String> {
    read(webview, rid, |index| Ok(index.tree())).await
}

#[tauri::command]
pub async fn scenario_steps(
    webview: Webview,
    rid: ResourceId,
    entry: NodeId,
) -> Result<Value, String> {
    read(webview, rid, move |index| {
        index.canvas(&entry).ok_or("Узел не найден.".into())
    })
    .await
}

#[tauri::command]
pub async fn saved_actions(
    webview: Webview,
    rid: ResourceId,
    entry: NodeId,
) -> Result<Option<crate::actions::Explanation>, String> {
    let nav = webview
        .resources_table()
        .get::<Navigator>(rid)
        .map_err(|e| e.to_string())?;
    spawn_blocking(move || {
        crate::actions::Explanation::restore(&nav.database, nav.snapshot, &entry)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn inspect_edge(webview: Webview, rid: ResourceId, edge: i64) -> Result<Value, String> {
    read(webview, rid, move |index| index.inspect(edge)).await
}

#[tauri::command]
pub async fn node_calls(webview: Webview, rid: ResourceId, node: NodeId) -> Result<Value, String> {
    read(webview, rid, move |index| {
        Ok(json!({
            "incoming":index.calls(&node,Direction::Incoming)?,
            "outgoing":index.calls(&node,Direction::Outgoing)?,
        }))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graph::read_json_lines,
        query::{Query, Snapshot},
        store::{revision, Store},
    };
    use std::fs;

    #[test]
    fn inspector_and_get_source_recheck_the_same_edge_after_edit() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("graph.sqlite");
        let file = dir.path().join("Example.swift");
        let original = "func start() { /**/ finish() }";
        fs::write(&file, original).unwrap();
        let data = include_str!("../../../../fixtures/graph/example.jsonl")
            .replace("fixture-v1", &revision(original.as_bytes()));
        let graph = read_json_lines(data.as_bytes()).unwrap();
        let mut store = Store::open(&db).unwrap();
        let old = store.save(dir.path(), &graph).unwrap();
        let current = store.save(dir.path(), &graph).unwrap();
        let index = Index::new(Store::open_read_only(&db).unwrap(), current).unwrap();
        let snapshot = Snapshot::new(store, current).unwrap();
        let start = NodeId("start".into());
        let finish = NodeId("finish".into());
        let steps = index.canvas(&start).unwrap();
        assert_eq!(index.tree()[1]["parent"], "type");
        let edges = index.calls(&finish, Direction::Incoming).unwrap();
        assert_eq!(edges.len(), 2);
        assert_eq!(index.calls(&start, Direction::Outgoing).unwrap().len(), 3);
        assert_ne!(edges[0]["id"], edges[1]["id"]);
        assert!(steps["edges"][0]["preferred"].is_string());
        assert!(steps["edges"][1]["preferred"].is_null());
        let edge_id = steps["edges"][0]["id"].as_i64().unwrap();
        assert_eq!(edges[0]["id"], edge_id);
        let other = index
            .store
            .edges(old, &finish, Direction::Incoming)
            .unwrap()[0]
            .id;
        assert!(index.inspect(other).is_err());
        let get_source = || {
            snapshot.execute(Query::GetSource {
                edge_id,
                limit: None,
                offset: None,
            })
        };
        let proof = index.inspect(edge_id).unwrap();
        assert_eq!(proof["source"]["text"], "finish");
        assert_eq!(proof["source"]["text"], get_source().unwrap()["text"]);
        assert_eq!(proof["evidence"][0]["kind"], "syntax");
        fs::write(file, format!("{}{original}", "\n".repeat(10))).unwrap();
        let stale = index.inspect(edge_id).unwrap();
        assert!(stale["source"]["text"].is_null());
        assert_eq!(
            stale["source"]["error"],
            get_source().unwrap_err().to_string()
        );
        assert_eq!(stale["evidence"], proof["evidence"]);
    }
}
