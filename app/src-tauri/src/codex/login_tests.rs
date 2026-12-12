//
//  login_tests.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

async fn fixture(mode: &str) -> (tempfile::TempDir, Server, Client) {
    let dir = tempfile::tempdir().unwrap();
    let cli = dir.path().join("codex");
    fs::write(dir.path().join("mode"), mode).unwrap();
    fs::write(&cli, r#"#!/usr/bin/env python3
import json, sys, pathlib
root = pathlib.Path(__file__).parent
mode = (root / "mode").read_text()
account = {"type":"chatgpt"} if mode == "existing" else None
def emit(**args):
    print(json.dumps(args), flush=True)
for line in sys.stdin:
    r = json.loads(line)
    method = r["method"]
    if method == "initialized":
        continue
    if method == "initialize":
        emit(id=r["id"], result={"userAgent":"Test"})
    elif method == "account/read":
        assert r["params"] == {"refreshToken":False}
        emit(id=r["id"], result={"account": account})
    elif method == "account/login/start":
        assert r["params"] == {"type":"chatgpt"}
        url = "https://auth.openai.com/authorize?state=private"
        if mode == "unsafe":
            url = "https://auth.openai.com.invalid/"
        emit(id=r["id"], result={"type":"chatgpt","loginId":"new","authUrl":url})
        emit(method="account/login/completed", params={"loginId":"old","success":False})
        if mode == "success":
            account = {"type":"chatgpt"}
        elif mode == "key":
            account = {"type":"apiKey"}
        if mode != "cancel":
            emit(method="account/login/completed", params={"loginId":"new","success":mode != "failure","error":"private"})
    elif method == "account/login/cancel":
        assert r["params"] == {"loginId":"new"}
        (root / "cancelled").touch()
        emit(id=r["id"], result={"status":"canceled"})
    else:
        sys.exit(1)
"#).unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    let server = Server::default();
    let client = server.start(&cli, RPC).await.unwrap();
    (dir, server, client)
}

#[tokio::test]
async fn existing_account_needs_no_browser() {
    let (_dir, server, client) = fixture("existing").await;
    let login = Login::default();
    assert!(login.check_project(&server).await.is_err());
    let result = authenticate(&client, login.begin().unwrap(), |_| async {
        panic!("unexpected browser")
    })
    .await;
    assert_eq!(result, Ok(true));
    server.shutdown().await.unwrap();
}

#[tokio::test]
async fn only_matching_success_and_chatgpt_account_unlock_project() {
    for mode in ["success", "failure", "key", "missing"] {
        let (_dir, server, client) = fixture(mode).await;
        let login = Login::default();
        let result = authenticate(&client, login.begin().unwrap(), |url| async move {
            assert_eq!(url, "https://auth.openai.com/authorize?state=private");
            Ok(())
        })
        .await;
        assert_eq!(
            result,
            if mode == "success" {
                Ok(true)
            } else {
                Err(FAILED)
            }
        );
        server.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn cancel_and_invalid_url_stop_the_matching_flow() {
    for mode in ["cancel", "unsafe"] {
        let (dir, server, client) = fixture(mode).await;
        let login = Login::default();
        let result = authenticate(&client, login.begin().unwrap(), |_| async {
            assert_eq!(mode, "cancel");
            assert!(login.begin().is_err());
            login.cancel()
        })
        .await;
        assert_eq!(
            result,
            if mode == "cancel" {
                Ok(false)
            } else {
                Err(BROWSER)
            }
        );
        assert!(dir.path().join("cancelled").exists());
        assert!(login.check_project(&server).await.is_err());
        assert!(login.begin().is_ok());
        server.shutdown().await.unwrap();
    }
}

#[tokio::test]
#[ignore = "requires installed CLI, isolated signed-out CODEX_HOME and localhost listener"]
async fn installed_cancel() {
    assert!(std::env::var_os("CODEX_HOME").is_some());
    let server = Server::default();
    let client = server.connect().await.unwrap();
    assert_eq!(account(&client).await, Ok(State::SignedOut));
    let login = Login::default();
    let result = authenticate(&client, login.begin().unwrap(), |_| async {
        login.cancel()
    })
    .await;
    assert_eq!(result, Ok(false));
    assert_eq!(account(&client).await, Ok(State::SignedOut));
    server.shutdown().await.unwrap();
}
