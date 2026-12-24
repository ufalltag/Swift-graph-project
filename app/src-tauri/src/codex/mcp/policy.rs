//
//  policy.rs
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-12.
//

use super::{Client, GraphError, LIMIT};
use crate::query;
use serde_json::{json, Value};
use std::path::Path;

// Model tool surfaces are version dependent. Re-run the loopback test before expanding this pair.
const VERIFIED_CLI: &[&str] = &["0.177.3", "0.177.4"];
pub(in crate::codex) const MODEL: &str = "gpt-5.6-luna";

pub(super) async fn parameters(
    client: &Client,
    cwd: &Path,
    name: &str,
    registration: Value,
) -> Result<Value, GraphError> {
    if !(VERIFIED_CLI.contains(&client.server_version.as_str())
        || (cfg!(test) && client.server_version == "0.180.0"))
    {
        return Err(GraphError::Isolation);
    }
    let cwd = cwd.to_str().ok_or(GraphError::Path)?;
    let settings = client
        .request(
            "config/read",
            json!({"cwd":cwd,"includeLayers":false}),
            LIMIT,
        )
        .await?;
    let config = settings["config"]
        .as_object()
        .ok_or(GraphError::Isolation)?;
    // A named profile can apply its own overrides on top of the thread settings.
    if config.get("profile").is_some_and(|v| !v.is_null())
        || config
            .get("model_instructions_file")
            .is_some_and(|v| !v.is_null())
    {
        return Err(GraphError::Isolation);
    }
    let mut servers = json!({});
    if let Some(inherited) = config.get("mcp_servers") {
        for key in inherited.as_object().ok_or(GraphError::Isolation)?.keys() {
            if key == name {
                return Err(GraphError::Isolation);
            }
            servers[key] = json!({"enabled":false});
        }
    }
    servers[name] = registration;
    // The default catalog can reintroduce Code Mode, apply_patch and subagents even
    // with an empty environment. Supply an explicit, private catalog for this thread.
    let catalog = json!({"models":[{
        "slug":MODEL, "display_name":"Swift Graph", "shell_type":"disabled",
        "visibility":"list", "supported_in_api":true, "priority":1,
        "supported_reasoning_levels":[], "support_verbosity":false,
        "base_instructions":"Use Swift Graph to inspect the selected snapshot.",
        "truncation_policy":{"mode":"tokens","limit":10000},
        "experimental_supported_tools":[], "node_repl_disabled":true
    }]});
    let path = Path::new(cwd).join("catalog.json");
    std::fs::write(&path, catalog.to_string()).map_err(|_| GraphError::Path)?;
    let mut features = json!({});
    for flag in [
        "apply_patch_freeform",
        "js_repl",
        "js_repl_tools_only",
        "multi_env_copy_file",
        "multi_environment_mcp",
        "agent_message_board_mcp",
        "memories",
        "skill_search",
        "plugin_hooks",
        "remote_plugin",
        "standalone_web_search",
        "request_permissions_tool",
        "shell_tool",
        "unified_exec",
        "shell_snapshot",
        "apps",
        "browser_use",
        "plugins",
        "hooks",
        "computer_use",
        "image_generation",
        "multi_agent",
        "multi_agent_v2",
        "view_image",
        "goals",
        "code_mode",
        "code_mode_only",
        "code_mode_host",
        "workspace_dependencies",
        "mcp_connection_sharing",
        "tool_suggest",
        "sleep_tool",
        "incremental_tools",
        "mcp_tool_list_changed",
        "skill_mcp_dependency_install",
    ] {
        features[flag] = json!(false);
    }

    features["skip_host_skill_discovery"] = json!(true);

    Ok(json!({
        "ephemeral":true,"cwd":cwd,"runtimeWorkspaceRoots":[],"environments":[],
        "selectedCapabilityRoots":[], "approvalPolicy":"never","permissions":name,
        "model":MODEL, "modelProvider":"openai","allowProviderModelFallback":false,
        "config":{
            "features":features, "mcp_servers":servers, "model_catalog_json":path,
            "experimental_use_unified_exec_tool":false,
            "web_search":"disabled", "project_doc_max_bytes":0, "notify":[],
            "default_permissions":name,
            "permissions":{(name):{"filesystem":{":root":"none"},"network":{"enabled":false}}}
        }
    }))
}

pub(super) fn confirm(reply: &Value, params: &Value) -> Result<(), GraphError> {
    if reply["thread"]["ephemeral"] != true
        || reply["model"] != MODEL
        || reply["modelProvider"] != params["modelProvider"]
        || reply["cwd"] != params["cwd"]
        || reply["runtimeWorkspaceRoots"] != json!([])
        || reply["instructionSources"] != json!([])
        || reply["approvalPolicy"] != "never"
        || reply["activePermissionProfile"]["id"] != params["permissions"]
        || !reply["activePermissionProfile"]["extends"].is_null()
        || reply["sandbox"] != json!({"type":"readOnly","networkAccess":false})
    {
        return Err(GraphError::Isolation);
    }
    Ok(())
}

pub(super) fn inventory(reply: &Value, name: &str) -> Result<(), GraphError> {
    let servers = reply["data"].as_array().ok_or(GraphError::Inventory)?;
    if !reply["nextCursor"].is_null() {
        return Err(GraphError::Isolation);
    }
    let expected = query::tools();
    let mut found = false;
    for server in servers {
        let tools = server["tools"].as_object().ok_or(GraphError::Inventory)?;
        if server["resources"] != json!([]) || server["resourceTemplates"] != json!([]) {
            return Err(GraphError::Isolation);
        }
        if server["name"] != name {
            if server["runtimeStatus"] != "disabled" || !tools.is_empty() {
                return Err(GraphError::Isolation);
            }
            continue;
        }
        if found
            || server["runtimeStatus"] != "connected"
            || server["serverInfo"]["name"] != "swift-graph"
            || !server["toolsError"].is_null()
            || tools.len() != expected.len()
            || expected.iter().any(|tool| {
                !tool["name"]
                    .as_str()
                    .is_some_and(|key| tools.contains_key(key))
            })
        {
            return Err(GraphError::Inventory);
        }
        found = true;
    }
    if !found {
        return Err(GraphError::Inventory);
    }
    Ok(())
}
