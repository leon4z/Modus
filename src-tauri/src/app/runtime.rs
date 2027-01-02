// Purpose: Compose the desktop runtime and desktop command registration.

use crate::commands;
use crate::platform::tool_catalog::availability;
use std::sync::Mutex;

use tauri::Manager;
#[cfg(target_os = "macos")]
use objc2_app_kit::{NSColor, NSGlassEffectView, NSWindow};
#[cfg(target_os = "macos")]
use objc2_foundation::{NSPoint, NSRect, NSSize};
#[cfg(target_os = "macos")]
use window_vibrancy::{
    apply_liquid_glass, apply_vibrancy, NSGlassEffectViewStyle, NSVisualEffectMaterial,
};

/// Put the system sidebar material behind the webview. The page paints an opaque content area, so
/// the material only shows through the sidebar.
///
/// macOS 26+ stacks Liquid Glass over sidebar vibrancy: glass alone samples the desktop directly
/// and turns muddy grey over dark wallpapers. Both calls insert at the very back, so glass has to go
/// in first. Older systems keep vibrancy alone. A cosmetic failure must never stop the app from
/// starting, so the last resort is a plain window background.
#[cfg(target_os = "macos")]
fn apply_sidebar_material(window: &tauri::WebviewWindow) {
    if apply_liquid_glass(window, NSGlassEffectViewStyle::Regular, None, None).is_ok() {
        hide_glass_rim(window);
    }
    if let Err(err) = apply_vibrancy(window, NSVisualEffectMaterial::Sidebar, None, None) {
        eprintln!("sidebar vibrancy unavailable, using a plain window background: {err}");
        if let Some(ns_window) = native_window(window) {
            ns_window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
        }
    }
}

#[cfg(target_os = "macos")]
pub(super) fn native_window(window: &tauri::WebviewWindow) -> Option<&NSWindow> {
    let ns_window = window.ns_window().ok()?;
    // SAFETY: Tauri owns this NSWindow while `window` is alive, and setup runs on the main thread.
    unsafe { ns_window.cast::<NSWindow>().as_ref() }
}

/// Glass draws a bright rim along its bounds. Behind an edge-to-edge sidebar that rim would stop
/// abruptly at the content area, so push it just outside the window. Autoresizing keeps the outset.
#[cfg(target_os = "macos")]
fn hide_glass_rim(window: &tauri::WebviewWindow) {
    const RIM_OUTSET: f64 = 8.0;
    let Some(content) = native_window(window).and_then(|ns_window| ns_window.contentView()) else {
        return;
    };
    for view in content.subviews().iter() {
        if let Some(glass) = view.downcast_ref::<NSGlassEffectView>() {
            let bounds = content.bounds();
            glass.setFrame(NSRect::new(
                NSPoint::new(bounds.origin.x - RIM_OUTSET, bounds.origin.y - RIM_OUTSET),
                NSSize::new(
                    bounds.size.width + RIM_OUTSET * 2.0,
                    bounds.size.height + RIM_OUTSET * 2.0,
                ),
            ));
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    crate::platform::logging::record_panics();
    crate::platform::running::announce();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Fail before discovery if an installed macOS build was packaged with the wrong runtime.
            #[cfg(target_os = "macos")]
            if !cfg!(debug_assertions) {
                let shape = crate::platform::env::runtime_shape();
                if app.config().identifier != shape.internal_identifier()
                    || app.package_info().name != shape.macos_name()
                {
                    return Err("Application edition does not match its build configuration".into());
                }
            }
            let policy = if tauri::is_dev() {
                Ok(availability::source_resource())
            } else {
                app.path().resource_dir()
                    .map(|root| root.join(availability::RESOURCE_NAME))
                    .map_err(|err| err.to_string())
            };
            app.manage(Mutex::new(super::startup::open_registry(policy)));
            let window = app.get_webview_window("main").unwrap();

            #[cfg(target_os = "macos")]
            apply_sidebar_material(&window);
            #[cfg(target_os = "macos")]
            super::quit_guard::install(app.handle());
            super::window_layout::restore(&window);

            Ok(())
        })
        .on_window_event(super::quit_guard::on_window_event)
        .manage(crate::domains::app_updates::pending_app_update_state())
        .manage(crate::domains::discover::Opened::default())
        .invoke_handler(tauri::generate_handler![
            super::quit_guard::set_unsaved_changes,
            super::quit_guard::quit_discarding_changes,
            super::window_layout::set_ui_scale,
            super::open_file::open_in_text_editor,
            commands::app_updates::get_app_update_state,
            commands::app_updates::check_app_update,
            commands::app_updates::install_app_update,
            commands::app_updates::cancel_app_update,
            commands::app_updates::skip_app_update,
            commands::app_updates::set_auto_update_check_enabled,
            commands::app_updates::restart_app_for_update,
            commands::agents::list_agent_projects,
            commands::agents::get_agent_context,
            commands::agents::read_agent_item,
            commands::agents::save_agent_item,
            commands::agents::read_agent_hook,
            commands::agents::remove_agent_hook,
            commands::agents::trash_agent_plugin,
            commands::discover::discover_search,
            commands::discover::discover_open,
            commands::discover::discover_cancel,
            commands::discover::discover_servers,
            commands::discover::discover_plugins,
            commands::discover::discover_plugin_targets,
            commands::discover::discover_plugin_parts,
            commands::discover::discover_plugin_read,
            commands::discover::discover_plugin_command,
            commands::discover::discover_plugin_change,
            commands::discover::discover_cli_command,
            commands::discover::discover_cli_install,
            commands::discover::discover_refresh,
            commands::discover::discover_skill,
            commands::discover::discover_read,
            commands::discover::discover_add,
            commands::tools::list_tools,
            commands::tools::refresh_tool,
            commands::rules::preview_rule_change,
            commands::rules::write_rule,
            commands::rules::create_rule_file,
            commands::rules::create_rule_directory,
            commands::rules::delete_rule_entry,
            commands::rules::rename_rule_entry,
            commands::rules::copy_rule,
            commands::rules::diff_rules,
            commands::rules::read_rule_content,
            commands::skills::list_skills,
            commands::skills::list_all_skills,
            commands::skills::list_generic_skills,
            commands::skills::scan_skill_inventory,
            commands::skills::scan_skill_inventory_entry,
            commands::skills::list_skills_overview,
            commands::skills::read_skill_content,
            commands::skills::list_skill_files,
            commands::skills::read_skill_file,
            commands::skills::write_skill_file,
            commands::skills::install_skill_v2,
            commands::skills::copy_skill_to_tool,
            commands::skills::link_shared_skill_to_tool,
            commands::skills::rename_skill_source,
            commands::skills::uninstall_skill_v2,
            commands::skills::delete_skill_from_tool_v2,
            commands::skills::cleanup_duplicate_skill_sources,
            commands::skills::skill_destinations,
            commands::skills::diff_skill_text,
            commands::skills::create_local_skill,
            commands::skills::create_skill_entry,
            commands::skills::change_skill_entry,
            commands::skills::change_shared_source,
            commands::tools::list_configs,
            commands::tools::update_config,
            commands::tools::list_config_files,
            commands::tools::read_config_file,
            commands::tools::save_config_file,
            commands::tools::get_dashboard,
            commands::logging::write_application_log,
            commands::logging::get_application_log_path,
            commands::logging::list_application_logs,
            commands::logging::read_application_log,
            commands::logging::export_application_logs,
            commands::logging::write_skill_performance_log,
            commands::logging::get_skill_performance_log_path,
            commands::logging::write_module_performance_log,
            commands::logging::get_module_performance_log_path,
            commands::logging::list_module_performance_logs,
            commands::logging::read_module_performance_log,
            commands::logging::export_module_performance_logs,
            commands::app_settings::get_skill_note,
            commands::app_settings::set_skill_note,
            commands::app_settings::get_all_skill_notes,
            commands::rules::list_default_rules,
            commands::rules::get_default_rule_injection_baselines,
            commands::rules::set_default_rule_injection_baselines,
            commands::rules::save_default_rule,
            commands::rules::delete_default_rule,
            commands::rules::inject_default_rules,
            commands::rules::get_managed_rules_state,
            commands::rules::adopt_rule_management_targets,
            commands::rules::sync_managed_rule_targets,
            commands::rules::leave_rule_management_targets,
            commands::rules::get_injection_targets,
            commands::rules::set_injection_target,
            commands::tools::set_tool_folder,
            commands::tools::find_folder_sources,
            commands::tools::get_custom_tools,
            commands::tools::add_custom_tool,
            commands::tools::remove_custom_tool,
            commands::tools::get_managed_tools,
            commands::tools::get_handled_new_tool_ids,
            commands::tools::set_handled_new_tool_ids,
            commands::tools::set_managed_tools,
            commands::settings::is_initialized,
            commands::settings::get_language,
            commands::settings::set_language,
            commands::settings::get_theme,
            commands::settings::set_theme,
            commands::settings::get_ui_scale,
            commands::settings::get_usage_count_enabled,
            commands::settings::set_usage_count_enabled,
            commands::settings::get_damaged_config_copy,
            commands::usage_count::send_usage_count,
            commands::command_line::get_command_line,
            commands::command_line::install_command_line,
            commands::command_line::uninstall_command_line,
            crate::platform::outside::last_outside_change,
            commands::settings::get_runtime_info,
            commands::settings::get_skill_performance_diagnostics_enabled,
            commands::settings::set_skill_performance_diagnostics_enabled,
            commands::settings::get_module_performance_diagnostics_enabled,
            commands::settings::set_module_performance_diagnostics_enabled,
            commands::mcp::list_mcp_servers,
            commands::mcp::get_mcp_diagnostics,
            commands::mcp::list_mcp_config_sources,
            commands::mcp::read_mcp_server_config_fragment,
            commands::mcp::save_mcp_server_config_fragment,
            commands::mcp::mcp_add_places,
            commands::mcp::mcp_add_preview,
            commands::mcp::mcp_add,
            commands::mcp::mcp_program_found,
            commands::mcp::mcp_remove,
            commands::translation::get_translation_provider_config,
            commands::translation::set_translation_provider_config,
            commands::translation::set_translation_api_key,
            commands::translation::clear_translation_api_key,
            commands::translation::translation_system_status,
            commands::translation::translation_online_status,
            commands::translation::check_online_translation_services,
            commands::translation::test_translation_provider,
            commands::translation::translate_markdown,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
