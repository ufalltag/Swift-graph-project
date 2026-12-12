//
//  codex_mcp.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
use swift_graph::{
    codex::{
        mcp::{GraphError, GraphSession},
        Server,
    },
    graph::read_json_lines,
    store::Store,
};

fn save(store: &mut Store, root: &Path, event: &str, method: &str) -> i64 {
    fs::create_dir(root).unwrap();
    let source = format!("func start() {{ /**/ {method}() }}");
    assert_eq!(&source[20..26], method);
    fs::write(root.join("Example.swift"), &source).unwrap();
    let fixture = include_str!("../../../fixtures/graph/example.jsonl");
    let mut rows: Vec<Value> = fixture
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    rows[1]["payload"]["kind"] = json!("event");
    rows[1]["payload"]["name"] = json!(event);
    rows[2]["payload"]["name"] = json!(method);
    let revision = Sha256::digest(source.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let data = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        .replace("fixture-v1", &revision);
    let graph = read_json_lines(data.as_bytes()).unwrap();
    store.save(root, &graph).unwrap()
}

async fn trace(session: &GraphSession, thread: &str, event: &str, method: &str) -> i64 {
    let hits = session
        .call(thread, "search", json!({"query":event}))
        .await
        .unwrap();
    let hit = &hits["items"][0];
    assert_eq!(hit["kind"], "event");
    assert_eq!(hit["id"], "start");
    let scenario = session
        .call(thread, "get_scenario", json!({"id":hit["id"]}))
        .await
        .unwrap();
    assert_eq!(scenario["items"], json!(["start", "finish"]));
    let node = session
        .call(thread, "get_node", json!({"id":scenario["items"][1]}))
        .await
        .unwrap();
    assert_eq!(node["name"], method);
    let edges = session
        .call(
            thread,
            "get_neighbors",
            json!({"id":node["id"],"direction":"incoming","limit":1}),
        )
        .await
        .unwrap();
    let edge = &edges["items"][0];
    assert_eq!(edge["edge"]["source"], scenario["entry"]);
    assert_eq!(edge["edge"]["certainty"], "established");
    let location = &edge["edge"]["location"];
    assert_eq!(location["file"], "Example.swift");
    assert_eq!(
        (
            location["start_byte"].as_i64(),
            location["end_byte"].as_i64()
        ),
        (Some(20), Some(26))
    );
    let id = edge["edge_id"].as_i64().unwrap();
    let snippet = session
        .call(thread, "get_source", json!({"edge_id":id}))
        .await
        .unwrap();
    assert_eq!(snippet, json!({"text":method,"next_offset":null}));
    println!("search({event}) → get_scenario(start) → get_node(finish) → get_neighbors(incoming) → get_source({id}) = {method}");
    id
}

#[tokio::test]
#[ignore = "requires installed Codex CLI and empty temporary CODEX_HOME"]
async fn codex_follows_each_snapshot_in_its_own_thread() {
    let home = std::path::PathBuf::from(std::env::var_os("CODEX_HOME").unwrap());
    assert!(home.read_dir().unwrap().next().is_none());
    let config = home.join("config.toml");
    let original = "# isolated profile\n";
    fs::write(&config, original).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let database = root.join("граф с пробелами.sqlite");
    let mut store = Store::open(&database).unwrap();
    let first = save(&mut store, &root.join("one"), "Запуск поиска", "finish");
    let second = save(&mut store, &root.join("two"), "Выбор статьи", "select");
    drop(store);

    let server = Server::default();
    let client = server.connect().await.unwrap();
    let executable = Path::new(env!("CARGO_BIN_EXE_swift-graph-mcp"));
    let mut session = GraphSession::default();
    let a = session
        .select(&client, executable, &database, first)
        .await
        .unwrap()
        .to_owned();
    let old = trace(&session, &a, "Запуск поиска", "finish").await;
    let b = session
        .select(&client, executable, &database, second)
        .await
        .unwrap()
        .to_owned();
    assert_ne!(a, b);
    assert!(matches!(
        session.call(&a, "get_node", json!({"id":"finish"})).await,
        Err(GraphError::Closed)
    ));
    let absent = session
        .call(&b, "search", json!({"query":"Запуск поиска"}))
        .await
        .unwrap();
    assert_eq!(absent["items"], json!([]));
    assert!(matches!(
        session.call(&b, "get_source", json!({"edge_id":old})).await,
        Err(GraphError::Tool(_))
    ));
    let new = trace(&session, &b, "Выбор статьи", "select").await;
    assert_ne!(old, new);
    fs::write(root.join("two/Example.swift"), "// changed").unwrap();
    let stale = session
        .call(&b, "get_source", json!({"edge_id":new}))
        .await
        .unwrap_err();
    assert!(matches!(stale,GraphError::Tool(ref message) if message.contains("Источник изменён")));
    println!("different threads, old thread rejected, old search empty, old edge rejected, changed source rejected");
    assert!(session
        .select(&client, executable, &database, 999)
        .await
        .is_err());
    assert!(matches!(
        session.call(&b, "get_node", json!({"id":"finish"})).await,
        Err(GraphError::Closed)
    ));
    session.close().await.unwrap();
    server.shutdown().await.unwrap();
    assert_eq!(fs::read_to_string(config).unwrap(), original);
}
