//
//  navigator.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

use crate::{
    codex::mcp::Selection,
    graph::{Graph, NodeId, NodeKind, Record, Target},
    scenario::Traversal,
    store::{Store, StoreError},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use tauri::{Manager, ResourceId, State};
use tokio::{sync::Mutex, task::spawn_blocking};

#[derive(Serialize)]
struct Item {
    id: NodeId,
    event: String,
    modules: BTreeSet<String>,
    title: String,
    summary: String,
    #[serde(skip)]
    nodes: Vec<usize>,
}

struct Index {
    store: Store,
    graph: Graph,
    items: Vec<Item>,
}

impl Index {
    fn new(store: Store, snapshot: i64) -> Result<Self, StoreError> {
        let graph = store.graph(snapshot)?;
        let mut descriptions = store.descriptions(snapshot)?;
        store.index_names(&graph, &descriptions)?;
        let mut nodes = HashMap::new();
        for (i, row) in graph.records().iter().enumerate() {
            if let Record::Node {
                id, name, module, ..
            } = &row.payload
            {
                nodes.insert(id, (i, name, module));
            }
        }
        let items = Traversal::new(&graph)
            .events()
            .map(|scenario| {
                let event = nodes[scenario.entry].1;
                let (title, summary) = descriptions
                    .remove(scenario.entry)
                    .map(|d| (d.title, d.summary))
                    .unwrap_or_else(|| (event.clone(), "Описание ещё не создано.".into()));
                Item {
                    id: scenario.entry.clone(),
                    event: event.clone(),
                    title,
                    summary,
                    modules: scenario
                        .nodes
                        .iter()
                        .map(|id| nodes[id].2.clone())
                        .collect(),
                    nodes: scenario.nodes.iter().map(|id| nodes[id].0).collect(),
                }
            })
            .collect();
        Ok(Self {
            store,
            graph,
            items,
        })
    }

    fn search(&self, query: &str) -> Result<Vec<&Item>, StoreError> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Ok(self.items.iter().collect());
        }
        let exact = self.hits(&query)?;
        let terms = terms(&query);
        let matches = terms
            .iter()
            .map(|word| self.hits(word))
            .collect::<Result<Vec<_>, _>>()?;
        let mut ranked = Vec::new();
        for item in &self.items {
            let contains = |hits: &HashSet<usize>| item.nodes.iter().any(|id| hits.contains(id));
            let score = matches.iter().filter(|hits| contains(hits)).count();
            let literal = contains(&exact);
            if literal || score > 0 && score * 2 >= matches.len() {
                ranked.push(((literal, score), item));
            }
        }
        ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        Ok(ranked.into_iter().map(|(_, item)| item).collect())
    }

    fn hits(&self, term: &str) -> Result<HashSet<usize>, StoreError> {
        Ok(self
            .store
            .search_names(term, u32::MAX, 0)?
            .into_iter()
            .collect())
    }

    fn steps(&self, entry: &NodeId) -> Option<Vec<Step<'_>>> {
        let item = self.items.iter().find(|i| i.id == *entry)?;
        let mut names = HashMap::new();
        for &idx in &item.nodes {
            if let Record::Node { id, name, .. } = &self.graph.records()[idx].payload {
                names.insert(id, name.as_str());
            }
        }
        let traversal = Traversal::new(&self.graph);
        Some(
            traversal
                .from_node(entry)?
                .edges
                .into_iter()
                .filter_map(|edge| {
                    let Record::Execution {
                        source,
                        target,
                        certainty,
                        kind,
                        ..
                    } = edge
                    else {
                        return None;
                    };
                    let to = match target {
                        Target::Resolved { node } => names[node],
                        Target::Unresolved { reference, .. } => reference,
                    };
                    Some(Step {
                        from: names[source],
                        to,
                        certainty,
                        kind,
                    })
                })
                .collect(),
        )
    }
}

// Keep Swift signatures intact. For questions, ignore interrogatives and normalize
// common Russian inflections before matching independent terms in the same scenario.
fn terms(query: &str) -> BTreeSet<&str> {
    if !query.contains(char::is_whitespace) && !query.ends_with('?') {
        return BTreeSet::new();
    }
    const STOP_WORDS: &[&str] = &[
        "что",
        "как",
        "где",
        "когда",
        "при",
        "после",
        "если",
        "происходит",
        "произойдет",
        "произойдёт",
        "будет",
        "кто",
        "какой",
        "какая",
        "какие",
        "каком",
        "вызывается",
        "в",
        "на",
        "и",
        "с",
        "из",
        "по",
        "для",
        "the",
        "what",
        "happens",
        "when",
        "is",
        "a",
        "on",
        "how",
        "does",
        "which",
    ];
    query
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty() && !STOP_WORDS.contains(s))
        .map(|word| {
            if !word.chars().all(|c| ('а'..='я').contains(&c) || c == 'ё') {
                return word;
            }
            for ending in [
                "иями", "ами", "ями", "ого", "ему", "ом", "ем", "ет", "ют", "ой", "ая", "ую", "ый",
                "ие", "ия", "ии", "ию", "ов", "ах", "ях", "а", "я", "у", "е", "и", "ы", "о",
            ] {
                if let Some(stem) = word.strip_suffix(ending).filter(|s| s.chars().count() >= 4) {
                    return stem;
                }
            }
            word
        })
        .take(24)
        .collect()
}

#[derive(Serialize)]
struct Step<'a> {
    from: &'a str,
    to: &'a str,
    certainty: &'a crate::graph::Certainty,
    kind: &'a crate::graph::TransitionKind,
}

struct Navigator(std::sync::Mutex<Index>);
impl tauri::Resource for Navigator {}

// A snapshot stores the target key, but not necessarily its display name.
// Show a common source folder when available, retaining the full key for filtering.
fn module_folders(graph: &Graph) -> BTreeMap<String, Option<String>> {
    let mut folders = BTreeMap::<String, BTreeSet<&str>>::new();
    for row in graph.records() {
        if let Record::Node {
            module, name, kind, ..
        } = &row.payload
        {
            let paths = folders.entry(module.clone()).or_default();
            if matches!(kind, NodeKind::File) {
                paths.insert(name.split_once('/').map_or("", |(dir, _)| dir));
            }
        }
    }
    folders
        .into_iter()
        .map(|(key, dirs)| {
            let folder = dirs
                .first()
                .filter(|dir| dirs.len() == 1 && !dir.is_empty())
                .map(|dir| dir.to_string());
            (key, folder)
        })
        .collect()
}

#[derive(Serialize)]
pub struct Catalog {
    rid: ResourceId,
    snapshot: i64,
    snapshots: Vec<(i64, String)>,
    modules: BTreeMap<String, Option<String>>,
    events: BTreeSet<String>,
}

#[tauri::command]
pub async fn open_navigator(
    webview: tauri::Webview,
    selection: State<'_, Mutex<Selection>>,
    local: bool,
    snapshot: Option<i64>,
) -> Result<Catalog, String> {
    let path = if local {
        crate::analysis::database(webview.app_handle())?
    } else {
        selection
            .lock()
            .await
            .selected_database(snapshot)
            .ok_or("Снимок не выбран.")?
    };
    spawn_blocking(move || {
        if !path.is_file() {
            return Err("Нет сохранённых снимков. Запустите анализ проекта.".to_owned());
        }
        let store = Store::open_read_only(&path).map_err(|e| e.to_string())?;
        let snapshots = store.snapshots().map_err(|e| e.to_string())?;
        let snapshot = snapshot
            .or_else(|| snapshots.first().map(|s| s.0))
            .ok_or("В базе нет снимков.")?;
        let index = Index::new(store, snapshot).map_err(|e| e.to_string())?;
        let modules = module_folders(&index.graph);
        let events = index.items.iter().map(|i| i.event.clone()).collect();
        let rid = webview
            .resources_table()
            .add(Navigator(std::sync::Mutex::new(index)));
        Ok(Catalog {
            rid,
            snapshot,
            snapshots,
            modules,
            events,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn search_scenarios(
    webview: tauri::Webview,
    rid: ResourceId,
    query: String,
) -> Result<serde_json::Value, String> {
    let navigator = webview
        .resources_table()
        .get::<Navigator>(rid)
        .map_err(|e| e.to_string())?;
    spawn_blocking(move || {
        let index = navigator.0.lock().map_err(|_| "Поиск недоступен.")?;
        let results = index.search(&query).map_err(|e| e.to_string())?;
        serde_json::to_value(results).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn scenario_steps(
    webview: tauri::Webview,
    rid: ResourceId,
    entry: NodeId,
) -> Result<serde_json::Value, String> {
    let navigator = webview
        .resources_table()
        .get::<Navigator>(rid)
        .map_err(|e| e.to_string())?;
    spawn_blocking(move || {
        let index = navigator.0.lock().map_err(|_| "Снимок недоступен.")?;
        let steps = index.steps(&entry).ok_or("Сценарий не найден.")?;
        serde_json::to_value(steps).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{description::Description, graph::read_json_lines};

    fn fixture() -> Index {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("graph.sqlite");
        let mut store = Store::open(&db).unwrap();
        let sample = include_str!("../../../fixtures/graph/example.jsonl");
        let mut rows: Vec<serde_json::Value> = sample
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        rows[1]["payload"]["kind"] = "event".into();
        rows[2]["payload"]["module"] = "Service".into();
        let mut second = rows[1].clone();
        second["payload"]["id"] = "other".into();
        second["payload"]["identity"] = "other".into();
        second["payload"]["name"] = "tap".into();
        rows.push(second);
        let mut edge = rows[4].clone();
        edge["payload"]["source"] = "other".into();
        rows.push(edge);
        let data = rows
            .iter()
            .map(|row| row.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let graph = read_json_lines(data.as_bytes()).unwrap();
        let id = store.save(temp.path(), &graph).unwrap();
        store
            .save_description(
                id,
                &NodeId("start".into()),
                &Description {
                    title: "Открытие статьи".into(),
                    summary: "Обработка выбора строки в таблице".into(),
                    sources: Vec::new(),
                    model: "test".into(),
                    uncertain: true,
                    truncated: false,
                },
            )
            .unwrap();
        Index::new(Store::open_read_only(&db).unwrap(), id).unwrap()
    }

    #[test]
    fn shared_method_returns_each_event_once_across_modules() {
        let index = fixture();
        let hits = index.search("FINISH").unwrap();
        assert_eq!(hits.len(), 2);
        assert!(hits
            .iter()
            .all(|i| i.modules.contains("Service") && i.modules.contains("Example")));
        assert_eq!(hits[1].title, "tap");
        assert!(index.search("type").unwrap().is_empty());
        assert_eq!(index.search("fi").unwrap().len(), 2);
    }

    #[test]
    fn question_finds_summary_and_opens_actual_edges() {
        let index = fixture();
        let hits = index.search("Что происходит при выборе строки?").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Открытие статьи");
        let steps = index.steps(&hits[0].id).unwrap();
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0].to, "finish");
        assert_eq!(steps[2].to, "receiver.open()");
        assert!(index.steps(&NodeId("finish".into())).is_none());
        assert_eq!(index.search("  ").unwrap().len(), 2);
        assert!(index.search("absent").unwrap().is_empty());
    }
}
