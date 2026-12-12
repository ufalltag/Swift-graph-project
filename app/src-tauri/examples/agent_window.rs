//
//  agent_window.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

// Manual window test. Only this executable uses loopback and an isolated Keychain item.
#[path = "agent_window/change.rs"]
mod change;
use swift_graph::{agent, chat, codex};

use security_framework::passwords::{delete_generic_password, get_generic_password};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
};
use tauri::Manager;

fn test_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut socket = stream.unwrap();
            let mut reader = BufReader::new(&socket);
            let mut lines = reader.by_ref().lines().map(Result::unwrap);
            let request = lines.next().unwrap();
            let headers = lines
                .take_while(|line| !line.is_empty())
                .collect::<Vec<_>>();
            let valid = headers
                .iter()
                .any(|line| line.eq_ignore_ascii_case("Authorization: Bearer test-success"));
            if valid && request == "POST /v1/chat/completions HTTP/1.1" {
                let size = headers
                    .iter()
                    .find_map(|h| {
                        h.to_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|s| s.parse::<usize>().unwrap())
                    })
                    .unwrap();
                let mut data = vec![0; size];
                reader.read_exact(&mut data).unwrap();
                let result = change::respond(serde_json::from_slice(&data).unwrap()).to_string();
                write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{result}",result.len()).unwrap();
                continue;
            }
            assert_eq!(request, "GET /v1/models/gpt-5-mini HTTP/1.1");
            let (status, body) = if valid {
                ("200 OK", r#"{"object":"model","id":"gpt-5-mini"}"#)
            } else {
                ("401 Unauthorized", "{}")
            };
            println!("Model check {status}");
            write!(socket,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    base
}

fn main() {
    let database = std::env::args_os()
        .nth(1)
        .map(|p| change::database(std::path::Path::new(&p)));
    let base = test_server();
    let service = format!("dev.ufalltag.swiftgraph.test.{}", std::process::id());
    let test_service = service.clone();
    tauri::Builder::default()
        .manage(codex::Server::default())
        .manage(tokio::sync::Mutex::new(codex::mcp::Selection::default()))
        .manage(codex::Login::default())
        .manage(agent::Agent::new(service, &base))
        .manage(std::sync::Arc::new(chat::Chat::default()))
        .invoke_handler(tauri::generate_handler![
            codex::codex_status,
            codex::mcp::open_snapshots,
            codex::mcp::select_snapshot,
            codex::mcp::close_snapshot,
            codex::login::connect_codex,
            codex::login::cancel_codex_login,
            chat::open_chat,
            chat::ask_change,
            agent::connect_agent,
            agent::choose_project
        ])
        .setup(|app| {
            app.get_webview_window("main")
                .unwrap()
                .set_title("Swift Graph — тест, используйте только test-success")?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .unwrap()
        .run(move |app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<codex::Server>().on_exit();
                if let Some(path) = &database {
                    std::fs::remove_file(path).unwrap();
                }
                if let Ok(value) = get_generic_password(&test_service, "OpenAI") {
                    delete_generic_password(&test_service, "OpenAI").unwrap();
                    assert!(value == b"test-success");
                    println!("Keychain round trip OK, test item deleted");
                }
            }
        });
}

#[test]
#[ignore = "requires macOS Keychain and a local HTTP listener"]
fn restore_only_verified_key() {
    let base = test_server();
    let service = format!("dev.ufalltag.swiftgraph.restore.{}", std::process::id());
    let fresh = || agent::Agent::new(service.clone(), &base);
    tauri::async_runtime::block_on(async {
        assert!(!fresh().connect(None).await.unwrap());
        assert!(fresh().connect(Some("test-reject".into())).await.is_err());
        assert!(!fresh().connect(None).await.unwrap());
        assert!(fresh().connect(Some("test-success".into())).await.unwrap());
        assert!(fresh().connect(Some("test-reject".into())).await.is_err());
        let restored = fresh().connect(None).await;
        delete_generic_password(&service, "OpenAI").unwrap();
        assert!(restored.unwrap());
        assert!(!fresh().connect(None).await.unwrap());
    });
}

#[test]
#[ignore = "requires ControlFlow export, Keychain and loopback HTTP"]
fn assess_parameter() {
    let path = change::database(std::path::Path::new(
        &std::env::var_os("CHAT_GRAPH").unwrap(),
    ));
    let service = format!("dev.ufalltag.swiftgraph.chat.{}", std::process::id());
    let agent = agent::Agent::new(service.clone(), &test_server());
    let chat = chat::Chat::default();
    chat.open(path.clone()).unwrap();
    let result = tauri::async_runtime::block_on(async {
        assert!(agent.connect(Some("test-success".into())).await.unwrap());
        chat.ask(
            &agent,
            "Как добавить параметр requestID в ArticleOpening.open(trace:)?".into(),
            String::new(),
        )
        .await
    });
    delete_generic_password(&service, "OpenAI").unwrap();
    std::fs::remove_file(path).unwrap();
    let reply = serde_json::to_value(result.unwrap()).unwrap();
    println!("{}", reply["assessment"]);
    assert_eq!(reply["sources"].as_array().unwrap().len(), 6);
    assert_eq!(reply["sources"][5]["certainty"], "possible");
    assert_eq!(
        reply["sources"][5]["location"]["file"],
        "Sources/Scenarios.swift"
    );
}
