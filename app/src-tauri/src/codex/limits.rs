//
//  limits.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-13.
//

use super::{Client, Login, Server};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub(super) const AUTH: &str = "Вход через ChatGPT потерян. Подключите Codex заново.";
pub(super) const LIMIT: &str =
    "Лимит Codex исчерпан. Проверьте время сброса и повторите запрос позже.";
pub(super) const NETWORK: &str =
    "Сбой сети при обращении к Codex. Проверьте соединение и повторите запрос.";
pub(super) const STOPPED: &str =
    "Codex App Server остановлен. Откройте снимок заново для перезапуска.";
pub(super) const UNKNOWN: &str = "Codex не завершил запрос. Повторите попытку.";

pub(super) fn failure(info: &Value) -> &'static str {
    match info.as_str() {
        Some("unauthorized") => return AUTH,
        Some(
            "usageLimitExceeded"
            | "rateLimitExceeded"
            | "sessionBudgetExceeded"
            | "projectSpendLimitExceeded"
            | "organizationSpendLimitExceeded"
            | "apiKeySpendLimitExceeded",
        ) => return LIMIT,
        _ => {}
    }
    for kind in [
        "httpConnectionFailed",
        "responseStreamConnectionFailed",
        "responseStreamDisconnected",
        "responseTooManyFailedAttempts",
    ] {
        if let Some(detail) = info.get(kind) {
            return match detail["httpStatusCode"].as_u64() {
                Some(401) => AUTH,
                Some(429) => LIMIT,
                _ => NETWORK,
            };
        }
    }
    UNKNOWN
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Window {
    used_percent: i32,
    window_duration_mins: Option<i64>,
    resets_at: Option<i64>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    limit_id: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
    rate_limit_reached_type: Option<String>,
}

async fn read(client: &Client) -> Result<Vec<Limits>, &'static str> {
    let reply = client
        .request(
            "account/rateLimits/read",
            json!({"excludeResetCreditDetails":true}),
            Duration::from_secs(15),
        )
        .await
        .map_err(|e| e.user_message())?;
    let mut groups = Vec::new();
    if let Some(map) = reply["rateLimitsByLimitId"].as_object() {
        for (key, value) in map {
            let mut group: Limits = serde_json::from_value(value.clone()).map_err(|_| UNKNOWN)?;
            group.limit_id.get_or_insert_with(|| key.clone());
            groups.push(group);
        }
    }
    if groups.is_empty() && reply["rateLimits"].is_object() {
        groups.push(serde_json::from_value(reply["rateLimits"].clone()).map_err(|_| UNKNOWN)?);
    }
    Ok(groups)
}

#[tauri::command]
pub async fn codex_limits(
    server: tauri::State<'_, Server>,
    login: tauri::State<'_, Login>,
) -> Result<Vec<Limits>, &'static str> {
    login.check_project(&server).await?;
    read(&server.connect().await.map_err(|e| e.user_message())?).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires installed Codex with ChatGPT login"]
    async fn installed_rate_limits() {
        let server = Server::default();
        let client = server.connect().await.unwrap();
        assert_eq!(
            super::super::login::account(&client).await.unwrap(),
            super::super::State::ChatGpt
        );
        let limits = read(&client).await.unwrap();
        server.shutdown().await.unwrap();
        println!("{}", json!(limits));
        assert!(!limits.is_empty());
    }
}
