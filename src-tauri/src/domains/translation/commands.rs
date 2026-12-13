// Purpose: Tauri command adapters for translation provider settings and Markdown translation.

use super::cache;
use super::online;
use super::provider::{
    normalize_config_input, normalize_provider, normalize_target_language, provider_state,
    translate_markdown_with_provider, validate_markdown, validate_provider_ready,
    TranslationProviderConfigInput, TranslationProviderState, TranslationResult,
};
use super::secrets;
use crate::platform::config as app_config;
use crate::platform::config::{
    FreeService, OnlineTranslation, TranslationMode, TranslationProviderConfig,
};
use crate::platform::logging::{self, LogCategory, LogEvent, LogLevel};
use futures_util::future::{select, Either};
use std::path::Path;
use std::sync::LazyLock;
use tokio::sync::watch;

// Dropping the pending requests stops further batches and retries when the user revokes consent.
static CHANGES: LazyLock<watch::Sender<()>> = LazyLock::new(|| watch::channel(()).0);

#[tauri::command]
pub fn get_translation_provider_config() -> TranslationProviderState {
    let config = app_config::load_config();
    provider_state(
        &config.translation_provider,
        secrets::translation_api_key_configured(),
    )
}

#[tauri::command]
pub fn set_translation_provider_config(
    config: TranslationProviderConfigInput,
) -> Result<TranslationProviderState, String> {
    let normalized = normalize_config_input(config)?;
    let updated = app_config::update_config(|app_config| {
        apply_choice(&mut app_config.translation_provider, normalized);
        Ok(())
    })?;
    CHANGES.send_replace(());
    Ok(provider_state(
        &updated.translation_provider,
        secrets::translation_api_key_configured(),
    ))
}

// An old settings view must not overwrite a newer saved AI profile when selecting a free mode.
fn apply_choice(saved: &mut TranslationProviderConfig, choice: TranslationProviderConfig) {
    saved.mode = choice.mode;
    saved.enabled = choice.enabled;
    match choice.mode {
        TranslationMode::Ai => {
            saved.provider = choice.provider;
            saved.base_url = choice.base_url;
            saved.model = choice.model;
        }
        TranslationMode::FreeOnline => saved.online = choice.online,
        TranslationMode::System => {}
    }
}

#[tauri::command]
pub fn set_translation_api_key(api_key: String) -> Result<TranslationProviderState, String> {
    secrets::save_translation_api_key(&api_key)?;
    Ok(get_translation_provider_config())
}

#[tauri::command]
pub fn clear_translation_api_key() -> Result<TranslationProviderState, String> {
    secrets::clear_translation_api_key()?;
    Ok(get_translation_provider_config())
}

#[tauri::command]
pub async fn translation_system_status() -> Result<&'static str, String> {
    super::system::status().await
}

#[tauri::command]
pub fn translation_online_status(
    online: OnlineTranslation,
) -> Result<Vec<online::ServiceStatus>, String> {
    online::statuses(&online)
}

#[tauri::command]
pub async fn check_online_translation_services(
    online: OnlineTranslation,
    service: Option<FreeService>,
) -> Result<Vec<online::ServiceStatus>, String> {
    let changes = CHANGES.subscribe();
    let config = selected_config(TranslationMode::FreeOnline)?;
    ensure_recipients(&config, Some(&online))?;
    until_changed(changes, online::check(&online, service)).await
}

fn ensure_recipients(
    config: &TranslationProviderConfig,
    expected: Option<&OnlineTranslation>,
) -> Result<(), String> {
    if config.mode == TranslationMode::FreeOnline && expected != Some(&config.online) {
        return Err("translation_mode_changed".into());
    }
    Ok(())
}

async fn until_changed<T>(
    mut changes: watch::Receiver<()>,
    work: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    match select(Box::pin(changes.changed()), Box::pin(work)).await {
        Either::Left(_) => Err("translation_mode_changed".into()),
        Either::Right((result, _)) => result,
    }
}

#[tauri::command]
pub async fn test_translation_provider(
    expected_mode: TranslationMode,
    on_stage: tauri::ipc::Channel<&'static str>,
) -> Result<TranslationResult, String> {
    let mut config = selected_config(expected_mode)?;
    if config.mode == TranslationMode::FreeOnline {
        return Err("online_invalid".into());
    }
    config.enabled = true;
    translate_uncached(
        config,
        secrets::load_translation_api_key,
        "Hello".into(),
        "zh-CN".into(),
        Some(on_stage),
    )
    .await
}

// A stale viewer must not silently send a local translation to a newly selected online service.
fn selected_config(expected_mode: TranslationMode) -> Result<TranslationProviderConfig, String> {
    check_mode(
        app_config::load_config().translation_provider,
        expected_mode,
    )
}

fn check_mode(
    config: TranslationProviderConfig,
    expected_mode: TranslationMode,
) -> Result<TranslationProviderConfig, String> {
    if config.mode != expected_mode {
        return Err("translation_mode_changed".into());
    }
    Ok(config)
}

#[tauri::command]
pub async fn translate_markdown(
    markdown: String,
    target_language: String,
    expected_mode: TranslationMode,
    expected_online: Option<OnlineTranslation>,
) -> Result<TranslationResult, String> {
    let changes = CHANGES.subscribe();
    let config = selected_config(expected_mode)?;
    ensure_recipients(&config, expected_online.as_ref())?;
    let cache_dir = cache::translation_cache_dir();
    let request = translate_markdown_with_cache_dir(
        config,
        secrets::load_translation_api_key,
        &cache_dir,
        markdown,
        target_language,
    );
    if expected_mode == TranslationMode::FreeOnline {
        until_changed(changes, request).await
    } else {
        request.await
    }
}

async fn translate_markdown_with_cache_dir<F>(
    config: TranslationProviderConfig,
    load_api_key: F,
    cache_dir: &Path,
    markdown: String,
    target_language: String,
) -> Result<TranslationResult, String>
where
    F: FnOnce() -> String,
{
    let provider_for_log = translation_provider_log_value(&config);
    let target_for_log = normalize_target_language(&target_language).ok();
    let result = translate_markdown_with_cache_dir_unlogged(
        config,
        load_api_key,
        cache_dir,
        markdown,
        target_language,
    )
    .await;

    match &result {
        Ok(result) => write_translation_request_log(
            &provider_for_log,
            Some(&result.target_language),
            "ok",
            None,
        ),
        Err(error) => write_translation_request_log(
            &provider_for_log,
            target_for_log.as_deref(),
            "failed",
            Some(translation_error_class(error)),
        ),
    }

    result
}

async fn translate_markdown_with_cache_dir_unlogged<F>(
    config: TranslationProviderConfig,
    load_api_key: F,
    cache_dir: &Path,
    markdown: String,
    target_language: String,
) -> Result<TranslationResult, String>
where
    F: FnOnce() -> String,
{
    validate_provider_ready(&config, "cache-key", true)?;
    validate_markdown(&markdown)?;
    let normalized_target = normalize_target_language(&target_language)?;
    let cache_key = cache::translation_cache_key(&config, &markdown, &normalized_target);
    if let Some(result) = cache::read_translation_cache(cache_dir, &cache_key) {
        return Ok(result);
    }

    let result =
        translate_uncached(config, load_api_key, markdown, normalized_target, None).await?;
    let _ = cache::write_translation_cache(cache_dir, &cache_key, &result);
    Ok(result)
}

async fn translate_uncached(
    config: TranslationProviderConfig,
    load_api_key: impl FnOnce() -> String,
    markdown: String,
    target_language: String,
    on_stage: Option<tauri::ipc::Channel<&'static str>>,
) -> Result<TranslationResult, String> {
    if config.mode == TranslationMode::Ai {
        return translate_markdown_with_provider(config, load_api_key(), markdown, target_language)
            .await;
    }
    let doc = super::markdown::Document::new(&markdown, &target_language);
    let texts = doc.texts();
    let translated = if texts.is_empty() {
        Vec::new()
    } else if config.mode == TranslationMode::System {
        super::system::translate(&texts, &target_language, on_stage).await?
    } else {
        online::translate(&texts, &target_language, &config.online).await?
    };
    Ok(TranslationResult {
        content: doc.restore(translated)?,
        target_language,
    })
}

fn write_translation_request_log(
    provider: &str,
    target_language: Option<&str>,
    result: &str,
    error_class: Option<&str>,
) {
    let _ = logging::write_log_event(translation_request_log_event(
        provider,
        target_language,
        result,
        error_class,
    ));
}

fn translation_request_log_event(
    provider: &str,
    target_language: Option<&str>,
    result: &str,
    error_class: Option<&str>,
) -> LogEvent {
    LogEvent {
        level: if result == "failed" {
            LogLevel::Warn
        } else {
            LogLevel::Info
        },
        category: LogCategory::Skills,
        action: "translation_translate_markdown".to_string(),
        result: Some(result.to_string()),
        message: None,
        tool_id: None,
        target_role: Some(provider.to_string()),
        target_path: target_language.map(|value| value.to_string()),
        error: error_class.map(|value| value.to_string()),
    }
}

fn translation_provider_log_value(config: &TranslationProviderConfig) -> String {
    match config.mode {
        TranslationMode::System => return "system".into(),
        TranslationMode::FreeOnline => return "free-online".into(),
        TranslationMode::Ai => {}
    }
    match normalize_provider(&config.provider).as_str() {
        "openai-compatible" => "openai-compatible".to_string(),
        "anthropic-messages" => "anthropic-messages".to_string(),
        _ => "unsupported".to_string(),
    }
}

fn translation_error_class(error: &str) -> &'static str {
    if error.starts_with("system_") {
        "system_translation_failed"
    } else if error == "online_unavailable" {
        "online_unavailable"
    } else if error.contains("disabled") {
        "provider_disabled"
    } else if error.contains("unsupported translation provider") {
        "unsupported_provider"
    } else if error.contains("base URL") {
        "invalid_base_url"
    } else if error.contains("model is not configured") {
        "missing_model"
    } else if error.contains("API key") {
        "missing_api_key"
    } else if error.contains("markdown content") {
        "invalid_markdown"
    } else if error.contains("unsupported target language") {
        "unsupported_target_language"
    } else if error.contains("provider request failed") {
        "provider_request_failed"
    } else if error.contains("returned HTTP") {
        "provider_http_status"
    } else if error.contains("unreadable response") {
        "provider_unreadable_response"
    } else if error.contains("empty content") {
        "provider_empty_response"
    } else {
        "unknown"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> TranslationProviderConfig {
        TranslationProviderConfig {
            enabled: true,
            mode: TranslationMode::Ai,
            online: Default::default(),
            provider: "openai-compatible".to_string(),
            base_url: "https://example.test/v1".to_string(),
            model: "model-a".to_string(),
        }
    }

    #[test]
    fn translate_markdown_uses_cache_before_loading_api_key() {
        let dir = tempfile::tempdir().unwrap();
        let markdown = "# Title".to_string();
        let target_language = "zh-CN".to_string();
        let key = cache::translation_cache_key(&config(), &markdown, &target_language);
        let cached = TranslationResult {
            content: "# 标题".to_string(),
            target_language: target_language.clone(),
        };
        cache::write_translation_cache(dir.path(), &key, &cached).unwrap();

        let result = tauri::async_runtime::block_on(translate_markdown_with_cache_dir(
            config(),
            || panic!("API key should not be loaded on cache hit"),
            dir.path(),
            markdown,
            target_language,
        ))
        .unwrap();

        assert_eq!(result, cached);
    }

    #[test]
    fn translate_markdown_cache_miss_requires_api_key() {
        let dir = tempfile::tempdir().unwrap();

        let result = tauri::async_runtime::block_on(translate_markdown_with_cache_dir(
            config(),
            || "".to_string(),
            dir.path(),
            "# Title".to_string(),
            "zh-CN".to_string(),
        ));

        assert_eq!(
            result.err(),
            Some("translation API key is not configured".to_string())
        );
    }

    #[test]
    fn translation_request_log_event_contains_metadata_only() {
        let event = translation_request_log_event(
            "openai-compatible",
            Some("zh-CN"),
            "failed",
            Some("provider_http_status"),
        );

        assert_eq!(event.category, LogCategory::Skills);
        assert_eq!(event.level, LogLevel::Warn);
        assert_eq!(event.action, "translation_translate_markdown");
        assert_eq!(event.result.as_deref(), Some("failed"));
        assert_eq!(event.target_role.as_deref(), Some("openai-compatible"));
        assert_eq!(event.target_path.as_deref(), Some("zh-CN"));
        assert_eq!(event.error.as_deref(), Some("provider_http_status"));
        assert!(event.message.is_none());
        assert!(event.tool_id.is_none());
    }

    #[test]
    fn translation_error_class_does_not_expose_raw_error() {
        assert_eq!(
            translation_error_class("translation provider returned HTTP 404"),
            "provider_http_status"
        );
        assert_eq!(
            translation_error_class("translation API key is not configured"),
            "missing_api_key"
        );
        assert_eq!(
            translation_error_class("translation provider returned unreadable secret payload"),
            "unknown"
        );
    }

    #[test]
    fn system_default_and_existing_preferences_round_trip() {
        let fresh = app_config::default_config().translation_provider;
        assert!(fresh.enabled);
        assert_eq!(fresh.mode, TranslationMode::System);
        assert_eq!(fresh.online.strategy, app_config::OnlineStrategy::Smart);
        assert_eq!(fresh.online.services, FreeService::ALL);
        let missing: app_config::AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(fresh, missing.translation_provider);
        let old: TranslationProviderConfig = serde_json::from_str(
            r#"{"enabled":false,"provider":"anthropic-messages","baseUrl":"https://example.test","model":"saved"}"#,
        ).unwrap();
        assert!(!old.enabled);
        assert_eq!(old.mode, TranslationMode::Ai);
        assert_eq!(old.online, OnlineTranslation::previous());
        let legacy: TranslationProviderConfig =
            serde_json::from_str(r#"{"mode":"free-online","enabled":true}"#).unwrap();
        assert_eq!(legacy.online.strategy, app_config::OnlineStrategy::Priority);
        assert_eq!(
            legacy.online.services,
            [FreeService::Google, FreeService::MyMemory]
        );
        let mut changed = old.clone();
        changed.mode = TranslationMode::FreeOnline;
        let value = serde_json::to_value(&changed).unwrap();
        assert_eq!(value["mode"], "free-online");
        let mut restored: TranslationProviderConfig = serde_json::from_value(value).unwrap();
        restored.mode = TranslationMode::Ai;
        assert_eq!(old, restored);
        assert!(check_mode(changed, TranslationMode::System).is_err());
    }

    #[test]
    fn broken_recipient_settings_fail_closed_without_resetting_the_profile() {
        let saved: TranslationProviderConfig = serde_json::from_str(
            r#"{"mode":"free-online","enabled":false,"model":"retained","online":{"services":null}}"#,
        ).unwrap();
        assert_eq!(saved.model, "retained");
        assert!(!saved.enabled);
        assert!(online::validate(&saved.online).is_err());
    }

    #[test]
    fn stale_or_unspecified_recipients_are_rejected_and_inactive_choices_are_preserved() {
        let mut saved = TranslationProviderConfig {
            mode: TranslationMode::FreeOnline,
            online: OnlineTranslation::previous(),
            ..Default::default()
        };
        assert!(ensure_recipients(&saved, None).is_err());
        assert!(ensure_recipients(&saved, Some(&OnlineTranslation::default())).is_err());
        let mut reordered = saved.online.clone();
        reordered.services.reverse();
        assert!(ensure_recipients(&saved, Some(&reordered)).is_err());
        assert!(ensure_recipients(&saved, Some(&saved.online)).is_ok());
        apply_choice(&mut saved, config());
        assert_eq!(saved.online, OnlineTranslation::previous());
        apply_choice(&mut saved, TranslationProviderConfig::default());
        assert_eq!(saved.online, OnlineTranslation::previous());
    }

    #[test]
    fn saving_a_change_cancels_waiting_online_work() {
        tauri::async_runtime::block_on(async {
            let (sender, receiver) = watch::channel(());
            let request = until_changed(receiver, std::future::pending::<Result<(), String>>());
            sender.send_replace(());
            assert_eq!(request.await.unwrap_err(), "translation_mode_changed");
        });
    }

    #[test]
    fn free_selection_preserves_the_ai_profile() {
        let mut saved = config();
        let old = saved.clone();
        apply_choice(
            &mut saved,
            TranslationProviderConfig {
                mode: TranslationMode::FreeOnline,
                enabled: false,
                ..Default::default()
            },
        );
        assert_eq!(saved.mode, TranslationMode::FreeOnline);
        assert!(!saved.enabled);
        assert_eq!(saved.base_url, old.base_url);
        assert_eq!(saved.model, old.model);
        assert_eq!(saved.provider, old.provider);
    }

    #[test]
    fn free_modes_skip_ai_credentials_and_honor_opt_out_even_on_cache_hits() {
        let dir = tempfile::tempdir().unwrap();
        for mode in [TranslationMode::System, TranslationMode::FreeOnline] {
            let mut config = TranslationProviderConfig {
                mode,
                ..Default::default()
            };
            let run = |cfg| {
                tauri::async_runtime::block_on(translate_markdown_with_cache_dir(
                    cfg,
                    || panic!("free mode must not load AI credentials"),
                    dir.path(),
                    "`code`".into(),
                    "zh-CN".into(),
                ))
            };
            assert_eq!(run(config.clone()).unwrap().content, "`code`");
            config.enabled = false;
            assert!(run(config).unwrap_err().contains("disabled"));
        }
    }

    #[test]
    #[ignore = "uses public translation services with fixed, non-sensitive text only"]
    fn online_document_smoke() {
        let config = TranslationProviderConfig {
            mode: TranslationMode::FreeOnline,
            ..Default::default()
        };
        let result = tauri::async_runtime::block_on(translate_uncached(
            config,
            || panic!("free mode must not load AI credentials"),
            "# Hello world

Read the guide before you start.

`example`"
                .into(),
            "zh-CN".into(),
            None,
        ))
        .unwrap();
        assert!(result.content.starts_with("# "));
        assert!(result.content.ends_with("`example`"));
        assert!(result.content.chars().any(|c| ('一'..='鿿').contains(&c)));
    }
}
