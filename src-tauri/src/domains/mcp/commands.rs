// Purpose: Tauri command adapter for MCP domain behavior.

use super::adding::{self, AddOutcome, AddPlace, AddPreview, AddTarget};
use super::dialects::NewServer;
use super::*;
use crate::adapters::skills::McpServerInfo;
use crate::adapters::ToolRegistry;
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
pub fn list_mcp_servers(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
) -> Vec<McpServerInfo> {
    let registry = registry.lock().unwrap();
    let Ok(seen) = registry.of(&tool_id) else { return vec![] };
    list_mcp_servers_domain(&seen, seen.agent().into())
}

#[tauri::command]
pub fn get_mcp_diagnostics(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
) -> Result<McpDiagnosticResult, String> {
    let registry = registry.lock().unwrap();
    let seen = registry.of(&tool_id)?;
    Ok(get_mcp_diagnostics_domain(&seen, seen.agent().into()))
}

#[tauri::command]
pub fn list_mcp_config_sources(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
) -> Result<Vec<McpConfigSourceInfo>, String> {
    sources_of(&registry.lock().unwrap(), &tool_id)
}

/// The MCP files of an agent, or of one member.
pub(crate) fn sources_of(registry: &ToolRegistry, address: &str) -> Result<Vec<McpConfigSourceInfo>, String> {
    let seen = registry.of(address)?;
    let fixed = registry.settings_of(address).is_err();
    let mut sources = list_mcp_config_sources_domain(&seen, seen.agent().into());
    sources.iter_mut().for_each(|source| source.editable &= !fixed);
    Ok(sources)
}

#[tauri::command]
pub fn read_mcp_server_config_fragment(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    source_id: String,
    server_name: String,
) -> Result<McpServerConfigFragment, String> {
    let registry = registry.lock().unwrap();
    let seen = registry.of(&tool_id)?;
    let mut found = read_mcp_server_config_fragment_domain(&seen, seen.agent().into(), source_id, server_name)?;
    found.editable &= registry.settings_of(&tool_id).is_ok();
    Ok(found)
}

#[tauri::command]
pub fn save_mcp_server_config_fragment(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    source_id: String,
    server_name: String,
    content: String,
    expected_revision: Option<String>,
) -> Result<McpServerConfigSaveResult, String> {
    let _turn = crate::platform::lock::files()?;
    let registry = registry.lock().unwrap();
    let seen = registry.settings_of(&tool_id)?;
    save_mcp_server_config_fragment_domain(
        &seen, seen.agent().into(), source_id, server_name, content, expected_revision,
        &crate::platform::config::load_config(),
    )
}

/// Where a new server can go. Reads the files, writes nothing.
#[tauri::command(async)]
pub fn mcp_add_places(
    registry: State<'_, Mutex<ToolRegistry>>,
    server: NewServer,
) -> Result<Vec<AddPlace>, String> {
    let config = crate::platform::config::load_config();
    adding::places(&registry.lock().unwrap(), &server, &config)
}

#[tauri::command(async)]
pub fn mcp_add_preview(
    registry: State<'_, Mutex<ToolRegistry>>,
    server: NewServer,
    targets: Vec<AddTarget>,
) -> Result<Vec<AddPreview>, String> {
    let config = crate::platform::config::load_config();
    adding::preview(&registry.lock().unwrap(), &server, &targets, &config)
}

#[tauri::command(async)]
pub fn mcp_add(
    registry: State<'_, Mutex<ToolRegistry>>,
    server: NewServer,
    targets: Vec<AddTarget>,
) -> Result<Vec<AddOutcome>, String> {
    let _turn = crate::platform::lock::files()?;
    let config = crate::platform::config::load_config();
    adding::add(&registry.lock().unwrap(), &server, &targets, &config)
}

/// Whether the terminal of the user finds this program.
#[tauri::command(async)]
pub fn mcp_program_found(name: String) -> bool {
    crate::platform::programs::find(&name).is_some()
}

#[tauri::command(async)]
pub fn mcp_remove(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    source_id: String,
    server_name: String,
    expected_revision: String,
) -> Result<String, String> {
    let _turn = crate::platform::lock::files()?;
    let config = crate::platform::config::load_config();
    let target = AddTarget { tool_id, source_id };
    adding::remove(
        &registry.lock().unwrap(),
        &target,
        &server_name,
        &expected_revision,
        &config,
    )
}
