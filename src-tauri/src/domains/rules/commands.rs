// Purpose: Tauri command adapters for Rules domain behavior.

use super::*;
use crate::adapters::ToolRegistry;
use crate::platform::{lock, tool_adapters::members::split_member};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::State;

use super::preview::Operation;

#[tauri::command]
pub fn preview_rule_change(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    path: String,
    operation: Operation,
    content: String,
) -> Result<preview::Preview, String> {
    let registry = registry.lock().unwrap();
    preview::inspect(&registry, &tool_id, &path, operation, &content)
}

#[tauri::command]
pub fn write_rule(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    path: String,
    content: String,
    expected_content: String,
    revision: String,
) -> Result<Option<String>, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    let checked = preview::verify(
        &registry,
        &tool_id,
        &path,
        Operation::Save,
        &content,
        &revision,
    )?;
    let seen = registry.of(&tool_id)?;
    files::save_snapshot(
        &seen,
        seen.agent(),
        &path,
        &content,
        &expected_content,
        checked.snapshot,
    )?;
    Ok(preview::identity(&checked.path).ok())
}

#[tauri::command]
pub fn create_rule_file(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    path: String,
    content: String,
    revision: String,
) -> Result<Option<String>, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    let checked = preview::verify(
        &registry,
        &tool_id,
        &path,
        Operation::Create,
        &content,
        &revision,
    )?;
    let seen = registry.of(&tool_id)?;
    create_rule_file_domain(&seen, seen.agent().into(), path, content)?;
    Ok(preview::identity(&checked.path).ok())
}

#[tauri::command]
pub fn create_rule_directory(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    path: String,
) -> Result<(), String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    let seen = registry.of_rule(&tool_id, &path)?;
    create_rule_directory_domain(&seen, seen.agent().into(), path)
}

#[tauri::command]
pub fn delete_rule_entry(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    path: String,
    dry_run: bool,
    revision: Option<String>,
) -> Result<RuleFileChangePreview, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    if dry_run {
        let seen = registry.of_rule(&tool_id, &path)?;
        return plan_rule_delete(&seen, seen.agent().into(), path);
    }
    let checked = preview::verify(
        &registry,
        &tool_id,
        &path,
        Operation::Delete,
        "",
        revision.as_deref().unwrap_or(""),
    )?;
    let entry = checked.entry.ok_or("missing deletion preview")?;
    entry.apply(split_member(&tool_id).0)?;
    Ok(entry.listing)
}

#[tauri::command]
pub fn rename_rule_entry(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    path: String,
    new_name: String,
    revision: String,
) -> Result<String, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    let checked = preview::verify(
        &registry,
        &tool_id,
        &path,
        Operation::Rename,
        &new_name,
        &revision,
    )?;
    checked
        .entry
        .ok_or("missing rename preview")?
        .apply(split_member(&tool_id).0)
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn copy_rule(
    registry: State<'_, Mutex<ToolRegistry>>,
    source_tool_id: String,
    revision: String,
    target_tool_id: String,
    target_path: String,
    content: String,
    append: bool,
) -> Result<(), String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    crate::platform::tool_catalog::availability::require_tool(split_member(&source_tool_id).0)?;
    let op = if append {
        Operation::Append
    } else {
        Operation::Copy
    };
    let checked = preview::verify(
        &registry,
        &target_tool_id,
        &target_path,
        op,
        &content,
        &revision,
    )?;
    let seen = registry.of(&target_tool_id)?;
    files::copy_snapshot(
        &seen,
        seen.agent(),
        &target_path,
        &content,
        append,
        checked.snapshot,
    )
}

#[tauri::command]
pub fn diff_rules(
    left_content: String,
    left_label: String,
    right_content: String,
    right_label: String,
) -> DiffResult {
    diff_rules_domain(left_content, left_label, right_content, right_label)
}

#[tauri::command(async)]
pub fn read_rule_content(path: String) -> Result<OpenedRule, String> {
    read_rule_content_domain(path)
}

#[tauri::command(async)]
pub fn list_default_rules() -> Vec<app_config::DefaultRule> {
    list_default_rules_domain()
}

#[tauri::command(async)]
pub fn get_default_rule_injection_baselines() -> app_config::DefaultRuleInjectionBaselines {
    get_default_rule_injection_baselines_domain()
}

#[tauri::command]
pub fn set_default_rule_injection_baselines(
    baselines: app_config::DefaultRuleInjectionBaselines,
) -> Result<(), String> {
    set_default_rule_injection_baselines_domain(baselines)
}

#[tauri::command]
pub fn save_default_rule(
    rule: app_config::DefaultRule,
    expected_content: Option<String>,
) -> Result<(), String> {
    save_default_rule_domain(rule, expected_content.as_deref())
}

#[tauri::command]
pub fn delete_default_rule(rule_id: String) -> Result<(), String> {
    delete_default_rule_domain(rule_id)
}

#[tauri::command]
pub fn inject_default_rules(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    expected_path: String,
    revision: String,
) -> Result<String, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    let checked = preview::verify(
        &registry,
        &tool_id,
        &expected_path,
        Operation::Inject,
        "",
        &revision,
    )?;
    preview::apply_injection(checked, split_member(&tool_id).0)
}

#[tauri::command(async)]
pub fn get_managed_rules_state(
    registry: State<'_, Mutex<ToolRegistry>>,
) -> Result<ManagedRulesState, String> {
    let registry = registry.lock().unwrap();
    Ok(get_managed_rules_state_domain(&registry))
}

#[tauri::command]
pub fn adopt_rule_management_targets(
    registry: State<'_, Mutex<ToolRegistry>>,
    rule_id: String,
    tool_ids: Vec<String>,
) -> Result<ManagedRulesActionResult, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    adopt_rule_management_targets_domain(&registry, rule_id, tool_ids)
}

#[tauri::command]
pub fn sync_managed_rule_targets(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_ids: Vec<String>,
) -> Result<ManagedRulesActionResult, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    sync_managed_rule_targets_domain(&registry, tool_ids)
}

#[tauri::command]
pub fn leave_rule_management_targets(
    registry: State<'_, Mutex<ToolRegistry>>,
    rule_id: String,
    tool_ids: Vec<String>,
    remove_managed_block: bool,
    dry_run: Option<bool>,
    revision: Option<String>,
    expected_path: Option<String>,
) -> Result<ManagedRulesActionResult, String> {
    let _turn = lock::files()?;
    let registry = registry.lock().unwrap();
    let checked = if remove_managed_block && !dry_run.unwrap_or(false) {
        if tool_ids.len() != 1 || rule_id != "common_rule" {
            return Err("Invalid rule removal".into());
        }
        Some(preview::verify(
            &registry,
            &tool_ids[0],
            expected_path.as_deref().unwrap_or(""),
            Operation::Remove,
            "",
            revision.as_deref().unwrap_or(""),
        )?)
    } else {
        None
    };
    leave_rule_management_targets_domain(
        &registry,
        rule_id,
        tool_ids,
        remove_managed_block,
        dry_run.unwrap_or(false),
        checked,
    )
}

#[tauri::command(async)]
pub fn get_injection_targets() -> HashMap<String, String> {
    get_injection_targets_domain()
}

#[tauri::command]
pub fn set_injection_target(tool_id: String, path: String) -> Result<(), String> {
    set_injection_target_domain(tool_id, path)
}
