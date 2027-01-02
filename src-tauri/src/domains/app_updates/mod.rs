// Purpose: Own Modus application update channel, state, and installer workflows.

mod candidate;
pub mod commands;
mod download;

use crate::platform::config::{self, AppAvailableUpdate, AppUpdateState};
use crate::platform::env::{self, RuntimeUpdateChannel};
use crate::platform::logging::{self, LogCategory, LogEvent, LogLevel};
use chrono::{DateTime, Duration, Utc};
use semver::Version;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const STABLE_UPDATE_ENDPOINT: &str =
    "https://github.com/leon4z/Modus/releases/latest/download/latest.json";
const TEST_UPDATE_ENDPOINT: &str =
    "https://github.com/leon4z/Modus/releases/download/modus-test/latest.json";
/// Once a day after a check that worked. A failed one, such as offline, is tried again after an hour.
const STARTUP_CHECK_INTERVAL_HOURS: i64 = 24;
const STARTUP_CHECK_RETRY_HOURS: i64 = 1;
/// For the small file that names the newest version.
const CHECK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Default)]
pub struct PendingAppUpdate {
    offer: Mutex<Option<Update>>,
    busy: AtomicBool,
    installed_version: OnceLock<String>,
    stop: download::Stop,
}

// Never hold a synchronous lock across network I/O.
struct Operation<'a>(&'a AtomicBool);
impl Drop for Operation<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
impl PendingAppUpdate {
    fn start(&self) -> Result<Operation<'_>, String> {
        if self.busy.swap(true, Ordering::Acquire) {
            return Err("An update operation is already running".into());
        }
        Ok(Operation(&self.busy))
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateViewState {
    pub status: String,
    pub channel: String,
    pub can_check: bool,
    pub auto_check: bool,
    pub source: Option<String>,
    pub current_version: String,
    pub available_update: Option<AppAvailableUpdate>,
    pub last_startup_check_at: Option<String>,
    pub last_successful_check_at: Option<String>,
    pub last_failure_at: Option<String>,
    pub last_failure_summary: Option<String>,
}

pub fn pending_app_update_state() -> PendingAppUpdate {
    PendingAppUpdate::default()
}

pub fn get_app_update_state_domain(
    app_version: String,
    pending: &PendingAppUpdate,
) -> AppUpdateViewState {
    view_state_from_persisted(
        if pending.installed_version.get().is_some() {
            "restart_needed"
        } else {
            "idle"
        },
        &load_current_app_update_state(&app_version),
        app_version,
    )
}

pub async fn check_app_update_domain(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
    reason: String,
) -> Result<AppUpdateViewState, String> {
    let _guard = pending_update.start()?;
    if pending_update.installed_version.get().is_some() {
        return Ok(get_app_update_state_with_status(
            "restart_needed",
            app.package_info().version.to_string(),
        ));
    }
    run_update_check(app, &pending_update, normalize_check_reason(&reason)).await
}

/// Stops the download. Once the package is there, installing it goes on.
pub fn cancel_app_update_domain(pending: &PendingAppUpdate, attempt: u64) {
    pending.stop.ask(attempt);
}

pub async fn install_app_update_domain(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
    candidate_id: String,
    attempt: u64,
) -> Result<AppUpdateViewState, String> {
    let _guard = pending_update.start()?;
    let app_version = app.package_info().version.to_string();
    if !current_channel().can_check {
        return Ok(get_app_update_state_with_status("disabled", app_version));
    }
    if pending_update.installed_version.get().is_some() {
        return Ok(get_app_update_state_with_status(
            "restart_needed",
            app_version,
        ));
    }
    // A cached offer may have changed since it was rendered. A new candidate needs a new click.
    let check = run_update_check(app.clone(), &pending_update, CheckReason::Manual);
    let Some(checked) = pending_update.stop.or(attempt, check).await else {
        return Ok(cancelled(app_version));
    };
    let checked = checked?;
    if checked.status != "available"
        || !checked
            .available_update
            .as_ref()
            .is_some_and(|offer| !candidate_id.is_empty() && offer.candidate_id == candidate_id)
    {
        return Ok(checked);
    }
    let update = pending_update
        .offer
        .lock()
        .map_err(|_| "pending update lock poisoned")?
        .take()
        .ok_or("Missing update candidate")?;
    if candidate::id(&checked.channel, &update) != candidate_id {
        return Err("Update changed. Check again before installing.".into());
    }
    write_update_log("app_update_install", "started", None);
    match install_verified(&app, &update, &pending_update.stop, attempt).await {
        Ok(Installed::No) => Ok(cancelled(app_version)),
        Ok(Installed::Yes) => {
            let _ = pending_update.installed_version.set(update.version);
            write_update_log("app_update_install", "restart_needed", None);
            Ok(get_app_update_state_with_status(
                "restart_needed",
                app_version,
            ))
        }
        Err(error) => {
            write_update_failure("app_update_install", &error)?;
            Ok(get_app_update_state_with_status("failed", app_version))
        }
    }
}

#[cfg(target_os = "macos")]
fn verify_destination(app: &AppHandle, version: &str) -> Result<std::path::PathBuf, String> {
    use tauri::Manager;
    // Use the same startup path as Tauri's restart, even after replacing the bundle.
    let executable = tauri::process::current_binary(&app.env()).map_err(|_| "destination")?;
    crate::platform::macos_package::Package {
        edition: env::runtime_shape(),
        version,
        arch: std::env::consts::ARCH,
    }
    .check_destination(&executable)
    .map_err(|_| "destination")?;
    Ok(executable)
}

/// The offer stays, so the user can start again.
fn cancelled(app_version: String) -> AppUpdateViewState {
    write_update_log("app_update_install", "cancelled", None);
    get_app_update_state_with_status("cancelled", app_version)
}

enum Installed {
    Yes,
    /// The user stopped the download.
    No,
}

#[derive(Clone, Serialize)]
struct DownloadProgress {
    received: u64,
    total: Option<u64>,
}

/// The updater returns bytes only after verifying their signature. `None` when the user stopped it.
async fn download_verified(
    app: &AppHandle,
    update: &Update,
    stop: &download::Stop,
    attempt: u64,
) -> Result<Option<Vec<u8>>, String> {
    use tauri::Emitter;
    let received = AtomicU64::new(0);
    let mut shown = std::time::Instant::now();
    let on_chunk = |size: usize, total: Option<u64>| {
        let now = received.fetch_add(size as u64, Ordering::Relaxed) + size as u64;
        if shown.elapsed().as_millis() >= 100 || total == Some(now) {
            shown = std::time::Instant::now();
            let _ = app.emit("modus-update-progress", DownloadProgress { received: now, total });
        }
    };
    let download = download::while_moving(
        update.download(on_chunk, || {}),
        &received,
        download::WINDOW,
        download::LEAST_IN_WINDOW,
    );
    match stop.or(attempt, download).await {
        None => Ok(None),
        Some(None) => Err("slow".into()),
        Some(Some(bytes)) => bytes.map(Some).map_err(|_| "download".into()),
    }
}

async fn install_verified(
    app: &AppHandle,
    update: &Update,
    stop: &download::Stop,
    attempt: u64,
) -> Result<Installed, String> {
    use tauri::Emitter;
    #[cfg(target_os = "macos")]
    let executable = verify_destination(app, &update.current_version)?;
    let Some(bytes) = download_verified(app, update, stop, attempt).await? else {
        return Ok(Installed::No);
    };
    let _ = app.emit("modus-update-installing", ());
    #[cfg(target_os = "macos")]
    {
        crate::platform::macos_package::Package {
            edition: env::runtime_shape(),
            version: &update.version,
            arch: std::env::consts::ARCH,
        }
        .install(&bytes, &executable, &update.current_version)?;
    }
    #[cfg(not(target_os = "macos"))]
    update.install(&bytes).map_err(|_| "install".to_string())?;
    Ok(Installed::Yes)
}

pub fn skip_app_update_domain(
    app: AppHandle,
    pending_update: State<'_, PendingAppUpdate>,
) -> Result<AppUpdateViewState, String> {
    let _guard = pending_update.start()?;
    let app_version = app.package_info().version.to_string();
    if pending_update.installed_version.get().is_some() {
        return Ok(get_app_update_state_with_status(
            "restart_needed",
            app_version,
        ));
    }
    if !current_channel().can_check {
        clear_pending_update(&pending_update)?;
        return Ok(get_app_update_state_with_status("disabled", app_version));
    }

    let mut persisted = load_current_app_update_state(&app_version);
    if let Some(available) = persisted.available_update.clone() {
        persisted.skipped_update_version = Some(available.version);
        persisted.available_update = None;
        persisted.last_failure_at = None;
        persisted.last_failure_summary = None;
        persist_app_update_state(persisted.clone())?;
        clear_pending_update(&pending_update)?;
        write_update_log("app_update_skip", "ok", None);
    }

    Ok(view_state_from_persisted(
        skip_app_update_status(&persisted),
        &persisted,
        app_version,
    ))
}

pub fn set_auto_update_check_enabled_domain(enabled: bool) -> Result<(), String> {
    config::update_config(|config| {
        config.auto_update_check_enabled = enabled;
        Ok(())
    })
    .map(|_| ())
}

pub fn restart_app_for_update_domain(
    app: AppHandle,
    pending: &PendingAppUpdate,
) -> Result<(), String> {
    if !current_channel().can_check || pending.installed_version.get().is_none() {
        return Err("No installed update is waiting for restart".into());
    }
    #[cfg(target_os = "macos")]
    verify_destination(&app, pending.installed_version.get().ok_or("destination")?)?;
    app.restart()
}

async fn run_update_check(
    app: AppHandle,
    pending_update: &State<'_, PendingAppUpdate>,
    reason: CheckReason,
) -> Result<AppUpdateViewState, String> {
    let app_version = app.package_info().version.to_string();
    let channel = current_channel();
    if !channel.can_check {
        clear_pending_update(pending_update)?;
        return Ok(get_app_update_state_with_status("disabled", app_version));
    }

    let mut persisted = load_current_app_update_state(&app_version);
    let enabled = config::load_config().auto_update_check_enabled;
    if !check_allowed(reason, enabled, &persisted, Utc::now()) {
        return Ok(view_state_from_persisted("idle", &persisted, app_version));
    }

    let now = Utc::now().to_rfc3339();
    if reason == CheckReason::Startup {
        persisted.last_startup_check_at = Some(now.clone());
        persist_app_update_state(persisted.clone())?;
    }

    write_update_log("app_update_check", reason.as_log_result(), None);

    let endpoint = channel
        .source
        .clone()
        .ok_or_else(|| "update source is unavailable".to_string())?;
    let endpoint = tauri::Url::parse(&endpoint).map_err(|error| error.to_string())?;
    let update = app
        .updater_builder()
        .timeout(CHECK_TIMEOUT)
        .version_comparator(|_, _| true)
        .endpoints(vec![endpoint])
        .map_err(|error| error.to_string())?
        .build()
        .map_err(|error| error.to_string())?
        .check()
        .await
        .map_err(|_| "source".to_string())
        .and_then(|offer| match offer {
            Some(item) => candidate::eligible(&channel, &item, &app_version)
                .map(|eligible| eligible.then_some(item))
                .map_err(|_| "candidate".to_string()),
            None => Ok(None),
        });

    match update {
        Ok(Some(update)) => {
            let available = update_metadata(&update, &channel.channel);
            persisted.last_successful_check_at = Some(Utc::now().to_rfc3339());
            persisted.last_failure_at = None;
            persisted.last_failure_summary = None;
            if skipped_update_matches(&persisted, &available) {
                persisted.available_update = None;
                persist_app_update_state(persisted.clone())?;
                clear_pending_update(pending_update)?;
                write_update_log("app_update_check", "skipped", None);
                Ok(view_state_from_persisted(
                    "skipped",
                    &persisted,
                    app_version,
                ))
            } else {
                persisted.skipped_update_version = None;
                persisted.available_update = Some(available);
                persist_app_update_state(persisted.clone())?;
                replace_pending_update(pending_update, Some(update))?;
                write_update_log("app_update_check", "available", None);
                Ok(view_state_from_persisted(
                    "available",
                    &persisted,
                    app_version,
                ))
            }
        }
        Ok(None) => {
            persisted.available_update = None;
            persisted.last_successful_check_at = Some(Utc::now().to_rfc3339());
            persisted.last_failure_at = None;
            persisted.last_failure_summary = None;
            persist_app_update_state(persisted.clone())?;
            clear_pending_update(pending_update)?;
            write_update_log("app_update_check", "current", None);
            Ok(view_state_from_persisted(
                "current",
                &persisted,
                app_version,
            ))
        }
        Err(error) => {
            clear_pending_update(pending_update)?;
            persisted.last_failure_at = Some(Utc::now().to_rfc3339());
            persisted.last_failure_summary = Some(error.clone());
            persist_app_update_state(persisted.clone())?;
            write_update_log("app_update_check", "failed", Some(error));
            Ok(view_state_from_persisted("failed", &persisted, app_version))
        }
    }
}

fn current_channel() -> ChannelInfo {
    channel_info(env::runtime_shape().update_channel())
}

fn channel_info(channel: RuntimeUpdateChannel) -> ChannelInfo {
    match channel {
        RuntimeUpdateChannel::Disabled => ChannelInfo {
            channel: "disabled".to_string(),
            can_check: false,
            source: None,
        },
        RuntimeUpdateChannel::Test => ChannelInfo {
            channel: "test".to_string(),
            can_check: true,
            source: Some(TEST_UPDATE_ENDPOINT.to_string()),
        },
        RuntimeUpdateChannel::Stable => ChannelInfo {
            channel: "stable".to_string(),
            can_check: true,
            source: Some(STABLE_UPDATE_ENDPOINT.to_string()),
        },
    }
}

fn view_state_from_persisted(
    status: &str,
    persisted: &AppUpdateState,
    app_version: String,
) -> AppUpdateViewState {
    let channel = current_channel();
    AppUpdateViewState {
        status: status.to_string(),
        channel: channel.channel,
        can_check: channel.can_check,
        auto_check: config::load_config().auto_update_check_enabled,
        source: channel.source,
        current_version: app_version,
        available_update: persisted.available_update.clone(),
        last_startup_check_at: persisted.last_startup_check_at.clone(),
        last_successful_check_at: persisted.last_successful_check_at.clone(),
        last_failure_at: persisted.last_failure_at.clone(),
        last_failure_summary: persisted.last_failure_summary.clone(),
    }
}

fn get_app_update_state_with_status(status: &str, app_version: String) -> AppUpdateViewState {
    view_state_from_persisted(
        status,
        &load_current_app_update_state(&app_version),
        app_version,
    )
}

fn load_current_app_update_state(app_version: &str) -> AppUpdateState {
    let mut state = config::load_config().app_update_state;
    let channel = current_channel();
    let mismatched = state.available_update.as_ref().is_some_and(|item| {
        item.channel != channel.channel || !candidate::accepts(&channel.channel, &item.version)
    });
    if mismatched {
        state.available_update = None;
    }
    if prune_installed_available_update(&mut state, app_version) || mismatched {
        let _ = persist_app_update_state(state.clone());
    }
    state
}

fn prune_installed_available_update(state: &mut AppUpdateState, app_version: &str) -> bool {
    let mut changed = false;

    if let Some(available) = state.available_update.as_ref() {
        if available_update_is_installed_or_older(available, app_version) {
            state.available_update = None;
            changed = true;
        }
    }

    if let Some(skipped_version) = state.skipped_update_version.as_deref() {
        if version_is_installed_or_older(skipped_version, app_version) {
            state.skipped_update_version = None;
            changed = true;
        }
    }

    changed
}

fn available_update_is_installed_or_older(
    available: &AppAvailableUpdate,
    app_version: &str,
) -> bool {
    version_is_installed_or_older(&available.version, app_version)
}

fn version_is_installed_or_older(candidate_version: &str, app_version: &str) -> bool {
    if candidate_version == app_version {
        return true;
    }

    let Ok(current_version) = Version::parse(app_version) else {
        return false;
    };
    let Ok(candidate_version) = Version::parse(candidate_version) else {
        return false;
    };

    current_version >= candidate_version
}

fn skipped_update_matches(state: &AppUpdateState, available: &AppAvailableUpdate) -> bool {
    state.skipped_update_version.as_deref() == Some(available.version.as_str())
}

fn skip_app_update_status(state: &AppUpdateState) -> &'static str {
    if state.skipped_update_version.is_some() {
        "skipped"
    } else {
        "current"
    }
}

fn persist_app_update_state(next: AppUpdateState) -> Result<(), String> {
    config::update_config(|config| {
        config.app_update_state = next;
        Ok(())
    })
    .map(|_| ())
}

fn update_metadata(update: &Update, channel: &str) -> AppAvailableUpdate {
    AppAvailableUpdate {
        candidate_id: candidate::id(channel, update),
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        channel: channel.to_string(),
        date: update.date.map(|date| date.to_string()),
        body: update.body.clone(),
    }
}

fn replace_pending_update(
    pending_update: &State<'_, PendingAppUpdate>,
    update: Option<Update>,
) -> Result<(), String> {
    let mut guard = pending_update
        .offer
        .lock()
        .map_err(|_| "pending update lock poisoned".to_string())?;
    *guard = update;
    Ok(())
}

fn clear_pending_update(pending_update: &State<'_, PendingAppUpdate>) -> Result<(), String> {
    replace_pending_update(pending_update, None)
}

fn check_allowed(
    reason: CheckReason,
    auto_check_enabled: bool,
    state: &AppUpdateState,
    now: DateTime<Utc>,
) -> bool {
    reason == CheckReason::Manual || (auto_check_enabled && startup_check_due(state, now))
}

fn startup_check_due(state: &AppUpdateState, now: DateTime<Utc>) -> bool {
    let passed = |last: &Option<String>, hours| {
        last.as_deref()
            .and_then(|last| DateTime::parse_from_rfc3339(last).ok())
            .map_or(true, |last| {
                now.signed_duration_since(last.with_timezone(&Utc)) >= Duration::hours(hours)
            })
    };
    passed(&state.last_startup_check_at, STARTUP_CHECK_RETRY_HOURS)
        && passed(&state.last_successful_check_at, STARTUP_CHECK_INTERVAL_HOURS)
}

fn write_update_failure(action: &str, error: &str) -> Result<(), String> {
    let mut state = config::load_config().app_update_state;
    state.available_update = None;
    state.last_failure_at = Some(Utc::now().to_rfc3339());
    state.last_failure_summary = Some(error.to_string());
    persist_app_update_state(state)?;
    write_update_log(action, "failed", Some(error.to_string()));
    Ok(())
}

fn write_update_log(action: &str, result: &str, error: Option<String>) {
    let _ = logging::write_log_event(LogEvent {
        level: if result == "failed" {
            LogLevel::Warn
        } else {
            LogLevel::Info
        },
        category: LogCategory::System,
        action: action.to_string(),
        result: Some(result.to_string()),
        message: None,
        tool_id: None,
        target_role: Some("app_update".to_string()),
        target_path: None,
        error,
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ChannelInfo {
    channel: String,
    can_check: bool,
    source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckReason {
    Startup,
    Manual,
}

impl CheckReason {
    fn as_log_result(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Manual => "manual",
        }
    }
}

fn normalize_check_reason(reason: &str) -> CheckReason {
    if reason.trim().eq_ignore_ascii_case("startup") {
        CheckReason::Startup
    } else {
        CheckReason::Manual
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_operations_are_refused_and_failure_releases_the_guard() {
        let pending = PendingAppUpdate::default();
        let first = pending.start().unwrap();
        assert!(pending.start().is_err());
        drop(first);
        assert!(pending.start().is_ok());
    }

    #[test]
    fn channels_resolve_to_separate_sources() {
        let stable = channel_info(RuntimeUpdateChannel::Stable);
        let test = channel_info(RuntimeUpdateChannel::Test);
        let disabled = channel_info(RuntimeUpdateChannel::Disabled);

        assert!(stable.can_check);
        assert!(test.can_check);
        assert!(!disabled.can_check);
        assert_eq!(stable.channel, "stable");
        assert_eq!(test.channel, "test");
        assert_ne!(stable.source, test.source);
        assert!(stable.source.unwrap().contains("releases/latest/download"));
        assert!(test
            .source
            .unwrap()
            .contains("releases/download/modus-test"));
        assert!(disabled.source.is_none());
    }

    #[test]
    fn startup_cadence_uses_runtime_local_timestamp() {
        let now = DateTime::parse_from_rfc3339("2026-06-01T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut state = AppUpdateState::default();

        assert!(startup_check_due(&state, now));

        state.last_startup_check_at = Some("2026-06-01T09:30:00Z".to_string());
        assert!(!startup_check_due(&state, now));

        state.last_startup_check_at = Some("2026-06-01T09:00:00Z".to_string());
        assert!(startup_check_due(&state, now));

        state.last_startup_check_at = Some("not-a-date".to_string());
        assert!(startup_check_due(&state, now));
    }

    #[test]
    fn a_successful_check_is_enough_for_a_day() {
        let now = Utc::now();
        let ago = |hours| Some((now - Duration::hours(hours)).to_rfc3339());
        let state = |startup, successful| AppUpdateState {
            last_startup_check_at: ago(startup),
            last_successful_check_at: ago(successful),
            ..AppUpdateState::default()
        };
        assert!(!startup_check_due(&state(23, 23), now));
        assert!(startup_check_due(&state(24, 24), now));
        assert!(!startup_check_due(&state(0, 30), now));
        assert!(startup_check_due(&state(1, 30), now));
    }

    #[test]
    fn turning_automatic_checks_off_leaves_manual_checks() {
        let state = AppUpdateState::default();
        let now = Utc::now();
        assert!(check_allowed(CheckReason::Startup, true, &state, now));
        assert!(!check_allowed(CheckReason::Startup, false, &state, now));
        assert!(check_allowed(CheckReason::Manual, false, &state, now));
    }

    #[test]
    fn view_state_retains_available_update_on_failure() {
        let state = AppUpdateState {
            available_update: Some(AppAvailableUpdate {
                candidate_id: String::new(),
                version: "0.2.0".to_string(),
                current_version: "0.1.0".to_string(),
                channel: "stable".to_string(),
                date: None,
                body: None,
            }),
            last_failure_summary: Some("network failed".to_string()),
            ..AppUpdateState::default()
        };

        let view = view_state_from_persisted("failed", &state, "0.1.0".to_string());

        assert_eq!(view.status, "failed");
        assert_eq!(view.available_update.unwrap().version, "0.2.0");
        assert_eq!(view.last_failure_summary.as_deref(), Some("network failed"));
    }

    #[test]
    fn installed_available_update_is_pruned_from_view_state() {
        let mut state = AppUpdateState {
            available_update: Some(AppAvailableUpdate {
                candidate_id: String::new(),
                version: "0.1.1-test.1".to_string(),
                current_version: "0.1.0".to_string(),
                channel: "test".to_string(),
                date: None,
                body: None,
            }),
            ..AppUpdateState::default()
        };

        assert!(prune_installed_available_update(&mut state, "0.1.1-test.1"));
        assert!(state.available_update.is_none());
    }

    #[test]
    fn installed_skipped_update_version_is_pruned_from_view_state() {
        let mut state = AppUpdateState {
            skipped_update_version: Some("0.1.1-test.1".to_string()),
            ..AppUpdateState::default()
        };

        assert!(prune_installed_available_update(&mut state, "0.1.1-test.1"));
        assert!(state.skipped_update_version.is_none());
    }

    #[test]
    fn newer_available_update_is_retained_in_view_state() {
        let mut state = AppUpdateState {
            available_update: Some(AppAvailableUpdate {
                candidate_id: String::new(),
                version: "0.1.2".to_string(),
                current_version: "0.1.1".to_string(),
                channel: "stable".to_string(),
                date: None,
                body: None,
            }),
            ..AppUpdateState::default()
        };

        assert!(!prune_installed_available_update(&mut state, "0.1.1"));
        assert_eq!(state.available_update.unwrap().version, "0.1.2");
    }

    #[test]
    fn skipped_update_matches_only_the_same_available_version() {
        let mut state = AppUpdateState {
            skipped_update_version: Some("0.1.2".to_string()),
            ..AppUpdateState::default()
        };
        let skipped = AppAvailableUpdate {
            candidate_id: String::new(),
            version: "0.1.2".to_string(),
            current_version: "0.1.1".to_string(),
            channel: "stable".to_string(),
            date: None,
            body: None,
        };
        let newer = AppAvailableUpdate {
            candidate_id: String::new(),
            version: "0.1.3".to_string(),
            current_version: "0.1.1".to_string(),
            channel: "stable".to_string(),
            date: None,
            body: None,
        };

        assert!(skipped_update_matches(&state, &skipped));
        assert!(!skipped_update_matches(&state, &newer));
        assert!(!prune_installed_available_update(&mut state, "0.1.1"));
        assert_eq!(state.skipped_update_version.as_deref(), Some("0.1.2"));
    }

    #[test]
    fn repeated_skip_status_stays_skipped_while_version_is_remembered() {
        let skipped = AppUpdateState {
            skipped_update_version: Some("0.1.2".to_string()),
            ..AppUpdateState::default()
        };
        let current = AppUpdateState::default();

        assert_eq!(skip_app_update_status(&skipped), "skipped");
        assert_eq!(skip_app_update_status(&current), "current");
    }
}
