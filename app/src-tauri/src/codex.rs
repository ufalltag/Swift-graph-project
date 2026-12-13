//
//  codex.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

pub mod descriptions;
pub mod limits;
pub mod login;
pub mod mcp;
mod server;
pub use login::Login;
pub use server::{Client, Error, Server};

use serde::Serialize;
use serde_json::Value;
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Output, Stdio},
    time::Duration,
};
use tokio::{process::Command, time::timeout};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum State {
    Missing,
    Incompatible,
    Unavailable,
    ChatGpt,
    ApiKey,
    SignedOut,
}

#[derive(Serialize)]
pub struct Status {
    version: Option<String>,
    state: State,
}

fn locate(dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    dirs.into_iter()
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("codex"))
        .find(|path| {
            path.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

fn executable() -> Option<PathBuf> {
    // Finder does not load the user's interactive shell profile.
    let path = env::var_os("PATH").unwrap_or_default();
    let home = env::var_os("HOME").map(PathBuf::from);
    locate(
        env::split_paths(&path)
            .chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from))
            .chain(home.into_iter().flat_map(|dir| {
                [
                    dir.join(".local/bin"),
                    dir.join(".npm-global/bin"),
                    dir.join(".volta/bin"),
                ]
            }))
            .chain([PathBuf::from("/Applications/Codex.app/Contents/Resources")]),
    )
}

async fn run(cli: &Path, args: &[&str]) -> Result<Output, State> {
    let mut command = Command::new(cli);
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    timeout(Duration::from_secs(8), command.output())
        .await
        .map_err(|_| State::Unavailable)?
        .map_err(|_| State::Unavailable)
}

fn supports(schema: &Value, required: &[&str]) -> bool {
    schema["oneOf"].as_array().is_some_and(|variants| {
        required.iter().all(|method| {
            variants.iter().any(|variant| {
                let name = &variant["properties"]["method"];
                name["const"] == *method
                    || name["enum"]
                        .as_array()
                        .is_some_and(|names| names.iter().any(|n| n == method))
            })
        })
    })
}

async fn check_schema(cli: &Path) -> Result<(), State> {
    let dir = tempfile::tempdir().map_err(|_| State::Unavailable)?;
    let out = dir.path().to_str().ok_or(State::Unavailable)?;
    if !run(cli, &["app-server", "generate-json-schema", "--out", out])
        .await?
        .status
        .success()
    {
        return Err(State::Incompatible);
    }
    for (file, methods) in [
        (
            "ClientRequest.json",
            &[
                "initialize",
                "account/read",
                "account/rateLimits/read",
                "account/login/start",
                "account/login/cancel",
                "config/read",
                "thread/start",
                "turn/start",
                "turn/interrupt",
                "mcpServerStatus/list",
                "mcpServer/tool/call",
                "thread/unsubscribe",
            ][..],
        ),
        ("ClientNotification.json", &["initialized"]),
        (
            "ServerNotification.json",
            &[
                "account/login/completed",
                "thread/tokenUsage/updated",
                "item/agentMessage/delta",
                "turn/completed",
            ],
        ),
    ] {
        let data = fs::read(dir.path().join(file)).map_err(|_| State::Incompatible)?;
        let schema = serde_json::from_slice(&data).map_err(|_| State::Incompatible)?;
        if !supports(&schema, methods) {
            return Err(State::Incompatible);
        }
    }
    Ok(())
}

// The CLI can include part of an API key on stderr. Never forward either stream.
fn login(code: Option<i32>, stdout: &[u8], stderr: &[u8]) -> State {
    for stream in [stderr, stdout] {
        for line in String::from_utf8_lossy(stream).lines() {
            match (code, line.trim()) {
                (Some(0), "Logged in using ChatGPT") => return State::ChatGpt,
                (Some(0), s)
                    if s.starts_with("API key configured")
                        || s.starts_with("Logged in using an API key") =>
                {
                    return State::ApiKey
                }
                (Some(1), "Not logged in") => return State::SignedOut,
                _ => {}
            }
        }
    }
    State::Unavailable
}

async fn version(cli: &Path) -> Result<String, State> {
    let version = run(cli, &["--version"]).await?;
    if !version.status.success() {
        return Err(State::Incompatible);
    }
    let raw = std::str::from_utf8(&version.stdout).map_err(|_| State::Incompatible)?;
    let number = raw
        .trim()
        .strip_prefix("codex-cli ")
        .ok_or(State::Incompatible)?;
    semver::Version::parse(number).map_err(|_| State::Incompatible)?;
    Ok(number.to_owned())
}

async fn inspect(cli: &Path, status: &mut Status) -> Result<(), State> {
    status.version = Some(version(cli).await?);
    check_schema(cli).await?;
    let output = run(cli, &["login", "status"]).await?;
    status.state = login(output.status.code(), &output.stdout, &output.stderr);
    Ok(())
}

async fn probe(path: Option<PathBuf>, server: &Server) -> Status {
    let mut status = Status {
        version: None,
        state: State::Missing,
    };
    if let Some(cli) = path {
        if let Err(state) = inspect(&cli, &mut status).await {
            status.state = state;
        } else if matches!(
            status.state,
            State::ChatGpt | State::ApiKey | State::SignedOut
        ) {
            status.state = match server.start(&cli, Duration::from_secs(8)).await {
                Ok(client) => login::account(&client).await.unwrap_or(State::Unavailable),
                Err(_) => State::Unavailable,
            };
        }
    }
    status
}

#[tauri::command]
pub async fn codex_status(
    server: tauri::State<'_, Server>,
    login: tauri::State<'_, Login>,
    restore: bool,
) -> Result<Status, String> {
    let status = probe(executable(), &server).await;
    login.set_connected(restore && status.state == State::ChatGpt);
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn distinguishes_login_modes_and_diagnostics() {
        assert_eq!(
            login(Some(0), b"", b"warning\nLogged in using ChatGPT\n"),
            State::ChatGpt
        );
        assert_eq!(
            login(Some(0), b"API key configured - sk-test-***00000\n", b""),
            State::ApiKey
        );
        assert_eq!(
            login(Some(0), b"", b"Logged in using an API key - sk-***"),
            State::ApiKey
        );
        assert_eq!(login(Some(1), b"", b"Not logged in\n"), State::SignedOut);
        assert_eq!(
            login(Some(1), b"", b"configuration error"),
            State::Unavailable
        );
        assert_eq!(
            login(None, b"Logged in using ChatGPT", b""),
            State::Unavailable
        );
    }

    #[test]
    fn requires_each_method_in_the_protocol_union() {
        let schema = json!({
            "description": "turn/interrupt",
            "oneOf": [{"properties":{"method":{"enum":["turn/start"]}}}]
        });
        assert!(supports(&schema, &["turn/start"]));
        assert!(!supports(&schema, &["turn/start", "turn/interrupt"]));
    }

    #[test]
    fn missing_and_incompatible_are_distinct() {
        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("codex");
        fs::write(&cli, "#!/bin/sh\necho codex-cli 0.1.0\n").unwrap();
        let find = || locate([PathBuf::from("."), dir.path().to_owned()]);
        assert_eq!(
            tauri::async_runtime::block_on(probe(find(), &Server::default())).state,
            State::Missing
        );
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
        let result = tauri::async_runtime::block_on(probe(find(), &Server::default()));
        assert_eq!(result.version.as_deref(), Some("0.1.0"));
        assert_eq!(result.state, State::Incompatible);
    }

    #[test]
    #[ignore = "requires installed Codex CLI and EXPECT_CODEX_STATE"]
    fn installed_cli() {
        let server = Server::default();
        let result = tauri::async_runtime::block_on(probe(executable(), &server));
        server.on_exit();
        let serialized = serde_json::to_value(result).unwrap();
        println!("{serialized}");
        assert_eq!(serialized["state"], env::var("EXPECT_CODEX_STATE").unwrap());
    }
}
