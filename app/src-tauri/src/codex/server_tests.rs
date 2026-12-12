//
//  server_tests.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

const LIMIT: Duration = Duration::from_secs(5);

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let cli = dir.path().join("codex");
    fs::write(
        &cli,
        r#"#!/usr/bin/env python3
import json, os, sys, time

def emit(**fields):
    print(json.dumps(fields), flush=True)

assert sys.argv[1:] == ["app-server", "--listen", "stdio://"]
init = json.loads(input())
assert init["method"] == "initialize"
assert init["params"]["clientInfo"]["name"] == "swift_graph"
emit(id=init["id"], result={"userAgent": "fixture"})
assert json.loads(input()) == {"method": "initialized"}
for line in sys.stdin:
    req = json.loads(line)
    method, rid = req["method"], req["id"]
    if method == "pair":
        emit(method="waiting")
        second = json.loads(input())
        assert rid != second["id"]
        emit(method="approval", id=rid)
        assert json.loads(input())["error"]["code"] == -32601
        emit(id=999, result="unknown")
        emit(id=second["id"], result=second["params"])
        emit(method="turn/completed", params={"ok": True})
        emit(id=rid, result=req["params"])
    elif method == "hang":
        time.sleep(60)
    elif method == "crash":
        input()
        os._exit(17)
    elif method == "error":
        emit(id=rid, error={"code": -32000, "message": "private"})
    elif method == "broken":
        print("not JSON", flush=True)
    else:
        emit(id=rid, result=os.getpid())
"#,
    )
    .unwrap();
    fs::set_permissions(cli, fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

#[tokio::test]
async fn reverse_replies_and_separate_notifications() {
    let dir = fixture();
    let server = Server::default();
    let path = dir.path().join("codex");
    let (a, b) = tokio::join!(server.start(&path, LIMIT), server.start(&path, LIMIT));
    let (a, b) = (a.unwrap(), b.unwrap());
    let mut events = a.subscribe().unwrap();
    let (first, second) = tokio::join!(
        a.request("pair", json!("one"), LIMIT),
        b.request("pair", json!("two"), LIMIT)
    );
    assert_eq!(first, Ok(json!("one")));
    assert_eq!(events.try_recv().unwrap()["method"], "waiting");
    assert_eq!(second, Ok(json!("two")));
    assert_eq!(
        events.try_recv().unwrap(),
        json!({"method":"turn/completed","params":{"ok":true}})
    );
    assert_eq!(
        a.request("error", Value::Null, LIMIT).await,
        Err(Error::Rpc(-32000))
    );
    assert_eq!(
        a.request("broken", Value::Null, LIMIT).await,
        Err(Error::Protocol)
    );
    server.shutdown().await.unwrap();
    assert!(matches!(
        events.try_recv(),
        Err(broadcast::error::TryRecvError::Closed)
    ));
}

#[tokio::test]
async fn crash_fails_all_waiters_and_next_start_reinitializes() {
    let dir = fixture();
    let path = dir.path().join("codex");
    let server = Server::default();
    let client = server.start(&path, LIMIT).await.unwrap();
    let pid = client.request("pid", Value::Null, LIMIT).await.unwrap();
    let (a, b) = tokio::join!(
        client.request("crash", Value::Null, LIMIT),
        client.request("crash", Value::Null, LIMIT)
    );
    assert_eq!((a, b), (Err(Error::Closed), Err(Error::Closed)));
    let next = server.start(&path, LIMIT).await.unwrap();
    assert_ne!(next.request("pid", Value::Null, LIMIT).await.unwrap(), pid);
    server.shutdown().await.unwrap();
    assert!(matches!(
        server.start(&path, LIMIT).await,
        Err(Error::Closed)
    ));
}

#[tokio::test]
async fn timeout_reaps_hung_child_before_restart() {
    let dir = fixture();
    let path = dir.path().join("codex");
    let server = Server::default();
    let client = server.start(&path, LIMIT).await.unwrap();
    let pid = client.request("pid", Value::Null, LIMIT).await.unwrap();
    assert_eq!(
        client
            .request("hang", Value::Null, Duration::from_millis(100))
            .await,
        Err(Error::Timeout)
    );
    let next = timeout(LIMIT, server.start(&path, LIMIT))
        .await
        .unwrap()
        .unwrap();
    assert_ne!(next.request("pid", Value::Null, LIMIT).await.unwrap(), pid);
    server.shutdown().await.unwrap();
}

#[tokio::test]
#[ignore = "requires installed Codex CLI"]
async fn installed_app_server() {
    let server = Server::default();
    let client = server.connect().await.unwrap();
    let response = client
        .request("account/read", json!({"refreshToken":false}), LIMIT)
        .await
        .unwrap();
    assert!(response.get("account").is_some());
    assert!(response["requiresOpenaiAuth"].is_boolean());
    server.shutdown().await.unwrap();
    assert!(client.requests.is_closed());
}

#[tokio::test]
async fn shutdown_interrupts_unanswered_request() {
    let dir = fixture();
    let server = Server::default();
    let client = server
        .start(&dir.path().join("codex"), LIMIT)
        .await
        .unwrap();
    let mut notifications = client.subscribe().unwrap();
    let request = tokio::spawn(async move { client.request("pair", Value::Null, LIMIT).await });
    let event = timeout(LIMIT, notifications.recv()).await.unwrap().unwrap();
    assert_eq!(event["method"], "waiting");
    server.shutdown().await.unwrap();
    assert_eq!(request.await.unwrap(), Err(Error::Closed));
}
