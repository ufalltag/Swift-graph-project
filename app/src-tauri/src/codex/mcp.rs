//
//  mcp.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

pub mod conversation;
mod policy;
pub(super) use policy::MODEL;
#[cfg(test)]
mod comparison;
#[cfg(test)]
mod tests;

use super::{Client, Error, Login, Server};
use crate::{query, store::Store};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{Manager, State};
use tempfile::TempDir;
use tokio::sync::Mutex;

const LIMIT: Duration = Duration::from_secs(30);
const INVALID: &str = "Не удалось открыть базу снимков Swift Graph.";
const UNAVAILABLE: &str =
    "Не удалось подключить инструменты снимка. Проверьте Codex и установку Swift Graph.";

#[derive(Debug, thiserror::Error)]
pub enum GraphError {
    #[error(transparent)]
    Transport(#[from] Error),
    #[error("Не удалось подготовить пути MCP")]
    Path,
    #[error("Codex не подтвердил инструменты Swift Graph")]
    Inventory,
    #[error("Не удалось подтвердить изоляцию Codex. Режим графа отключён.")]
    Isolation,
    #[error("Контекст снимка закрыт")]
    Closed,
    #[error("Ошибка инструмента Swift Graph: {0}")]
    Tool(String),
}

impl GraphError {
    pub(super) fn message(&self) -> &'static str {
        match self {
            Self::Transport(error) => error.user_message(),
            Self::Isolation | Self::Inventory => {
                "Изоляция Codex не подтверждена. Режим графа отключён."
            }
            _ => UNAVAILABLE,
        }
    }
}

/// The thread and its registration are inseparable. Neither is supplied by the webview.
struct Context {
    client: Client,
    thread: String,
    name: String,
    _cwd: TempDir,
    references: crate::chat::codex::References,
}

impl Context {
    async fn discover(&self) -> Result<(), GraphError> {
        let reply = self
            .client
            .request(
                "mcpServerStatus/list",
                json!({"threadId":self.thread}),
                LIMIT,
            )
            .await?;
        policy::inventory(&reply, &self.name)
    }

    async fn close(self) -> Result<(), GraphError> {
        self.client
            .request("thread/unsubscribe", json!({"threadId":self.thread}), LIMIT)
            .await?;
        Ok(())
    }
}

#[derive(Default)]
pub struct GraphSession(Option<Context>);

fn registration(executable: &Path, database: &Path, snapshot: i64) -> Result<Value, GraphError> {
    let executable = executable.canonicalize().map_err(|_| GraphError::Path)?;
    let database = database.canonicalize().map_err(|_| GraphError::Path)?;
    let registration = json!({
        "command": executable.to_str().ok_or(GraphError::Path)?,
        "args":[database.to_str().ok_or(GraphError::Path)?, snapshot.to_string()],
        "required":true, "default_tools_approval_mode":"approve",
        "enabled_tools":query::tools().iter().map(|t|t["name"].clone()).collect::<Vec<_>>()
    });
    Ok(registration)
}

impl GraphSession {
    /// Switching takes exclusive access, including while a previous call is in flight.
    pub async fn select(
        &mut self,
        client: &Client,
        executable: &Path,
        database: &Path,
        snapshot: i64,
    ) -> Result<&str, GraphError> {
        self.close().await?;
        let cwd = tempfile::Builder::new()
            .prefix("swift_graph_")
            .tempdir()
            .map_err(|_| GraphError::Path)?;
        let name = cwd
            .path()
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(GraphError::Path)?
            .to_owned();
        let registration = registration(executable, database, snapshot)?;
        let params = policy::parameters(client, cwd.path(), &name, registration).await?;
        self.attach(client, cwd, name, params).await
    }

    async fn attach(
        &mut self,
        client: &Client,
        cwd: TempDir,
        name: String,
        params: Value,
    ) -> Result<&str, GraphError> {
        let reply = client
            .request("thread/start", params.clone(), LIMIT)
            .await?;
        let thread = reply["thread"]["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or(Error::Protocol)?
            .to_owned();
        let context = Context {
            client: client.clone(),
            thread,
            name,
            _cwd: cwd,
            references: Default::default(),
        };
        if let Err(error) = policy::confirm(&reply, &params) {
            context.close().await?;
            return Err(error);
        }
        if let Err(error) = context.discover().await {
            context.close().await?;
            return Err(error);
        }
        Ok(&self.0.insert(context).thread)
    }

    pub async fn close(&mut self) -> Result<(), GraphError> {
        if let Some(context) = self.0.take() {
            // An exited process has already released its subscriptions.
            match context.close().await {
                Ok(()) | Err(GraphError::Transport(Error::Closed)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Only plain text can enter an isolated turn. Callers cannot attach files,
    /// override the environment or substitute a different model or tool set.
    pub async fn start_turn(&self, thread: &str, text: &str) -> Result<String, GraphError> {
        let context = self
            .0
            .as_ref()
            .filter(|c| c.thread == thread)
            .ok_or(GraphError::Closed)?;
        context.discover().await?;
        let params = json!({"threadId":thread,"environments":[],
            "input":[{"type":"text","text":text}]});
        let reply = context.client.request("turn/start", params, LIMIT).await?;
        reply["turn"]["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or(Error::Protocol.into())
    }

    pub async fn call(
        &self,
        thread: &str,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, GraphError> {
        let context = self
            .0
            .as_ref()
            .filter(|c| c.thread == thread)
            .ok_or(GraphError::Closed)?;
        serde_json::from_value::<query::Query>(json!({"name":tool,"arguments":arguments}))
            .map_err(|_| Error::Protocol)?;
        let params = json!({
            "threadId": context.thread, "server": context.name,
            "tool": tool, "arguments": arguments
        });
        let result = context
            .client
            .request("mcpServer/tool/call", params, LIMIT)
            .await?;
        let block = &result["content"][0];
        let text = block["text"]
            .as_str()
            .filter(|_| block["type"] == "text")
            .ok_or(Error::Protocol)?;
        if result["isError"] == true {
            return Err(GraphError::Tool(text.to_owned()));
        }
        serde_json::from_str(text).map_err(|_| Error::Protocol.into())
    }
}

#[derive(Default)]
pub struct Selection {
    database: Option<PathBuf>,
    snapshot: Option<i64>,
    preview: Option<i64>,
    session: GraphSession,
}

impl Selection {
    // Restoring a view never grants the agent a live session.
    pub(crate) fn restore_preview(&mut self, database: PathBuf, snapshot: i64) {
        self.database = Some(database);
        self.snapshot = None;
        self.preview = Some(snapshot);
    }

    pub(crate) fn selected_database(&self, snapshot: Option<i64>) -> Option<PathBuf> {
        if snapshot.is_some() && self.snapshot.or(self.preview) == snapshot {
            self.database.clone()
        } else {
            None
        }
    }
}

async fn read_history(path: PathBuf) -> Result<(PathBuf, Vec<(i64, String)>), &'static str> {
    tokio::task::spawn_blocking(move || {
        let snapshots = Store::open_read_only(&path)?.snapshots()?;
        Ok::<_, crate::store::StoreError>((path, snapshots))
    })
    .await
    .map_err(|_| INVALID)?
    .map_err(|_| INVALID)
}

#[tauri::command]
pub async fn open_snapshots(
    agent: State<'_, crate::agent::Agent>,
    codex: bool,
    server: State<'_, Server>,
    login: State<'_, Login>,
    selection: State<'_, Mutex<Selection>>,
) -> Result<Option<Vec<(i64, String)>>, &'static str> {
    agent.check_connection(&server, &login, codex).await?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Откройте доверенную базу снимков Swift Graph")
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_owned();
    let (path, snapshots) = read_history(path).await?;
    if snapshots.is_empty() {
        return Err("В базе нет снимков Swift Graph.");
    }
    let mut state = selection.lock().await;
    state.session.close().await.map_err(|_| UNAVAILABLE)?;
    state.restore_preview(path, snapshots[0].0);
    Ok(Some(snapshots))
}

impl Selection {
    async fn switch_preview(&mut self, current: i64, snapshot: i64) -> Result<(), &'static str> {
        let path = self.selected_database(Some(current)).ok_or(INVALID)?;
        let (path, snapshots) = read_history(path).await?;
        if !snapshots.iter().any(|(id, _)| *id == snapshot) {
            return Err(INVALID);
        }
        self.session.close().await.map_err(|_| UNAVAILABLE)?;
        self.restore_preview(path, snapshot);
        Ok(())
    }
}

#[tauri::command]
pub async fn preview_snapshot(
    selection: State<'_, Mutex<Selection>>,
    current: i64,
    snapshot: i64,
) -> Result<(), &'static str> {
    selection
        .lock()
        .await
        .switch_preview(current, snapshot)
        .await
}

#[tauri::command]
pub async fn select_snapshot(
    app: tauri::AppHandle,
    local: Option<bool>,
    snapshot: i64,
    server: State<'_, Server>,
    login: State<'_, Login>,
    selection: State<'_, Mutex<Selection>>,
) -> Result<Option<&'static str>, &'static str> {
    login.check_project(&server).await?;
    let client = server.connect().await.map_err(|_| UNAVAILABLE)?;
    let executable = std::env::current_exe()
        .map_err(|_| UNAVAILABLE)?
        .with_file_name("swift-graph-mcp");
    let mut state = selection.lock().await;
    if local == Some(true) {
        state.database = Some(crate::analysis::database(&app).map_err(|_| INVALID)?);
    }
    let database = state.database.clone().ok_or(INVALID)?;
    state.snapshot = None;
    // A failed chat connection must not revoke the existing read-only view.
    if local == Some(true) || state.preview != Some(snapshot) {
        state.preview = None;
    }
    let result = state
        .session
        .select(&client, &executable, &database, snapshot)
        .await
        .map(|_| ());
    state.finish_selection(snapshot, local == Some(true), result)
}

impl Selection {
    fn finish_selection(
        &mut self,
        snapshot: i64,
        local: bool,
        result: Result<(), GraphError>,
    ) -> Result<Option<&'static str>, &'static str> {
        match result {
            Ok(()) => {
                self.snapshot = Some(snapshot);
                self.preview = None;
                Ok(None)
            }
            Err(error @ (GraphError::Isolation | GraphError::Inventory)) if !local => {
                self.preview = Some(snapshot);
                Ok(Some(error.message()))
            }
            Err(error) => Err(error.message()),
        }
    }
}

#[tauri::command]
pub async fn close_snapshot(selection: State<'_, Mutex<Selection>>) -> Result<(), &'static str> {
    let mut state = selection.lock().await;
    state.database = None;
    state.snapshot = None;
    state.preview = None;
    state.session.close().await.map_err(|_| UNAVAILABLE)
}

#[tauri::command]
pub async fn describe_codex(
    server: State<'_, Server>,
    login: State<'_, Login>,
    selection: State<'_, Mutex<Selection>>,
    stream: tauri::ipc::Channel<Value>,
) -> Result<crate::description::Report, String> {
    let state = selection.try_lock().map_err(|_| "Снимок занят.")?;
    login.check_project(&server).await?;
    let client = server.connect().await.map_err(|e| e.user_message())?;
    let exe = std::env::current_exe()
        .map_err(|_| UNAVAILABLE)?
        .with_file_name("swift-graph-mcp");
    super::descriptions::describe_snapshot(
        &client,
        &exe,
        state.database.as_deref().ok_or(INVALID)?,
        state.snapshot.ok_or(INVALID)?,
        |v| {
            let _ = stream.send(v);
        },
    )
    .await
    .map_err(|e| e.to_string())
}

fn navigator(
    webview: &tauri::Webview,
    rid: tauri::ResourceId,
) -> Result<std::sync::Arc<crate::navigator::Navigator>, &'static str> {
    webview.resources_table().get(rid).map_err(|_| INVALID)
}

#[tauri::command]
pub async fn open_node_chat(
    webview: tauri::Webview,
    rid: tauri::ResourceId,
    codex: bool,
    server: State<'_, Server>,
    login: State<'_, Login>,
    chat: State<'_, std::sync::Arc<crate::chat::Chat>>,
) -> Result<(), String> {
    let nav = navigator(&webview, rid)?;
    if !codex {
        let chat = chat.inner().clone();
        return tokio::task::spawn_blocking(move || {
            let store = Store::open_read_only(&nav.database).map_err(|e| e.to_string())?;
            chat.bind(store, nav.snapshot)
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    login.check_project(&server).await?;
    let client = server.connect().await.map_err(|e| e.user_message())?;
    let executable = std::env::current_exe()
        .map_err(|_| UNAVAILABLE)?
        .with_file_name("swift-graph-mcp");
    let mut state = nav.chat.lock().await;
    state
        .session
        .select(&client, &executable, &nav.database, nav.snapshot)
        .await
        .map_err(|e| e.message())?;
    state.database = Some(nav.database.clone());
    state.snapshot = Some(nav.snapshot);
    Ok(())
}

#[tauri::command]
pub async fn close_node_chat(
    webview: tauri::Webview,
    rid: tauri::ResourceId,
) -> Result<(), &'static str> {
    let nav = navigator(&webview, rid)?;
    let mut state = nav.chat.lock().await;
    state.session.close().await.map_err(|_| UNAVAILABLE)
}

#[tauri::command]
pub async fn generate_actions(
    webview: tauri::Webview,
    rid: tauri::ResourceId,
    entry: crate::graph::NodeId,
    codex: bool,
    server: State<'_, Server>,
    login: State<'_, Login>,
    agent: State<'_, crate::agent::Agent>,
) -> Result<crate::actions::Explanation, String> {
    let nav = navigator(&webview, rid)?;
    let db = nav.database.clone();
    let snapshot = nav.snapshot;
    let (entry, edges) =
        tokio::task::spawn_blocking(move || nav.fragment_edges(&entry).map(|edges| (entry, edges)))
            .await
            .map_err(|e| e.to_string())??;
    let fragment = crate::actions::Fragment::load(db.clone(), snapshot, entry, edges)
        .await
        .map_err(|e| e.to_string())?;
    let result = if codex {
        login.check_project(&server).await?;
        let client = server.connect().await.map_err(|e| e.user_message())?;
        let executable = std::env::current_exe()
            .map_err(|_| UNAVAILABLE)?
            .with_file_name("swift-graph-mcp");
        fragment.codex(&client, &executable, |_| {}).await
    } else {
        fragment.direct(&agent).await
    }
    .map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        result.save(&db).map_err(|e| e.to_string())?;
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}
