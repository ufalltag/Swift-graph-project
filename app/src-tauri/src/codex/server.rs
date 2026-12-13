//
//  server.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use serde_json::{json, Value};
use std::{collections::HashMap, path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{broadcast, mpsc, oneshot, watch, Mutex},
    task::JoinHandle,
    time::timeout,
};

#[derive(Debug, thiserror::Error, PartialEq, Clone, Copy)]
pub enum Error {
    #[error("Не удалось запустить Codex App Server")]
    Spawn,
    #[error("Соединение с Codex App Server закрыто")]
    Closed,
    #[error("Codex App Server не ответил вовремя")]
    Timeout,
    #[error("Некорректное сообщение Codex App Server")]
    Protocol,
    #[error("Ошибка Codex App Server ({0})")]
    Rpc(i64),
    #[error("{0}")]
    RequestFailed(&'static str),
    #[error("Не удалось дождаться остановки Codex App Server")]
    Shutdown,
}

impl Error {
    pub(super) fn user_message(self) -> &'static str {
        match self {
            Self::Closed | Self::Shutdown | Self::Spawn => super::limits::STOPPED,
            Self::RequestFailed(message) => message,
            Self::Timeout => "Codex не ответил вовремя. Повторите подключение.",
            _ => super::limits::UNKNOWN,
        }
    }
}

type Reply = Result<Value, Error>;

struct Request {
    method: String,
    params: Value,
    reply: oneshot::Sender<Reply>,
}

#[derive(Clone)]
pub struct Client {
    pub(super) server_version: String,
    requests: mpsc::Sender<Request>,
    events: broadcast::WeakSender<Value>,
    stop: watch::Sender<bool>,
}

impl Client {
    pub fn subscribe(&self) -> Result<broadcast::Receiver<Value>, Error> {
        Ok(self.events.upgrade().ok_or(Error::Closed)?.subscribe())
    }

    /// A timeout invalidates the session. A partially written request cannot be retried safely.
    pub(super) async fn request(&self, method: &str, params: Value, limit: Duration) -> Reply {
        if *self.stop.borrow() {
            return Err(Error::Closed);
        }
        let (reply, result) = oneshot::channel();
        let request = Request {
            method: method.to_owned(),
            params,
            reply,
        };
        timeout(limit, async {
            self.requests
                .send(request)
                .await
                .map_err(|_| Error::Closed)?;
            result.await.map_err(|_| Error::Closed)?
        })
        .await
        .unwrap_or_else(|_| {
            self.stop.send_replace(true);
            Err(Error::Timeout)
        })
    }
}

struct Session {
    client: Client,
    task: JoinHandle<Result<(), Error>>,
}

impl Session {
    async fn stop(self) -> Result<(), Error> {
        self.client.stop.send_replace(true);
        self.task.await.map_err(|_| Error::Shutdown)?
    }
}

#[derive(Default)]
struct Lifecycle {
    session: Option<Session>,
    closed: bool,
}

#[derive(Default)]
pub struct Server(Mutex<Lifecycle>);

impl Server {
    pub async fn connect(&self) -> Result<Client, Error> {
        let path = super::executable().ok_or(Error::Spawn)?;
        self.start(&path, Duration::from_secs(8)).await
    }

    pub(super) async fn start(&self, path: &Path, limit: Duration) -> Result<Client, Error> {
        // Serialize only startup and teardown. Each caller gets its own request handle.
        let mut lifecycle = self.0.lock().await;
        if lifecycle.closed {
            return Err(Error::Closed);
        }
        if let Some(session) = &lifecycle.session {
            if !*session.client.stop.borrow() && !session.client.requests.is_closed() {
                return Ok(session.client.clone());
            }
        }
        if let Some(old) = lifecycle.session.take() {
            old.stop().await?;
        }
        let child = Command::new(path)
            .args(["app-server", "--listen", "stdio://"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| Error::Spawn)?;
        let (requests, receiver) = mpsc::channel(32);
        let (events, _) = broadcast::channel(256);
        let (stop, stopped) = watch::channel(false);
        let task = tokio::spawn(supervise(child, receiver, events.clone(), stopped));
        let mut client = Client {
            server_version: String::new(),
            requests,
            events: events.downgrade(),
            stop,
        };
        let params = json!({
            "clientInfo":{"name":"swift_graph", "title":"Swift Graph", "version":env!("CARGO_PKG_VERSION")},
            "capabilities":{"experimentalApi":true}
        });
        let info = match client.request("initialize", params, limit).await {
            Ok(info) => info,
            Err(error) => {
                Session { client, task }.stop().await?;
                return Err(error);
            }
        };
        client.server_version = info["userAgent"]
            .as_str()
            .and_then(|ua| ua.split_whitespace().next())
            .and_then(|name| name.strip_prefix("swift_graph/"))
            .unwrap_or_default()
            .to_owned();
        lifecycle.session = Some(Session {
            client: client.clone(),
            task,
        });
        Ok(client)
    }

    pub fn on_exit(&self) {
        if let Err(error) = tauri::async_runtime::block_on(self.shutdown()) {
            eprintln!("{error}");
        }
    }

    pub async fn shutdown(&self) -> Result<(), Error> {
        let mut lifecycle = self.0.lock().await;
        lifecycle.closed = true;
        if let Some(session) = lifecycle.session.take() {
            session.stop().await?;
        }
        Ok(())
    }
}

async fn supervise(
    mut child: Child,
    mut requests: mpsc::Receiver<Request>,
    events: broadcast::Sender<Value>,
    mut stopped: watch::Receiver<bool>,
) -> Result<(), Error> {
    let stdin = child.stdin.take().ok_or(Error::Spawn)?;
    let stdout = child.stdout.take().ok_or(Error::Spawn)?;
    let mut pending = HashMap::new();
    let error = tokio::select! {
        _ = stopped.changed() => Error::Closed,
        _ = child.wait() => Error::Closed,
        error = transport(stdin, stdout, &mut requests, events, &mut pending) => error,
    };
    requests.close();
    for reply in pending.into_values() {
        let _ = reply.send(Err(error));
    }
    drop(requests);
    // Closing stdin requests a normal exit. Reap even an unresponsive child.
    match timeout(Duration::from_secs(1), child.wait()).await {
        Ok(status) => status.map(|_| ()).map_err(|_| Error::Shutdown),
        Err(_) => child.kill().await.map_err(|_| Error::Shutdown),
    }
}

async fn send(stdin: &mut ChildStdin, message: Value) -> Result<(), Error> {
    let mut bytes = serde_json::to_vec(&message).map_err(|_| Error::Protocol)?;
    bytes.push(b'\n');
    stdin.write_all(&bytes).await.map_err(|_| Error::Closed)
}

async fn transport(
    mut stdin: ChildStdin,
    stdout: ChildStdout,
    requests: &mut mpsc::Receiver<Request>,
    events: broadcast::Sender<Value>,
    pending: &mut HashMap<u64, oneshot::Sender<Reply>>,
) -> Error {
    let mut lines = BufReader::new(stdout).lines();
    let mut next = 0u64;
    loop {
        tokio::select! {
            request = requests.recv() => {
                let Some(request) = request else { return Error::Closed };
                if request.reply.is_closed() { continue; }
                let id = next;
                next += 1;
                pending.insert(id, request.reply);
                let message = json!({"id":id, "method":request.method, "params":request.params});
                if let Err(error) = send(&mut stdin, message).await { return error; }
            }
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { return Error::Closed };
                if let Err(error) = dispatch(&line, &mut stdin, &events, pending).await {
                    return error;
                }
            }
        }
    }
}

async fn dispatch(
    line: &str,
    stdin: &mut ChildStdin,
    events: &broadcast::Sender<Value>,
    pending: &mut HashMap<u64, oneshot::Sender<Reply>>,
) -> Result<(), Error> {
    let mut message: Value = serde_json::from_str(line).map_err(|_| Error::Protocol)?;
    if message["method"].is_string() {
        if let Some(id) = message.get("id") {
            // Server requests use an independent ID space. Never grant an approval.
            let rejection = json!({"id":id,"error":{"code":-32601,"message":"Unsupported method"}});
            return send(stdin, rejection).await;
        }
        let _ = events.send(message);
        return Ok(());
    }
    let id = message["id"].as_u64().ok_or(Error::Protocol)?;
    if !pending.contains_key(&id) {
        return Ok(());
    }
    let result = match (message.get("result"), message.get("error")) {
        (Some(_), None) => Ok(message["result"].take()),
        (None, Some(error)) => {
            let code = error["code"].as_i64().ok_or(Error::Protocol)?;
            let message = super::limits::failure(&error["data"]["codexErrorInfo"]);
            Err(match code {
                401 => Error::RequestFailed(super::limits::AUTH),
                429 => Error::RequestFailed(super::limits::LIMIT),
                _ if message != super::limits::UNKNOWN => Error::RequestFailed(message),
                _ => Error::Rpc(code),
            })
        }
        _ => return Err(Error::Protocol),
    };
    // Only the handshake can use ID zero. Publish the client after both writes.
    if let (0, Ok(info)) = (id, &result) {
        if !info["userAgent"].is_string() {
            return Err(Error::Protocol);
        }
        send(stdin, json!({"method":"initialized"})).await?;
    }
    if let Some(reply) = pending.remove(&id) {
        let _ = reply.send(result);
    }
    Ok(())
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
