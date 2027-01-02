// Purpose: Tauri command adapters for Modus application updates.

use super::*;

#[tauri::command]
pub fn get_app_update_state(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
) -> AppUpdateViewState {
    get_app_update_state_domain(app.package_info().version.to_string(), &pending_update)
}

#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
    reason: String,
) -> Result<AppUpdateViewState, String> {
    check_app_update_domain(app, pending_update, reason).await
}

#[tauri::command]
pub async fn install_app_update(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
    candidate_id: String,
    attempt: u64,
) -> Result<AppUpdateViewState, String> {
    install_app_update_domain(app, pending_update, candidate_id, attempt).await
}

#[tauri::command]
pub fn cancel_app_update(pending_update: State<'_, PendingAppUpdate>, attempt: u64) {
    cancel_app_update_domain(&pending_update, attempt)
}

#[tauri::command]
pub fn skip_app_update(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
) -> Result<AppUpdateViewState, String> {
    skip_app_update_domain(app, pending_update)
}

#[tauri::command]
pub fn restart_app_for_update(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
) -> Result<(), String> {
    restart_app_for_update_domain(app, &pending_update)
}

#[tauri::command]
pub fn set_auto_update_check_enabled(enabled: bool) -> Result<(), String> {
    set_auto_update_check_enabled_domain(enabled)
}
