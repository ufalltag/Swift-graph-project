//
//  navigator.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-14.
//

mod canvas;
pub use canvas::*;

use crate::{
    codex::mcp::Selection,
    graph::{Graph, NodeId, NodeKind, Record, Target, TransitionKind},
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
    ids: Vec<i64>,
    snapshot: i64,
    items: Vec<Item>,
}

fn event_title(event: &str) -> &str {
    match event {
        "UIViewController.viewDidAppear" => "Появление экрана",
        "UIControl.touchUpInside" => "Нажатие кнопки",
        "UIGestureRecognizer.action" => "Жест на экране",
        "UITableViewDelegate.didSelectRowAt" => "Выбор строки",
        name if name.starts_with("NotificationCenter.") => "Получение уведомления",
        _ => event,
    }
}

// S1 has no event for the initial tap. Require the three consecutive edges
// from the reviewed route before offering a shortcut to its actual entry.
fn article_entry(graph: &Graph) -> Option<&NodeId> {
    let symbol = |usr: &str| {
        graph.records().iter().find_map(|r| match &r.payload {
            Record::Node {
                id,
                identity,
                kind: NodeKind::Method,
                ..
            } if identity == usr => Some(id),
            _ => None,
        })
    };
    let entry = symbol("s:9Wikipedia27SearchResultsViewControllerC11openArticle3for11needsNewTaby13WMFComponents09WMFSearchcD5ModelC0B6ResultV_SbtF")?;
    let link = symbol("s:9Wikipedia15LinkCoordinatorC5startSbyF")?;
    let article = symbol("s:9Wikipedia18ArticleCoordinatorC5startSbyF")?;
    let calls = |from: &NodeId, to: &NodeId| {
        graph.records().iter().any(|r| {
            matches!(
                &r.payload, Record::Execution { source, target: Target::Resolved { node },
                    kind: TransitionKind::Call, .. } if source == from && node == to
            )
        })
    };
    let connected = graph.records().iter().any(|r| {
        matches!(
            &r.payload, Record::Execution { source, target: Target::Resolved { node },
                kind: TransitionKind::InvokeCallback, .. } if source == entry && calls(node, link)
        )
    });
    (connected && calls(link, article)).then_some(entry)
}

impl Index {
    fn new(store: Store, snapshot: i64) -> Result<Self, StoreError> {
        let (graph, ids) = store.graph_with_ids(snapshot)?;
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
        let traversal = Traversal::new(&graph);
        let shortcut_id = article_entry(&graph);
        let article = shortcut_id.and_then(|id| traversal.from_node(id));
        let items = traversal
            .events()
            .chain(article)
            .map(|scenario| {
                let shortcut = Some(scenario.entry) == shortcut_id;
                let event = nodes[scenario.entry].1;
                let (title, summary) = if shortcut {
                    (
                        "Открытие статьи".into(),
                        concat!(
                            "Вы выбираете статью из результатов поиска. ",
                            "Приложение может начать открывать её. ",
                            "Появление статьи на экране не подтверждено."
                        )
                        .into(),
                    )
                } else {
                    descriptions
                        .remove(scenario.entry)
                        .map(|d| (d.title, d.summary))
                        .unwrap_or_else(|| {
                            (event_title(event).into(), "Описание ещё не создано.".into())
                        })
                };
                Item {
                    id: scenario.entry.clone(),
                    event: if shortcut {
                        "Выбор результата поиска".into()
                    } else {
                        event.clone()
                    },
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
            ids,
            snapshot,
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
            let label = format!("{}\n{}", item.title, item.summary).to_lowercase();
            let contains = |term: &str, hits: &HashSet<usize>| {
                label.contains(term) || item.nodes.iter().any(|id| hits.contains(id))
            };
            let score = terms
                .iter()
                .zip(&matches)
                .filter(|(word, hits)| contains(word, hits))
                .count();
            let literal = contains(&query, &exact);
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
                "ие", "ия", "ии", "ию", "ов", "ах", "ях", "ть", "ю", "а", "я", "у", "е", "и", "ы",
                "о",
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

pub(crate) struct Navigator {
    index: std::sync::Mutex<Index>,
    pub(crate) database: std::path::PathBuf,
    pub(crate) snapshot: i64,
    pub(crate) chat: Mutex<Selection>,
}
impl tauri::Resource for Navigator {}

impl Navigator {
    pub(crate) fn fragment_edges(&self, entry: &NodeId) -> Result<Vec<i64>, String> {
        self.index
            .lock()
            .map_err(|_| "Снимок недоступен.")?
            .action_edges(entry)
    }
}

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
        let rid = webview.resources_table().add(Navigator {
            index: std::sync::Mutex::new(index),
            database: path,
            snapshot,
            chat: Mutex::default(),
        });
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
        let index = navigator.index.lock().map_err(|_| "Поиск недоступен.")?;
        let results = index.search(&query).map_err(|e| e.to_string())?;
        serde_json::to_value(results).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
pub(crate) fn result_fixture(store: Store, snapshot: i64) -> serde_json::Value {
    let index = Index::new(store, snapshot).unwrap();
    let events: BTreeSet<_> = index.items.iter().map(|item| &item.event).collect();
    serde_json::json!({
        "modules": module_folders(&index.graph),
        "events": events,
        "items": index.search("").unwrap(),
    })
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
        let steps = index.canvas(&hits[0].id).unwrap();
        assert_eq!(steps["edges"].as_array().unwrap().len(), 3);
        assert_eq!(steps["edges"][0]["target"]["node"], "finish");
        assert_eq!(steps["edges"][2]["target"]["reference"], "receiver.open()");
        assert!(index.canvas(&NodeId("missing".into())).is_none());
        assert_eq!(index.search("  ").unwrap().len(), 2);
        assert!(index.search("absent").unwrap().is_empty());
    }

    #[test]
    #[ignore = "requires the demo snapshot from task 9.3"]
    fn wikipedia_article_by_question_and_method() {
        let db = std::path::Path::new("../../DerivedData/demo-wikipedia/wikipedia.sqlite");
        let index = Index::new(Store::open_read_only(db).unwrap(), 1).unwrap();
        for query in [
            "Как открыть статью из поиска?",
            "openArticle(for:needsNewTab:)",
        ] {
            let hits = index.search(query).unwrap();
            assert_eq!(hits[0].title, "Открытие статьи");
            assert!(hits[0].summary.contains("не подтверждено"));
            assert!(index.canvas(&hits[0].id).is_some());
        }
    }

    #[test]
    fn question_matches_inflected_title() {
        assert_eq!(
            fixture()
                .search("Как открыть статью из поиска?")
                .unwrap()
                .len(),
            1
        );
    }
}
