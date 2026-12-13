//
//  login.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::{Client, Server, State};
use serde_json::{json, Value};
use std::{
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tokio::{process::Command, sync::watch, time::timeout};

const RPC: Duration = Duration::from_secs(8);
const FAILED: &str = "Не удалось подтвердить вход через ChatGPT. Повторите подключение.";
const BROWSER: &str = "Не удалось открыть страницу входа. Проверьте браузер по умолчанию.";
const CANCEL: &str = "Codex не подтвердил отмену. Закройте страницу входа и проверьте подключение.";

#[derive(Default)]
pub struct Login {
    connected: AtomicBool,
    pending: Mutex<Option<watch::Sender<bool>>>,
}

impl Login {
    pub(super) fn set_connected(&self, connected: bool) {
        self.connected.store(connected, Ordering::Release);
    }

    pub(crate) async fn check_project(&self, server: &Server) -> Result<(), &'static str> {
        if !self.connected.load(Ordering::Acquire) {
            return Err("Сначала подключите Codex.");
        }
        let client = server.connect().await.map_err(|e| e.user_message())?;
        if !matches!(account(&client).await?, State::ChatGpt) {
            self.set_connected(false);
            return Err(super::limits::AUTH);
        }
        Ok(())
    }

    fn cancel(&self) -> Result<(), &'static str> {
        if let Some(sender) = self.pending.lock().map_err(|_| FAILED)?.as_ref() {
            sender.send_replace(true);
        }
        Ok(())
    }

    fn begin(&self) -> Result<watch::Receiver<bool>, &'static str> {
        let mut pending = self.pending.lock().map_err(|_| FAILED)?;
        if pending.as_ref().is_some_and(|sender| !sender.is_closed()) {
            return Err("Вход уже выполняется.");
        }
        self.set_connected(false);
        let (sender, receiver) = watch::channel(false);
        *pending = Some(sender);
        Ok(receiver)
    }
}

pub(super) async fn account(client: &Client) -> Result<State, &'static str> {
    let reply = client
        .request("account/read", json!({"refreshToken":false}), RPC)
        .await
        .map_err(|e| e.user_message())?;
    match reply.get("account") {
        Some(Value::Null) => Ok(State::SignedOut),
        Some(account) if account["type"] == "chatgpt" => Ok(State::ChatGpt),
        Some(account) if account["type"] == "apiKey" => Ok(State::ApiKey),
        _ => Err(FAILED),
    }
}

async fn open_browser(url: &str) -> Result<(), &'static str> {
    let mut command = Command::new("/usr/bin/open");
    command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    match timeout(RPC, command.status()).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        _ => Err(BROWSER),
    }
}

async fn cancel(client: &Client, id: &str) -> Result<(), &'static str> {
    let result = client
        .request("account/login/cancel", json!({"loginId":id}), RPC)
        .await
        .map_err(|_| CANCEL)?;
    if result["status"] == "canceled" || result["status"] == "notFound" {
        Ok(())
    } else {
        Err(CANCEL)
    }
}

async fn authenticate<F, Fut>(
    client: &Client,
    mut cancelled: watch::Receiver<bool>,
    open: F,
) -> Result<bool, &'static str>
where
    F: FnOnce(String) -> Fut,
    Fut: std::future::Future<Output = Result<(), &'static str>>,
{
    let existing = account(client).await?;
    if *cancelled.borrow() {
        return Ok(false);
    }
    if existing == State::ChatGpt {
        return Ok(true);
    }
    // Subscribe before login/start so an immediate completion cannot be missed.
    let mut events = client.subscribe().map_err(|_| FAILED)?;
    let result = client
        .request("account/login/start", json!({"type":"chatgpt"}), RPC)
        .await
        .map_err(|_| FAILED)?;
    let id = result["loginId"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(FAILED)?;
    let url = result["authUrl"]
        .as_str()
        .and_then(|s| reqwest::Url::parse(s).ok());
    let Some(url) = url.filter(|url| {
        result["type"] == "chatgpt"
            && url.scheme() == "https"
            && url.host_str() == Some("auth.openai.com")
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
    }) else {
        cancel(client, id).await?;
        return Err(BROWSER);
    };
    if *cancelled.borrow() {
        cancel(client, id).await?;
        return Ok(false);
    }
    if let Err(error) = open(url.into()).await {
        cancel(client, id).await?;
        return Err(error);
    }
    let completion = async {
        loop {
            let event = events.recv().await.map_err(|_| FAILED)?;
            if event["method"] == "account/login/completed" && event["params"]["loginId"] == id {
                return Ok::<_, &'static str>(event["params"]["success"] == true);
            }
        }
    };
    tokio::select! {
        biased;
        _ = cancelled.changed() => {
            cancel(client,id).await?;
            Ok(false)
        }
        outcome = timeout(Duration::from_secs(300),completion) => match outcome {
            Ok(Ok(true)) if account(client).await? == State::ChatGpt => Ok(true),
            Ok(Ok(_)) => Err(FAILED),
            _ => {
                cancel(client,id).await?;
                Err(FAILED)
            }
        }
    }
}

#[tauri::command]
pub async fn connect_codex(
    server: tauri::State<'_, Server>,
    login: tauri::State<'_, Login>,
) -> Result<bool, &'static str> {
    let cancelled = login.begin()?;
    let client = server.connect().await.map_err(|_| FAILED)?;
    let connected = authenticate(
        &client,
        cancelled,
        |url| async move { open_browser(&url).await },
    )
    .await?;
    login.set_connected(connected);
    Ok(connected)
}

#[tauri::command]
pub fn cancel_codex_login(login: tauri::State<'_, Login>) -> Result<(), &'static str> {
    login.cancel()
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod tests;
