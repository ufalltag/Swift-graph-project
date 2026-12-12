//
//  descriptions.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use security_framework::passwords::delete_generic_password;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
};
use swift_graph::{
    agent::Agent,
    graph::{read_json_lines, NodeId},
    query::{Query, Snapshot},
    store::Store,
};

struct TestService(String);
impl Drop for TestService {
    fn drop(&mut self) {
        let _ = delete_generic_password(&self.0, "OpenAI");
    }
}

fn server(listener: TcpListener) {
    for attempt in 0..5 {
        let (mut socket, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&socket);
        let mut request = String::new();
        reader.read_line(&mut request).unwrap();
        let mut size = 0;
        let mut authorized = false;
        for line in reader.by_ref().lines() {
            let line = line.unwrap().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("content-length: ") {
                size = value.parse().unwrap();
            }
            authorized |= line == "authorization: bearer test-only";
        }
        assert!(authorized);
        let mut body = vec![0; size];
        reader.read_exact(&mut body).unwrap();
        let mut status = "200 OK";
        let result = if attempt == 0 {
            assert_eq!(request, "GET /v1/models/gpt-5-mini HTTP/1.1\r\n");
            json!({"object":"model","id":"gpt-5-mini"})
        } else {
            assert_eq!(request, "POST /v1/chat/completions HTTP/1.1\r\n");
            let payload: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(payload["model"], "gpt-5-mini");
            assert_eq!(payload["store"], false);
            assert_eq!(payload["response_format"]["json_schema"]["strict"], true);
            let input: Value =
                serde_json::from_str(payload["messages"][1]["content"].as_str().unwrap()).unwrap();
            assert!(!payload.to_string().contains("PRIVATE"));
            if attempt == 2 {
                assert_eq!(input["event"], "cancel");
                assert_eq!(
                    input["facts"],
                    json!([{"index":0,"code":"func cancel() {}"}])
                );
                completion(
                    json!({"title":"Отмена","summary":"Обработчик cancel пуст.","citations":[0]}),
                )
            } else {
                assert_eq!(input["event"], "start");
                assert_eq!(input["facts"][0]["code"], "finish");
                assert_eq!(input["facts"][1]["certainty"], "possible");
                assert_eq!(input["facts"][2]["certainty"], "unresolved");
                if attempt == 1 {
                    status = "503 Service Unavailable";
                    json!({"error":"private error details"})
                } else {
                    completion(
                        json!({"title":"Завершение операции","summary":"Обработчик вызывает finish. Цель receiver.open() неизвестна.",
                        "citations":[if attempt==3 {99} else {0}]}),
                    )
                }
            }
        };
        let body = result.to_string();
        writeln!(socket,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
    }
}

fn completion(answer: Value) -> Value {
    json!({"choices":[{"finish_reason":"stop","message":{"content":answer.to_string()}}]})
}

fn scenario(reader: &Snapshot, entry: &str) -> Value {
    reader
        .execute(Query::GetScenario {
            id: NodeId(entry.into()),
            limit: None,
            offset: None,
        })
        .unwrap()
}

#[test]
#[ignore = "uses an isolated macOS Keychain item and loopback HTTP"]
fn retry_on_the_same_snapshot() {
    let root = std::env::temp_dir().join(format!("sg-description-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = root.join("Example.swift");
    let source = "func start() { /**/ finish() } // PRIVATE\nfunc cancel() {}";
    fs::write(&file, source).unwrap();
    let revision = Sha256::digest(source.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let rows = include_str!("../../../fixtures/graph/example.jsonl")
        .replacen(r#""kind": "method""#, r#""kind": "event""#, 1)
        .replace("fixture-v1", &revision);
    let leaf = json!({"version":1,"payload":{
        "record":"node","id":"cancel","module":"Example","identity":"syntax:cancel",
        "name":"cancel","kind":"event","declaration":{
            "file":"Example.swift","revision":revision,
            "start_byte":source.find("func cancel").unwrap(),"end_byte":source.len()
        }
    }});
    let graph = read_json_lines(format!("{}\n{leaf}", rows.trim_end()).as_bytes()).unwrap();
    let path = root.join("graph.sqlite");
    let mut store = Store::open(&path).unwrap();
    let id = store.save(&root, &graph).unwrap();
    let newer = store.save(&root, &graph).unwrap();
    let read = |id| Snapshot::new(Store::open_read_only(&path).unwrap(), id).unwrap();
    let reader = read(id);
    let before = scenario(&reader, "start");
    assert_eq!(before["items"], json!(["start", "finish"]));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let service = TestService(format!(
        "dev.ufalltag.swiftgraph.description.{}",
        std::process::id()
    ));
    let agent = Agent::new(
        service.0.clone(),
        &format!("http://{}", listener.local_addr().unwrap()),
    );
    let worker = std::thread::spawn(move || server(listener));
    tauri::async_runtime::block_on(async {
        assert!(agent.connect(Some("test-only".into())).await.unwrap());
        let run = || agent.describe_snapshot(path.clone(), id);
        for (expected, created, skipped) in [("503", 1, 0), ("ссылки на код", 0, 1)] {
            let report = run().await.unwrap();
            println!("{report:?}");
            assert_eq!(
                (report.snapshot, report.created, report.skipped),
                (id, created, skipped)
            );
            let leaf = scenario(&reader, "cancel");
            assert_eq!(leaf["edge_count"], 0);
            assert_eq!(leaf["description"]["title"], "Отмена");
            assert_eq!(leaf["description"]["uncertain"], false);
            assert_eq!(
                leaf["description"]["sources"][0]["start_byte"],
                source.find("func cancel").unwrap()
            );
            assert_eq!(scenario(&read(id), "cancel"), leaf);
            assert_eq!(report.failures.len(), 1);
            assert_eq!(report.failures[0].0, NodeId("start".into()));
            assert!(report.failures[0].1.contains(expected));
            assert_eq!(scenario(&reader, "start"), before);
            assert_eq!(
                reader
                    .execute(Query::GetSource {
                        edge_id: 5,
                        limit: None,
                        offset: None
                    })
                    .unwrap()["text"],
                "finish"
            );
        }
        let report = run().await.unwrap();
        println!("{report:?}");
        assert_eq!(
            (report.snapshot, report.created, report.skipped),
            (id, 1, 1)
        );
        assert!(report.failures.is_empty());
        let done = run().await.unwrap();
        assert_eq!((done.created, done.skipped), (0, 2));
        assert!(done.failures.is_empty());
        fs::write(&file, "changed").unwrap();
        let stale = agent.describe_snapshot(path.clone(), newer).await.unwrap();
        assert_eq!(stale.failures.len(), 2);
        assert!(stale
            .failures
            .iter()
            .all(|(_, message)| message.contains("Источник изменён")));
    });
    worker.join().unwrap();
    let after = scenario(&reader, "start");
    println!("{after}");
    assert_eq!(after["description"]["title"], "Завершение операции");
    assert_eq!(after["description"]["sources"][0]["start_byte"], 20);
    assert_eq!(after["description"]["sources"][0]["end_byte"], 26);
    assert_eq!(after["description"]["uncertain"], true);
    assert_eq!(scenario(&read(id), "start"), after);
    assert_eq!(scenario(&read(newer), "start"), before);
    for term in ["ЗАВЕРШЕНИЕ", "неизвестна"] {
        let hits = reader
            .execute(Query::Search {
                query: term.into(),
                limit: None,
                offset: None,
            })
            .unwrap();
        assert_eq!(hits["items"][0]["id"], "start");
        assert_eq!(hits["items"][0]["summary"], after["description"]["summary"]);
    }
    assert_eq!(store.save(&root, &graph).unwrap(), newer + 1);
    fs::remove_dir_all(root).unwrap();
}
