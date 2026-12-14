//
//  conversation.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-13.
//

use super::*;
use crate::chat::{codex::INSTRUCTIONS, Reply};
use crate::codex::limits;
use tauri::ipc::Channel;
use tokio::sync::oneshot;

const STOPPED: &str = "Запрос отменён.";
const FAILED: &str = "Беседа прервана. Откройте снимок заново.";

#[derive(Default)]
pub struct Cancellation(Mutex<Option<oneshot::Sender<()>>>);

#[tauri::command]
pub async fn interrupt_codex(cancel: State<'_, Cancellation>) -> Result<(), String> {
    if let Some(tx) = cancel.0.lock().await.take() {
        let _ = tx.send(());
    }
    Ok(())
}

#[tauri::command]
pub async fn ask_codex(
    webview: tauri::Webview,
    rid: Option<tauri::ResourceId>,
    server: State<'_, Server>,
    login: State<'_, Login>,
    cancel: State<'_, Cancellation>,
    question: String,
    stream: Channel<Value>,
) -> Result<Reply, String> {
    if question.trim().is_empty() || question.chars().count() > 2000 {
        return Err("Проверьте длину вопроса.".into());
    }
    let nav = rid.map(|id| navigator(&webview, id)).transpose()?;
    let selection = webview.state::<Mutex<Selection>>();
    let selection = nav.as_ref().map_or(selection.inner(), |nav| &nav.chat);
    let mut state = selection.try_lock().map_err(|_| "Снимок занят.")?;
    let db = state.database.clone().ok_or(INVALID)?;
    let snapshot = state.snapshot.ok_or(INVALID)?;
    let (tx, rx) = oneshot::channel();
    *cancel.0.lock().await = Some(tx);
    let result = tokio::time::timeout(Duration::from_secs(240), async {
        login.check_project(&server).await?;
        run(&mut state.session, &question, rx, &stream).await
    })
    .await;
    cancel.0.lock().await.take();
    let text = match result {
        Ok(Ok(text)) => text,
        Ok(Err(STOPPED)) => return Err(STOPPED.into()),
        Ok(Err(message)) if message != FAILED => return Err(message.into()),
        _ => {
            let _ = state.session.close().await;
            return Err(FAILED.into());
        }
    };
    let refs = state.session.0.as_ref().ok_or(FAILED)?.references.clone();
    tokio::task::spawn_blocking(move || {
        let graph = Store::open_read_only(&db)
            .and_then(|store| query::Snapshot::new(store, snapshot))
            .map_err(|_| INVALID)?;
        refs.finish(&graph, &text)
    })
    .await
    .map_err(|_| FAILED)?
}

async fn run(
    session: &mut GraphSession,
    question: &str,
    mut cancel: oneshot::Receiver<()>,
    stream: &Channel<Value>,
) -> Result<String, &'static str> {
    let context = session.0.as_ref().ok_or(FAILED)?;
    let thread = context.thread.clone();
    let mut events = context.client.subscribe().map_err(|e| e.user_message())?;
    let turn = session
        .start_turn(&thread, &format!("{INSTRUCTIONS}{question}"))
        .await
        .map_err(|error| match error {
            GraphError::Transport(e) => e.user_message(),
            _ => FAILED,
        })?;
    let context = session.0.as_mut().ok_or(FAILED)?;
    let mut stopping = false;
    let mut answer = None;
    let mut deltas = 0;
    let progress = |usage: &Value| {
        let _ = stream.send(json!({"summary":{"thread":thread,"turn":turn,"model":MODEL,"status":"running","usage":usage}}));
    };
    let mut usage = Value::Null;
    progress(&usage);
    let mut failure = limits::UNKNOWN;
    let mut tools = Vec::new();
    loop {
        let event = tokio::select! {
            _ = &mut cancel, if !stopping => {
                stopping = true;
                context.client.request("turn/interrupt",json!({"threadId":thread,"turnId":turn}),LIMIT).await.map_err(|_|FAILED)?;
                continue;
            }
            event = events.recv() => event.map_err(|e| match e {
                tokio::sync::broadcast::error::RecvError::Closed => limits::STOPPED,
                _ => FAILED,
            })?,
        };
        let p = &event["params"];
        if p["threadId"] != thread {
            continue;
        }
        if event["method"] == "turn/completed" && p["turn"]["id"] == turn {
            let status = &p["turn"]["status"];
            let summary = json!({
                "thread":thread, "turn":turn, "model":MODEL, "status":status,
                "deltas":deltas, "tools":tools, "usage":usage
            });
            #[cfg(debug_assertions)]
            eprintln!("{summary}");
            let _ = stream.send(json!({"summary":summary}));
            if status == "interrupted" || stopping {
                return Err(STOPPED);
            }
            if status != "completed" {
                let reason = limits::failure(&p["turn"]["error"]["codexErrorInfo"]);
                return Err(if reason == limits::UNKNOWN {
                    failure
                } else {
                    reason
                });
            }
            return answer.ok_or("Нет ответа Codex.");
        }
        if p["turnId"] != turn {
            continue;
        }
        let item = &p["item"];
        match event["method"].as_str() {
            Some("item/agentMessage/delta") => {
                deltas += 1;
                let _ = stream.send(json!({"delta":p["delta"],"item":p["itemId"]}));
            }
            Some("thread/tokenUsage/updated") => {
                usage = p["tokenUsage"].clone();
                progress(&usage);
            }
            Some("error") if p["willRetry"] != true => {
                failure = limits::failure(&p["error"]["codexErrorInfo"])
            }
            Some("item/completed") if item["type"] == "agentMessage" => {
                answer = item["text"].as_str().map(str::to_owned);
            }
            Some("item/completed")
                if item["type"] == "mcpToolCall" && item["server"] == context.name =>
            {
                context.references.observe(item);
                tools.push(item["tool"].clone());
                let _ = stream.send(json!({"tool":item["tool"]}));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex::descriptions::retry::fixture;
    use std::{
        fs,
        sync::{Arc, Mutex as StdMutex},
    };
    use tauri::ipc::InvokeResponseBody;

    #[tokio::test]
    async fn chat_failures_and_recovery() {
        let (dir, _store, snapshot) = fixture();
        let server = Server::default();
        let cli = dir.path().join("codex");
        let db = dir.path().join("graph.sqlite");
        let mode = dir.path().join("mode");
        let mut session = GraphSession::default();
        let messages = Arc::new(StdMutex::new(Vec::new()));
        let received = messages.clone();
        let stream = Channel::new(move |body| {
            if let InvokeResponseBody::Json(data) = body {
                received
                    .lock()
                    .unwrap()
                    .push(serde_json::from_str::<Value>(&data).unwrap());
            }
            Ok(())
        });
        let client = server.start(&cli, LIMIT).await.unwrap();
        session.select(&client, &cli, &db, snapshot).await.unwrap();
        for (fault, expected) in [
            ("unauthorized", limits::AUTH),
            ("limit", limits::LIMIT),
            ("network", limits::NETWORK),
            ("crash", limits::STOPPED),
        ] {
            fs::write(&mode, fault).unwrap();
            let (_tx, rx) = oneshot::channel();
            assert_eq!(
                run(&mut session, "question", rx, &stream).await,
                Err(expected)
            );
            if fault == "crash" || fault == "unauthorized" {
                let next = server.start(&cli, LIMIT).await.unwrap();
                session.select(&next, &cli, &db, snapshot).await.unwrap();
            }
            fs::write(&mode, "chat").unwrap();
            let (_tx, rx) = oneshot::channel();
            assert_eq!(
                run(&mut session, "retry", rx, &stream).await.unwrap(),
                "recovered"
            );
            let updates = messages.lock().unwrap();
            let summary = &updates.last().unwrap()["summary"];
            assert_eq!(summary["status"], "completed");
            assert_eq!(
                summary["usage"]["total"],
                json!({"inputTokens":11,"outputTokens":7})
            );
        }
        session.close().await.unwrap();
        server.shutdown().await.unwrap();
    }
}
