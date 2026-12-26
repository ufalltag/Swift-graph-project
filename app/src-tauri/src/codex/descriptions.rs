//
//  descriptions.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-13.
//

use super::{
    limits, login,
    mcp::{GraphSession, MODEL},
    Client, State,
};
use crate::description::{self, Error, Report};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

async fn generate(
    client: &Client,
    session: &GraphSession,
    thread: &str,
    prompt: &str,
    usage: &mut impl FnMut(Value),
) -> Result<String, Error> {
    let mut events = client
        .subscribe()
        .map_err(|e| Error::Connection(e.user_message()))?;
    let turn = session
        .start_turn(thread, prompt)
        .await
        .map_err(|e| Error::Connection(e.message()))?;
    usage(json!({"model":MODEL,"turn":turn,"status":"running"}));
    let mut last_usage = Value::Null;
    let mut failure = limits::UNKNOWN;
    let mut answer = None;
    loop {
        let event = events
            .recv()
            .await
            .map_err(|_| Error::Connection(limits::STOPPED))?;
        let p = &event["params"];
        if p["threadId"] != thread {
            continue;
        }
        match event["method"].as_str() {
            Some("thread/tokenUsage/updated") if p["turnId"] == turn => {
                last_usage = p["tokenUsage"].clone();
                usage(json!({"model":MODEL,"turn":turn,"usage":last_usage,"status":"running"}))
            }
            Some("error") if p["turnId"] == turn && p["willRetry"] != true => {
                failure = limits::failure(&p["error"]["codexErrorInfo"])
            }
            Some("item/completed")
                if p["turnId"] == turn && p["item"]["type"] == "agentMessage" =>
            {
                answer = p["item"]["text"].as_str().map(str::to_owned)
            }
            Some("turn/completed") if p["turn"]["id"] == turn => {
                let status = &p["turn"]["status"];
                let reason = limits::failure(&p["turn"]["error"]["codexErrorInfo"]);
                if reason != limits::UNKNOWN {
                    failure = reason;
                }
                usage(json!({"model":MODEL,"turn":turn,"usage":last_usage,"status":status}));
                if status != "completed" {
                    return Err(match failure {
                        limits::AUTH | limits::LIMIT => Error::Connection(failure),
                        _ if status == "failed" => Error::TurnFailed(failure),
                        _ => Error::Interrupted,
                    });
                }
                return answer.ok_or(Error::Invalid);
            }
            _ => {}
        }
    }
}

/// Each event gets a fresh thread. Close it before committing a verified answer.
pub async fn describe_snapshot(
    client: &Client,
    exe: &Path,
    db: &Path,
    snapshot: i64,
    mut usage: impl FnMut(Value),
) -> Result<Report, Error> {
    let (mut store, contexts, mut report) = description::prepare(db.to_owned(), snapshot).await?;
    for ctx in contexts {
        if !matches!(
            login::account(client).await.map_err(Error::Connection)?,
            State::ChatGpt
        ) {
            return Err(Error::Connection(limits::AUTH));
        }
        let mut session = GraphSession::default();
        let thread = session
            .select(client, exe, db, snapshot)
            .await
            .map_err(|e| Error::Connection(e.message()))?
            .to_owned();
        let request = ctx.request();
        let prompt = format!(
            "{} Ответь только JSON без Markdown по схеме {}. Данные сценария {}",
            request["messages"][0]["content"]
                .as_str()
                .ok_or(Error::Invalid)?,
            request["response_format"]["json_schema"]["schema"],
            request["messages"][1]["content"]
                .as_str()
                .ok_or(Error::Invalid)?
        );
        let result = tokio::time::timeout(
            Duration::from_secs(120),
            generate(client, &session, &thread, &prompt, &mut usage),
        )
        .await;
        session
            .close()
            .await
            .map_err(|e| Error::Connection(e.message()))?;
        let answer = match result.map_err(|_| Error::Interrupted)? {
            Err(error @ (Error::TurnFailed(_) | Error::Invalid)) => {
                report.failures.push((ctx.entry, error.to_string()));
                continue;
            }
            other => other?,
        };
        match ctx.validate(&answer, MODEL) {
            Ok(d) => {
                let (returned, created) = tokio::task::spawn_blocking(move || {
                    let res = store.save_description(snapshot, &ctx.entry, &d);
                    (store, res)
                })
                .await
                .map_err(|_| Error::Interrupted)?;
                store = returned;
                if created? {
                    report.created += 1
                } else {
                    report.skipped += 1
                }
            }
            Err(e) => report.failures.push((ctx.entry, e.to_string())),
        }
    }
    Ok(report)
}

impl crate::actions::Fragment {
    pub async fn codex(
        &self,
        client: &Client,
        exe: &Path,
        mut usage: impl FnMut(Value),
    ) -> Result<crate::actions::Explanation, Error> {
        if !matches!(
            login::account(client).await.map_err(Error::Connection)?,
            State::ChatGpt
        ) {
            return Err(Error::Connection(limits::AUTH));
        }
        let mut session = GraphSession::default();
        let thread = session
            .select(client, exe, &self.db, self.snapshot)
            .await
            .map_err(|e| Error::Connection(e.message()))?
            .to_owned();
        let result = tokio::time::timeout(
            Duration::from_secs(120),
            generate(client, &session, &thread, &self.prompt(), &mut usage),
        )
        .await;
        session
            .close()
            .await
            .map_err(|e| Error::Connection(e.message()))?;
        self.verify(self.parse(&result.map_err(|_| Error::Interrupted)??)?)
    }
}

#[cfg(test)]
pub(super) mod retry;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        codex::Server,
        query::{Query, Snapshot},
        store::Store,
    };

    #[tokio::test]
    #[ignore = "sends ControlFlow to ChatGPT through Codex"]
    async fn control_flow_chatgpt() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let db = root.join("../../DerivedData/control-flow-76.sqlite");
        let exe = root.join("target/debug/swift-graph-mcp");
        let store = Store::open_read_only(&db).unwrap();
        assert_eq!(
            store.snapshots().unwrap()[0].1,
            root.join("../../fixtures/ControlFlow")
                .canonicalize()
                .unwrap()
                .to_str()
                .unwrap()
        );
        let reader = Snapshot::new(Store::open_read_only(&db).unwrap(), 1).unwrap();
        let server = Server::default();
        let client = server.connect().await.unwrap();
        if store.descriptions(1).unwrap().is_empty() {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch("CREATE TRIGGER fail_last BEFORE INSERT ON descriptions WHEN (SELECT count(*) FROM descriptions)=4 BEGIN SELECT RAISE(FAIL,'7.6 simulated failure'); END;").unwrap();
            let failure = describe_snapshot(&client, &exe, &db, 1, |v| println!("{v}")).await;
            conn.execute_batch("DROP TRIGGER fail_last").unwrap();
            assert!(
                matches!(failure, Err(Error::Store(ref e)) if e.to_string().contains("7.6 simulated failure")),
                "{failure:?}"
            );
            assert_eq!(store.descriptions(1).unwrap().len(), 4);
        }
        let before = store.descriptions(1).unwrap();
        let (_, missing, _) = description::prepare(db.clone(), 1).await.unwrap();
        for context in &missing {
            let scenario = reader
                .execute(Query::GetScenario {
                    id: context.entry.clone(),
                    limit: None,
                    offset: None,
                })
                .unwrap();
            assert!(scenario["description"].is_null());
            assert!(!scenario["items"].as_array().unwrap().is_empty());
            println!("graph available for {:?}", context.entry);
        }
        let result = describe_snapshot(&client, &exe, &db, 1, |v| println!("{v}")).await;
        server.shutdown().await.unwrap();
        let report = result.unwrap();
        println!("{report:?}");
        assert_eq!(
            (report.created, report.skipped),
            (5 - before.len(), before.len())
        );
        let saved = store.descriptions(1).unwrap();
        assert_eq!(saved.len(), 5);
        for (id, d) in saved {
            let hits = reader
                .execute(Query::Search {
                    query: d.title.clone(),
                    limit: None,
                    offset: None,
                })
                .unwrap();
            assert!(hits["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|hit| hit["id"] == id.0 && hit["summary"] == d.summary));
            let scenario = reader
                .execute(Query::GetScenario {
                    id,
                    limit: None,
                    offset: None,
                })
                .unwrap();
            assert_eq!(scenario["description"], json!(d));
            for loc in d.sources {
                println!("{:?}", reader.source_line(&loc).unwrap());
            }
        }
    }
}
