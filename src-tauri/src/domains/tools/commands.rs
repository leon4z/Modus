// Purpose: Tauri command adapters for Tools domain behavior.

use super::*;
use crate::adapters::skills::ConfigEntry;
use crate::adapters::{DetectedTool, ToolRegistry};
use std::sync::Mutex;
use tauri::State;

#[tauri::command(async)]
pub fn list_tools(registry: State<'_, Mutex<ToolRegistry>>) -> Vec<DetectedTool> {
    let registry = registry.lock().unwrap();
    list_tools_domain(&registry)
}

#[tauri::command]
pub fn refresh_tool(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
) -> Option<DetectedTool> {
    let registry = registry.lock().unwrap();
    refresh_tool_domain(&registry, tool_id)
}

#[tauri::command]
pub fn list_configs(registry: State<'_, Mutex<ToolRegistry>>, tool_id: String) -> Vec<ConfigEntry> {
    let registry = registry.lock().unwrap();
    list_configs_domain(&registry, tool_id)
}

#[tauri::command]
pub fn update_config(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    key: String,
    value: String,
) -> Result<(), String> {
    let _turn = crate::platform::lock::files()?;
    let registry = registry.lock().unwrap();
    update_config_domain(&registry, tool_id, key, value)
}

#[tauri::command]
pub fn list_config_files(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
) -> Vec<ConfigFileDescriptor> {
    let registry = registry.lock().unwrap();
    list_config_files_domain(&registry, tool_id)
}

#[tauri::command]
pub fn read_config_file(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    file_id: String,
) -> Result<ConfigFileContent, String> {
    let registry = registry.lock().unwrap();
    read_config_file_domain(&registry, tool_id, file_id)
}

#[tauri::command]
pub fn save_config_file(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    file_id: String,
    content: String,
    expected_revision: Option<String>,
) -> Result<ConfigFileSaveResult, String> {
    let _turn = crate::platform::lock::files()?;
    let registry = registry.lock().unwrap();
    save_config_file_domain(
        &registry, tool_id, file_id, content, expected_revision, &app_config::load_config(),
    )
}

#[tauri::command(async)]
pub fn get_dashboard(registry: State<'_, Mutex<ToolRegistry>>) -> DashboardData {
    let registry = registry.lock().unwrap();
    get_dashboard_domain(&registry)
}

#[tauri::command(async)]
pub fn set_tool_folder(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    default_folder: String,
    folder: String,
) -> Result<FolderContents, String> {
    let home = crate::platform::env::home_dir();
    set_tool_folder_domain(&mut registry.lock().unwrap(), &home, &tool_id, &default_folder, &folder)
}

#[tauri::command(async)]
pub fn find_folder_sources(folder: String) -> Result<FolderSources, String> {
    find_folder_sources_domain(&crate::platform::env::home_dir(), &folder)
}

#[tauri::command]
pub fn get_custom_tools() -> Vec<app_config::CustomTool> {
    get_custom_tools_domain()
}

#[tauri::command]
pub fn add_custom_tool(tool: app_config::CustomTool) -> Result<(), String> {
    add_custom_tool_domain(tool)
}

#[tauri::command]
pub fn remove_custom_tool(tool_id: String) -> Result<(), String> {
    remove_custom_tool_domain(tool_id)
}

#[tauri::command]
pub fn get_managed_tools() -> Vec<String> {
    get_managed_tools_domain()
}

#[tauri::command]
pub fn get_handled_new_tool_ids() -> Vec<String> {
    get_handled_new_tool_ids_domain()
}

#[tauri::command]
pub fn set_handled_new_tool_ids(tool_ids: Vec<String>) -> Result<(), String> {
    set_handled_new_tool_ids_domain(tool_ids)
}

#[tauri::command]
pub fn set_managed_tools(
    tool_ids: Vec<String>,
    before: Option<Vec<String>>,
) -> Result<(), String> {
    set_managed_tools_domain(tool_ids, before)
}
