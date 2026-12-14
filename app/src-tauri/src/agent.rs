//
//  agent.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use reqwest::{redirect::Policy, Client, StatusCode};
use security_framework::passwords::{get_generic_password, set_generic_password};
use serde::Deserialize;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::{async_runtime::spawn_blocking, State};

pub(crate) const MODEL: &str = "gpt-5-mini";
const ACCOUNT: &str = "OpenAI";
const KEYCHAIN_ERROR: &str =
    "Нет доступа к Связке ключей macOS. Проверьте разрешения и повторите попытку.";
const NETWORK_ERROR: &str =
    "Не удалось связаться с OpenAI. Проверьте интернет и повторите попытку.";
const INVALID_RESPONSE: &str = "OpenAI не подтвердил доступ к модели. Повторите попытку.";

pub struct Agent {
    service: String,
    pub(crate) base: String,
    connected: AtomicBool,
}

impl Agent {
    pub(crate) async fn check_connection(
        &self,
        server: &crate::codex::Server,
        login: &crate::codex::Login,
        codex: bool,
    ) -> Result<(), &'static str> {
        if codex {
            login.check_project(server).await?;
        } else if !self.connected.load(Ordering::Acquire) {
            return Err("Сначала подключите агента.");
        }
        Ok(())
    }

    pub fn openai() -> Self {
        Self::new(
            "dev.ufalltag.swiftgraph.openai".into(),
            "https://api.openai.com",
        )
    }

    pub fn new(service: String, base: &str) -> Self {
        Self {
            service,
            base: base.to_owned(),
            connected: AtomicBool::new(false),
        }
    }

    async fn verify(&self, key: &str) -> Result<(), &'static str> {
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("Введите ключ API без пробелов.");
        }
        let response = Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| NETWORK_ERROR)?
            .get(format!("{}/v1/models/{MODEL}", self.base))
            .bearer_auth(key)
            .send()
            .await
            .map_err(|_| NETWORK_ERROR)?;
        match response.status() {
            StatusCode::OK => {
                #[derive(Deserialize)]
                struct Model {
                    id: String,
                    object: String,
                }
                let model: Model = response.json().await.map_err(|_| INVALID_RESPONSE)?;
                if model.id != MODEL || model.object != "model" {
                    return Err(INVALID_RESPONSE);
                }
                Ok(())
            }
            StatusCode::UNAUTHORIZED => {
                Err("OpenAI отклонил ключ. Проверьте его и повторите попытку.")
            }
            StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
                Err("Этот ключ не даёт доступа к модели. Проверьте разрешения в OpenAI.")
            }
            StatusCode::TOO_MANY_REQUESTS => {
                Err("Достигнут лимит запросов OpenAI. Попробуйте позже.")
            }
            _ => Err(INVALID_RESPONSE),
        }
    }

    async fn saved_key(&self) -> Result<Option<String>, &'static str> {
        let service = self.service.clone();
        let bytes = match spawn_blocking(move || get_generic_password(&service, ACCOUNT))
            .await
            .map_err(|_| KEYCHAIN_ERROR)?
        {
            Ok(bytes) => bytes,
            Err(error) if error.code() == -25300 => return Ok(None), // errSecItemNotFound
            Err(_) => return Err(KEYCHAIN_ERROR),
        };
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| KEYCHAIN_ERROR)
    }

    pub(crate) async fn connected_key(&self) -> Result<String, &'static str> {
        let message = "Сначала подключите агента.";
        if !self.connected.load(Ordering::Acquire) {
            return Err(message);
        }
        self.saved_key().await?.ok_or(message)
    }

    pub async fn connect(&self, key: Option<String>) -> Result<bool, &'static str> {
        self.connected.store(false, Ordering::Release);
        if let Some(key) = key {
            let service = self.service.clone();
            let key = key.trim().to_owned();
            self.verify(&key).await?;
            spawn_blocking(move || set_generic_password(&service, ACCOUNT, key.as_bytes()))
                .await
                .map_err(|_| KEYCHAIN_ERROR)?
                .map_err(|_| KEYCHAIN_ERROR)?;
        } else {
            let Some(saved) = self.saved_key().await? else {
                return Ok(false);
            };
            self.verify(&saved).await?;
        }
        self.connected.store(true, Ordering::Release);
        Ok(true)
    }
}

#[tauri::command]
pub async fn connect_agent(
    agent: State<'_, Agent>,
    key: Option<String>,
) -> Result<bool, &'static str> {
    agent.connect(key).await
}

#[tauri::command]
pub async fn choose_project(
    agent: State<'_, Agent>,
    server: State<'_, crate::codex::Server>,
    login: State<'_, crate::codex::Login>,
    codex: bool,
) -> Result<Option<String>, &'static str> {
    agent.check_connection(&server, &login, codex).await?;
    let folder = rfd::AsyncFileDialog::new()
        .set_title("Выберите папку проекта Swift")
        .pick_folder()
        .await;
    folder
        .map(|handle| {
            handle
                .path()
                .to_str()
                .map(str::to_owned)
                .ok_or("Путь к проекту должен быть в UTF-8.")
        })
        .transpose()
}

#[tauri::command]
pub async fn describe_scenarios(
    app: tauri::AppHandle,
    agent: State<'_, Agent>,
    snapshot: i64,
) -> Result<crate::description::Report, String> {
    let database = crate::analysis::database(&app)?;
    agent
        .describe_snapshot(database, snapshot)
        .await
        .map_err(|e| e.to_string())
}
