//
//  agent_window.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

// Manual window test. Only this executable uses loopback and an isolated Keychain item.
#[path = "../src/agent.rs"]
mod agent;

use security_framework::passwords::{delete_generic_password, get_generic_password};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
};
use tauri::Manager;

fn test_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut socket = stream.unwrap();
            let mut lines = BufReader::new(&socket).lines().map(Result::unwrap);
            assert_eq!(lines.next().unwrap(), "GET /v1/models/gpt-5-mini HTTP/1.1");
            let headers = lines
                .take_while(|line| !line.is_empty())
                .collect::<Vec<_>>();
            let valid = headers
                .iter()
                .any(|line| line.eq_ignore_ascii_case("Authorization: Bearer test-success"));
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
    let base = test_server();
    let service = format!("dev.ufalltag.swiftgraph.test.{}", std::process::id());
    let test_service = service.clone();
    tauri::Builder::default()
        .manage(agent::Agent::new(service, &base))
        .invoke_handler(tauri::generate_handler![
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
        .run(move |_, event| {
            if let tauri::RunEvent::Exit = event {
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
