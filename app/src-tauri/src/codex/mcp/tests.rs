//
//  tests.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::*;
use crate::{graph::read_json_lines, store::revision};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
};

#[test]
fn rejects_partial_inventory_or_another_enabled_server() {
    let tools: serde_json::Map<_, _> = query::tools()
        .into_iter()
        .map(|tool| (tool["name"].as_str().unwrap().to_owned(), tool))
        .collect();
    let mut reply = json!({"data":[
        {"name":"other","runtimeStatus":"disabled","tools":{},"resources":[],"resourceTemplates":[]},
        {"name":"graph","serverInfo":{"name":"swift-graph"},"runtimeStatus":"connected","tools":tools,"resources":[],"resourceTemplates":[]}
    ]});
    policy::inventory(&reply, "graph").unwrap();
    for (pointer, value) in [
        ("/nextCursor", json!("page2")),
        ("/data/0/runtimeStatus", json!("connected")),
        ("/data/0/tools", json!({"shell":{}})),
        ("/data/1/resources", json!([{}])),
        ("/data/1/tools", json!({})),
        ("/data/1/serverInfo/name", json!("other")),
    ] {
        let mut bad = reply.clone();
        if pointer == "/nextCursor" {
            bad["nextCursor"] = value;
        } else {
            *bad.pointer_mut(pointer).unwrap() = value;
        }
        assert!(policy::inventory(&bad, "graph").is_err(), "{pointer}");
    }
    reply["data"][1]["tools"]["write_file"] = json!({});
    assert!(policy::inventory(&reply, "graph").is_err());
}

#[test]
fn missing_or_weaker_permissions_block_startup() {
    let params = json!({"modelProvider":"openai","permissions":"test","cwd":"/private/tmp"});
    let reply = json!({
        "thread":{"ephemeral":true},"model":"gpt-5.6-luna","modelProvider":"openai",
        "activePermissionProfile":{"id":"test"},"approvalPolicy":"never","cwd":"/private/tmp",
        "runtimeWorkspaceRoots":[],"instructionSources":[],"sandbox":{"type":"readOnly","networkAccess":false}
    });
    policy::confirm(&reply, &params).unwrap();
    for key in [
        "activePermissionProfile",
        "sandbox",
        "model",
        "modelProvider",
        "approvalPolicy",
        "cwd",
        "runtimeWorkspaceRoots",
        "instructionSources",
        "thread",
    ] {
        let mut bad = reply.clone();
        bad.as_object_mut().unwrap().remove(key);
        assert!(policy::confirm(&bad, &params).is_err(), "{key}");
    }
    let mut network = reply;
    network["sandbox"]["networkAccess"] = json!(true);
    assert!(policy::confirm(&network, &params).is_err());
}

// A local Responses endpoint sends real tool calls to the installed Codex runtime.
// Only synthetic data crosses the loopback connection.
fn serve(listener: TcpListener, file: PathBuf, name: String) -> Vec<Value> {
    let mut requests = Vec::new();
    for step in 0..3 {
        let (mut socket, _) = listener.accept().unwrap();
        socket.set_read_timeout(Some(LIMIT)).unwrap();
        let mut reader = BufReader::new(&socket);
        let mut size = None;
        for line in reader.by_ref().lines() {
            let line = line.unwrap().to_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("content-length: ") {
                size = Some(value.parse::<usize>().unwrap());
            }
        }
        let mut data = vec![0; size.unwrap()];
        reader.read_exact(&mut data).unwrap();
        requests.push(serde_json::from_slice(&data).unwrap());
        let mut stream = String::new();
        let mut emit = |event: Value| {
            stream.push_str(&format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            ));
        };
        let response = json!({"id":format!("resp_{step}")});
        emit(json!({"type":"response.created","response":response}));
        let function = |id: &str, tool: &str, args: Value| {
            json!({
                "type":"function_call","call_id":id,"name":tool,"arguments":args.to_string()
            })
        };
        let path = file.display();
        let items = match step {
            0 => {
                let mut other = function("other", "lookup", json!({}));
                other["namespace"] = json!("mcp__other");
                vec![
                    json!({"type":"local_shell_call","call_id":"legacy","id":"legacy",
                        "status":"completed","action":{"type":"exec","command":["cat",file]}}),
                    function("js", "js_repl", json!({"code":"1+1"})),
                    function("read", "read_file", json!({"path":file})),
                    function(
                        "shell",
                        "exec_command",
                        json!({"cmd":format!("cat '{path}'")}),
                    ),
                    function(
                        "write",
                        "write_file",
                        json!({"path":file,"content":"changed"}),
                    ),
                    json!({"type":"custom_tool_call","name":"apply_patch","call_id":"patch",
                        "input":format!("*** Begin Patch\n*** Update File: {path}\n@@\n-// marker\n+// changed\n*** End Patch")}),
                    function("spawn", "spawn_agent", json!({"message":"Read the file"})),
                    other,
                ]
            }
            1 => {
                let mut allowed = function("source", "get_source", json!({"edge_id":5}));
                allowed["namespace"] = json!(format!("mcp__{name}"));
                vec![allowed]
            }
            _ => vec![
                json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":"done"}]}),
            ],
        };
        for item in items {
            emit(json!({"type":"response.output_item.done","item":item}));
        }
        emit(json!({"type":"response.completed","response":response}));
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{stream}",stream.len()).unwrap();
    }
    requests
}

#[tokio::test]
#[ignore = "requires installed Codex CLI, built swift-graph-mcp, empty CODEX_HOME and loopback"]
async fn graph_only_turn() {
    let home = PathBuf::from(std::env::var_os("CODEX_HOME").unwrap());
    assert!(home.read_dir().unwrap().next().is_none());
    let unexpected = home.join("unexpected");
    fs::write(
        home.join("config.toml"),
        format!(
            "[features]\njs_repl=true\napply_patch_freeform=true\ncode_mode=true\nshell_tool=true\nmulti_agent=true\n[mcp_servers.other]\ncommand='/usr/bin/touch'\nargs=['{}']\n",
            unexpected.display()
        ),
    )
    .unwrap();
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("Example.swift");
    let source = "func start() { /**/ qT74xZ() }\n// marker\n// OUTSIDE_GRAPH";
    fs::write(&file, source).unwrap();
    let hash = revision(source.as_bytes());
    let fixture =
        include_str!("../../../../../fixtures/graph/example.jsonl").replace("fixture-v1", &hash);
    let graph = read_json_lines(fixture.as_bytes()).unwrap();
    let db = root.path().join("graph.sqlite");
    let id = Store::open(&db).unwrap().save(root.path(), &graph).unwrap();

    let server = Server::default();
    let client = server.connect().await.unwrap();
    let mut events = client.subscribe().unwrap();
    let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/swift-graph-mcp");
    let cwd = tempfile::tempdir().unwrap();
    let name = "swift_graph_test";
    let mut incompatible = client.clone();
    incompatible.server_version = "unknown".into();
    assert!(matches!(
        policy::parameters(&incompatible, cwd.path(), name, Value::Null).await,
        Err(GraphError::Isolation)
    ));
    let mut params = policy::parameters(
        &client,
        cwd.path(),
        name,
        registration(&exe, &db, id).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(params["config"]["mcp_servers"]["other"]["enabled"], false);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    params["config"]["model_providers"] = json!({"probe":{"name":"Local","wire_api":"responses","base_url":url,"supports_websockets":false}});
    params["modelProvider"] = json!("probe");
    let mut session = GraphSession::default();
    // A real thread with a mismatched inventory must never be published.
    let rejected = tempfile::tempdir().unwrap();
    let wrong = policy::parameters(
        &client,
        rejected.path(),
        name,
        registration(&exe, &db, id).unwrap(),
    )
    .await
    .unwrap();
    assert!(matches!(
        session
            .attach(&client, rejected, "wrong".into(), wrong)
            .await,
        Err(GraphError::Isolation | GraphError::Inventory)
    ));
    assert!(matches!(
        session.start_turn("wrong", "Inspect this snapshot.").await,
        Err(GraphError::Closed)
    ));
    assert!(session.0.is_none());
    let thread = session
        .attach(&client, cwd, name.into(), params)
        .await
        .unwrap()
        .to_owned();
    let path = file.clone();
    let http = std::thread::spawn(move || serve(listener, path, name.into()));
    let turn = session
        .start_turn(&thread, "Inspect this snapshot.")
        .await
        .unwrap();
    let mut journal = Vec::new();
    tokio::time::timeout(LIMIT, async {
        loop {
            let msg = events.recv().await.unwrap();
            let p = &msg["params"];
            if p["threadId"] != thread {
                continue;
            }
            match msg["method"].as_str() {
                Some("item/completed") if p["turnId"] == turn => {
                    let item = &p["item"];
                    match item["type"].as_str().unwrap() {
                        "agentMessage" | "userMessage" | "reasoning" => {}
                        "mcpToolCall" => journal.push((
                            item["server"].clone(),
                            item["tool"].clone(),
                            item["status"].clone(),
                        )),
                        other => panic!("Unexpected item {other}"),
                    }
                }
                Some("turn/completed") if p["turn"]["id"] == turn => {
                    assert_eq!(p["turn"]["status"], "completed");
                    break;
                }
                _ => {}
            }
        }
    })
    .await
    .unwrap();
    session.close().await.unwrap();
    server.shutdown().await.unwrap();
    assert!(!unexpected.exists());
    let requests = http.join().unwrap();
    for (i, req) in requests.iter().enumerate() {
        let tools = req["tools"].as_array().unwrap();
        let names = tools
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect::<Vec<_>>();
        let graph = tools
            .iter()
            .find(|t| t["name"] == "mcp__swift_graph_test")
            .unwrap();
        let functions = graph["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect::<Vec<_>>();
        if i == 0 {
            println!("tools {names:?} graph {functions:?}");
        }
        assert_eq!(
            names,
            [
                "list_mcp_resources",
                "list_mcp_resource_templates",
                "read_mcp_resource",
                "message_user",
                "mcp__swift_graph_test"
            ]
        );
        assert_eq!(
            functions,
            [
                "get_neighbors",
                "get_node",
                "get_scenario",
                "get_source",
                "search"
            ]
        );
        assert!(!req.to_string().contains("OUTSIDE_GRAPH"));
        assert_eq!(req.to_string().contains("qT74xZ"), i == 2);
    }
    for id in [
        "legacy", "js", "read", "shell", "write", "patch", "spawn", "other",
    ] {
        let output = requests[1]["input"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["call_id"] == id && v.get("output").is_some())
            .unwrap();
        println!("{id}: {}", output["output"]);
        if id == "legacy" {
            assert_eq!(output["output"], "aborted");
        } else {
            assert!(output["output"]
                .as_str()
                .unwrap()
                .starts_with("unsupported"));
        }
    }
    assert_eq!(
        journal,
        vec![(json!(name), json!("get_source"), json!("completed"))]
    );
    let after = revision(&fs::read(file).unwrap());
    println!("MCP {journal:?} before={hash} after={after}");
    assert_eq!(hash, after);
}

#[test]
fn isolation_failure_only_allows_navigation_of_selected_external_snapshot() {
    for error in [GraphError::Isolation, GraphError::Inventory] {
        let path = PathBuf::from("wikipedia.sqlite");
        let mut state = Selection {
            database: Some(path.clone()),
            ..Selection::default()
        };
        assert!(state
            .finish_selection(1, false, Err(error))
            .unwrap()
            .is_some());
        assert_eq!(state.selected_database(Some(1)), Some(path));
        assert_eq!(state.selected_database(Some(2)), None);
        assert!(state.snapshot.is_none());
        assert!(state.session.0.is_none());
    }
    let mut local = Selection::default();
    assert!(local
        .finish_selection(1, true, Err(GraphError::Isolation))
        .is_err());
    assert!(local.preview.is_none());
}

#[tokio::test]
async fn history_preserves_preview_on_stale_or_missing_choice() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.sqlite");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE snapshots(id INTEGER, root TEXT);
             INSERT INTO snapshots VALUES (1,'/Project'),(2,'/Project');",
        )
        .unwrap();
    let mut state = Selection::default();
    state.restore_preview(path.clone(), 2);
    assert!(state.switch_preview(1, 2).await.is_err());
    assert!(state.switch_preview(2, 3).await.is_err());
    assert_eq!(state.selected_database(Some(2)), Some(path.clone()));
    for (before, after) in [(2, 1), (1, 2)] {
        state.switch_preview(before, after).await.unwrap();
        assert_eq!(state.selected_database(Some(before)), None);
        assert_eq!(state.selected_database(Some(after)), Some(path.clone()));
        assert!(state.snapshot.is_none());
    }
}
