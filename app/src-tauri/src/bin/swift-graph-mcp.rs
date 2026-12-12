//
//  swift-graph-mcp.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use serde_json::{json, Value};
use std::{
    env,
    io::{self, BufRead, Write},
    path::Path,
};
use swift_graph::{query::Snapshot, store::Store};

fn tools() -> Value {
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
    json!({"tools":list})
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

#[derive(PartialEq)]
enum State {
    New,
    Initializing,
    Ready,
}

fn respond(snapshot: &Snapshot, state: &mut State, line: &str) -> Option<Value> {
    let Ok(request) = serde_json::from_str::<Value>(line) else {
        return Some(error(&Value::Null, -32700, "Parse error"));
    };
    let id = &request["id"];
    if request["jsonrpc"] != "2.0"
        || !request["method"].is_string()
        || (request.get("id").is_some() && !(id.is_string() || id.is_i64() || id.is_u64()))
    {
        return Some(error(&Value::Null, -32600, "Invalid request"));
    }
    let method = request["method"].as_str()?;
    if request.get("id").is_none() {
        if method == "notifications/initialized" && *state == State::Initializing {
            *state = State::Ready;
        }
        return None;
    }
    let params = &request["params"];
    let result = match method {
        "ping" => json!({}),
        "initialize" if *state == State::New => {
            let Some(version) = params["protocolVersion"].as_str() else {
                return Some(error(id, -32602, "Missing protocolVersion"));
            };
            let version = match version {
                "2024-11-05" | "2025-03-26" | "2025-06-18" => version,
                _ => "2025-11-25",
            };
            *state = State::Initializing;
            json!({"protocolVersion":version,"capabilities":{"tools":{}},
                "serverInfo":{"name":"swift-graph","version":env!("CARGO_PKG_VERSION")}})
        }
        _ if *state != State::Ready => return Some(error(id, -32002, "Not initialized")),
        "tools/list" => tools(),
        "tools/call" => {
            let Ok(query) = serde_json::from_value(
                json!({"name":params["name"],"arguments":params["arguments"]}),
            ) else {
                return Some(error(id, -32602, "Unknown tool or invalid arguments"));
            };
            let (failed, text) = match snapshot.execute(query) {
                Ok(result) => (false, result.to_string()),
                Err(err) => (true, err.to_string()),
            };
            json!({"isError":failed,"content":[{"type":"text","text":text}]})
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().collect();
    let [_, path, id] = args.as_slice() else {
        return Err("Usage: swift-graph-mcp DATABASE SNAPSHOT_ID".into());
    };
    let snapshot = Snapshot::new(
        Store::open_read_only(Path::new(path))?,
        id.to_string_lossy().parse()?,
    )?;
    let mut state = State::New;
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        if let Some(reply) = respond(&snapshot, &mut state, &line?) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}
