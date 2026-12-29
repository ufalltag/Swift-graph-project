//
//  main.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

use swift_graph::{agent, analysis, chat, codex};

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tauri_plugin_shell::ShellExt;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisResult {
    version: u8,
    method_name: Option<String>,
    diagnostic: Option<String>,
}

#[tauri::command]
async fn analyze_sample(app: tauri::AppHandle) -> Result<AnalysisResult, String> {
    let sample = app
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?
        .join("samples/BridgeSample.swift");
    let sidecar = app
        .shell()
        .sidecar("swift-graph-cli")
        .map_err(|error| error.to_string())?;
    let output = sidecar
        .arg(sample.to_string_lossy().as_ref())
        .output()
        .await
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let result: AnalysisResult = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Некорректный ответ Swift CLI: {error}"))?;
    if result.version != 1 {
        return Err(format!(
            "Неизвестная версия ответа Swift CLI: {}",
            result.version
        ));
    }
    Ok(result)
}

fn main() {
    tauri::Builder::default()
        .manage(codex::mcp::conversation::Cancellation::default())
        .manage(codex::Server::default())
        .manage(tokio::sync::Mutex::new(codex::mcp::Selection::default()))
        .manage(codex::Login::default())
        .plugin(tauri_plugin_shell::init())
        .manage(agent::Agent::openai())
        .manage(std::sync::Arc::new(chat::Chat::default()))
        .invoke_handler(tauri::generate_handler![
            swift_graph::startup::recent_workspaces,
            swift_graph::startup::switch_workspace,
            swift_graph::startup::restore_workspace,
            swift_graph::startup::remember_workspace,
            codex::codex_status,
            codex::limits::codex_limits,
            codex::mcp::conversation::ask_codex,
            codex::mcp::conversation::interrupt_codex,
            codex::mcp::open_snapshots,
            codex::mcp::preview_snapshot,
            codex::mcp::describe_codex,
            codex::mcp::select_snapshot,
            codex::mcp::close_snapshot,
            codex::login::connect_codex,
            codex::login::cancel_codex_login,
            chat::open_chat,
            chat::ask_change,
            agent::connect_agent,
            agent::choose_project,
            analysis::analyze_project,
            swift_graph::navigator::open_navigator,
            swift_graph::navigator::search_scenarios,
            swift_graph::navigator::scenario_steps,
            swift_graph::navigator::saved_actions,
            codex::mcp::generate_actions,
            swift_graph::navigator::inspect_edge,
            swift_graph::navigator::project_tree,
            swift_graph::navigator::node_calls,
            codex::mcp::open_node_chat,
            codex::mcp::close_node_chat,
            agent::describe_scenarios,
            analyze_sample
        ])
        .build(tauri::generate_context!())
        .expect("Не удалось запустить Swift Graph")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<codex::Server>().on_exit();
            }
        });
}
