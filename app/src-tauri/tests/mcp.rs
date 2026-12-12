//
//  mcp.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};
use swift_graph::{graph::read_json_lines, store::Store};

#[test]
fn external_client_follows_event_to_verified_call() {
    let root = std::env::temp_dir().join(format!("swift-graph-mcp-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = root.join("Example.swift");
    let source = "func start() { /**/ finish() }";
    fs::write(&file, source).unwrap();
    let fixture = include_str!("../../../fixtures/graph/example.jsonl");
    let mut event: Value = serde_json::from_str(fixture.lines().nth(1).unwrap()).unwrap();
    event["payload"]["kind"] = json!("event");
    event["payload"]["name"] = json!("Запуск поиска");
    let mut rows = fixture.lines().map(String::from).collect::<Vec<_>>();
    rows[1] = event.to_string();
    let revision = Sha256::digest(source.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let graph =
        read_json_lines(rows.join("\n").replace("fixture-v1", &revision).as_bytes()).unwrap();
    let db = root.join("graph.sqlite");
    let mut store = Store::open(&db).unwrap();
    let snapshot = store.save(&root, &graph).unwrap();
    let newer = store.save(&root, &graph).unwrap();
    let foreign_edge = store
        .edges(
            newer,
            &swift_graph::graph::NodeId("finish".into()),
            swift_graph::store::Direction::Incoming,
        )
        .unwrap()[0]
        .id;
    drop(store);

    let mut child = Command::new(env!("CARGO_BIN_EXE_swift-graph-mcp"))
        .arg(&db)
        .arg(snapshot.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut seq = 0;
    let mut rpc = |method: &str, params: Value| {
        seq += 1;
        let mut req = json!({"jsonrpc":"2.0","method":method,"params":params});
        if !method.starts_with("notifications/") {
            req["id"] = json!(seq);
        }
        writeln!(input, "{req}").unwrap();
        if req.get("id").is_none() {
            return Value::Null;
        }
        let reply: Value = serde_json::from_str(&output.next().unwrap().unwrap()).unwrap();
        assert_eq!(reply["id"], seq);
        assert_eq!(reply["jsonrpc"], "2.0");
        reply
    };
    let init = rpc(
        "initialize",
        json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}),
    );
    assert!(init["result"]["capabilities"]["tools"].is_object());
    rpc("notifications/initialized", json!({}));
    let list = rpc("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 5);
    assert_eq!(
        rpc(
            "tools/call",
            json!({"name":"get_source","arguments":{"path":"/tmp"}})
        )["error"]["code"],
        -32602
    );
    let mut call = |name: &str, args: Value, failed: bool| {
        assert!(tools.iter().any(|tool| tool["name"] == name));
        let reply = rpc("tools/call", json!({"name":name,"arguments":args}));
        let result = &reply["result"];
        let text = result["content"][0]["text"].as_str().unwrap();
        println!("{name} {args} -> {text}");
        assert_eq!(result["isError"], failed, "{reply}");
        if failed {
            json!(text)
        } else {
            serde_json::from_str(text).unwrap()
        }
    };
    call("get_source", json!({"edge_id":foreign_edge}), true);
    let hits = call("search", json!({"query":"ЗАПУСК поиска","limit":1}), false);
    assert_eq!(hits["items"][0]["kind"], "event");
    let scenario = call("get_scenario", json!({"id":hits["items"][0]["id"]}), false);
    assert_eq!(scenario["items"], json!(["start", "finish"]));
    let node = call("get_node", json!({"id":scenario["items"][1]}), false);
    assert_eq!(node["name"], "finish");
    let edges = call(
        "get_neighbors",
        json!({"id":node["id"],"direction":"incoming","limit":1}),
        false,
    );
    assert_eq!(edges["items"].as_array().unwrap().len(), 1);
    assert_eq!(edges["next_offset"], 1);
    assert_eq!(edges["items"][0]["edge"]["source"], scenario["entry"]);
    let edge = &edges["items"][0]["edge_id"];
    let more = call(
        "get_neighbors",
        json!({"id":node["id"],"direction":"incoming","offset":edges["next_offset"],"limit":1}),
        false,
    );
    assert_eq!(more["items"][0]["edge"]["certainty"], "possible");
    assert_eq!(more["next_offset"], Value::Null);
    let first = call("get_source", json!({"edge_id":edge,"limit":3}), false);
    assert_eq!(first, json!({"text":"fin","next_offset":3}));
    let second = call(
        "get_source",
        json!({"edge_id":edge,"offset":first["next_offset"],"limit":3}),
        false,
    );
    assert_eq!(second, json!({"text":"ish","next_offset":null}));
    call("get_neighbors", json!({"id":"start","limit":51}), true);
    call("get_source", json!({"edge_id":edge,"limit":4097}), true);
    assert_eq!(
        call("get_source", json!({"edge_id":edge}), false)["text"],
        "finish"
    );
    fs::write(&file, format!("{}{source}", "\n".repeat(10))).unwrap();
    let stale = call("get_source", json!({"edge_id":edge}), true);
    assert_eq!(
        stale,
        "Источник изменён или его версию невозможно подтвердить. Повторите анализ."
    );
    drop(input);
    assert!(child.wait().unwrap().success());
    fs::remove_dir_all(root).unwrap();
}
