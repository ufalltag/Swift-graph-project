//
//  tests.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use super::*;
use crate::graph::read_json_lines;
use std::{env, process::Command};

const TEST: &str = "store::tests::snapshot_survives_restart_and_interrupted_write";
const CHILD_ROOT: &str = "SWIFT_GRAPH_TEST_WRITER_ROOT";
const SOURCE: &str = "func start() { /**/ finish() }";

#[test]
fn snapshot_survives_restart_and_interrupted_write() {
    if let Some(root) = env::var_os(CHILD_ROOT) {
        let root = Path::new(&root);
        let fixture = include_str!("../../../../fixtures/graph/example.jsonl");
        let revision = revision(SOURCE.as_bytes());
        let json = fixture.replace("fixture-v1", &revision);
        let graph = read_json_lines(json.as_bytes()).unwrap();
        let mut store = Store::open(&root.join("graph.sqlite")).unwrap();

        let id = store.save(root, &graph).unwrap();
        fs::write(root.join("committed-id"), id.to_string()).unwrap();
        let tx = store.0.transaction().unwrap();
        let pending = insert_snapshot(&tx, root, &graph).unwrap();
        assert_ne!(id, pending);
        // Terminate without running destructors or issuing a rollback.
        std::process::exit(42);
    }

    let root = env::temp_dir().join(format!("swift-graph-store-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = root.join("Example.swift");
    fs::write(&file, SOURCE).unwrap();
    let status = Command::new(env::current_exe().unwrap())
        .args(["--exact", TEST])
        .env(CHILD_ROOT, &root)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    let snapshot = fs::read_to_string(root.join("committed-id"))
        .unwrap()
        .parse()
        .unwrap();
    let store = Store::open(&root.join("graph.sqlite")).unwrap();
    let count: usize = store
        .0
        .query_row("SELECT count(*) FROM snapshots", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
    let mut records = store
        .0
        .prepare("SELECT envelope FROM records WHERE snapshot=? ORDER BY id")
        .unwrap();
    let actual = records
        .query_map([snapshot], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|json| serde_json::from_str::<serde_json::Value>(&json.unwrap()).unwrap())
        .collect::<Vec<_>>();
    let expected = include_str!("../../../../fixtures/graph/example.jsonl")
        .replace("fixture-v1", &revision(SOURCE.as_bytes()));
    let expected = expected
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    drop(records);
    let id = NodeId("start".into());
    let node = store.node(snapshot, &id).unwrap().unwrap();
    assert!(matches!(node.payload, Record::Node { name, .. } if name == "start"));
    let incoming = store.edges(snapshot, &id, Direction::Incoming).unwrap();
    assert!(
        matches!(&incoming[..], [edge] if matches!(&edge.record.payload,
        Record::Structural {source, ..} if source.0 == "type"))
    );
    let outgoing = store.edges(snapshot, &id, Direction::Outgoing).unwrap();
    assert_eq!(outgoing.len(), 3);
    let calls = store
        .edges(snapshot, &NodeId("finish".into()), Direction::Incoming)
        .unwrap();
    assert_eq!(
        calls.iter().map(|edge| edge.id).collect::<Vec<_>>(),
        [outgoing[0].id, outgoing[1].id]
    );
    assert!(matches!(
        &outgoing[2].record.payload,
        Record::Execution {
            target: Target::Unresolved { .. },
            ..
        }
    ));
    let edge = calls[0].id;
    assert_eq!(store.call_source(snapshot, edge).unwrap(), "finish");
    fs::write(file, format!("{}{SOURCE}", "\n".repeat(10))).unwrap();
    assert!(matches!(
        store.call_source(snapshot, edge),
        Err(StoreError::RevisionUnavailable)
    ));
    drop(store);
    fs::remove_dir_all(root).unwrap();
}
