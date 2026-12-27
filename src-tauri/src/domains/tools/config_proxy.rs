// Purpose: Own registered ordinary tool configuration file listing, reading, and safe saves.

use crate::adapters::skills::ConfigEntry;
use crate::adapters::{
    capability_declared_source_path,
    capability_projections::{
        project_capabilities, ToolCapabilityAction, ToolCapabilityExclusionReason,
        ToolCapabilityModule, ToolCapabilityProjection, ToolCapabilitySourceRole,
    },
    ToolAdapter, ToolCapability, ToolCapabilityAccess, ToolCapabilityFormat, ToolRegistry,
};
use crate::platform::config as app_config;
use crate::platform::config_writeback::{Snapshot, STALE_EDIT};
use crate::platform::tool_capabilities::effective_capabilities;
use crate::platform::tool_capabilities::parse_json_value_for_format;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConfigFileDescriptor {
    pub id: String,
    pub label: String,
    pub path: String,
    pub format: ToolCapabilityFormat,
    pub access: ToolCapabilityAccess,
    pub editable: bool,
    pub exists: bool,
    pub size_bytes: Option<u64>,
    pub modified_unix: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConfigFileContent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub id: String,
    pub label: String,
    pub path: String,
    pub format: ToolCapabilityFormat,
    pub editable: bool,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConfigFileSaveResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub backup_path: String,
    pub size_bytes: u64,
    pub modified_unix: Option<u64>,
}

fn is_supported_config_file_format(format: &ToolCapabilityFormat) -> bool {
    matches!(
        format,
        ToolCapabilityFormat::Json
            | ToolCapabilityFormat::Jsonc
            | ToolCapabilityFormat::Toml
            | ToolCapabilityFormat::Yaml
    )
}

fn metadata_for_path(path: &Path) -> (bool, Option<u64>, Option<u64>) {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let modified_unix = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs());
            (true, Some(metadata.len()), modified_unix)
        }
        Ok(_) => (true, None, None),
        Err(_) => (false, None, None),
    }
}

fn ordinary_config_projections_for_capabilities(
    tool_id: &str,
    capabilities: &[ToolCapability],
) -> Vec<ToolCapabilityProjection> {
    project_capabilities(tool_id, ToolCapabilityModule::OrdinaryConfig, capabilities)
        .into_iter()
        .filter(|projection| {
            matches!(
                projection.source_role,
                ToolCapabilitySourceRole::OrdinaryConfigFile
                    | ToolCapabilitySourceRole::OrdinaryConfigNonActionableEvidence
            ) && capability_declared_source_path(&projection.evidence).is_some()
                && projection.exclusion_reason != Some(ToolCapabilityExclusionReason::ProjectScoped)
                && projection.exclusion_reason != Some(ToolCapabilityExclusionReason::OutOfScope)
        })
        .collect()
}

fn ordinary_config_projections_for_config(
    adapter: &dyn ToolAdapter,
    config: &app_config::AppConfig,
) -> Vec<ToolCapabilityProjection> {
    let capabilities = effective_capabilities::resolve_effective_capabilities(
        adapter.id(),
        &adapter.capabilities(),
        config,
    );
    ordinary_config_projections_for_capabilities(adapter.id(), &capabilities)
}

fn ordinary_config_projections_for_tool_config(
    registry: &ToolRegistry,
    tool_id: &str,
    config: &app_config::AppConfig,
) -> Result<Vec<ToolCapabilityProjection>, String> {
    crate::platform::tool_catalog::availability::require_tool(tool_id)?;
    if let Some(adapter) = registry.get_adapter(tool_id) {
        return Ok(ordinary_config_projections_for_config(adapter, config));
    }
    let canonical = crate::platform::tool_catalog::normalization::canonical_tool_id(tool_id);
    let tool = registry
        .detect_all_for_config(config)
        .into_iter()
        .find(|tool| tool.id == canonical && tool.detected)
        .ok_or_else(|| format!("Tool not found: {}", tool_id))?;
    Ok(ordinary_config_projections_for_capabilities(
        &tool.id,
        &tool.capabilities,
    ))
}

fn descriptor_from_projection(
    projection: &ToolCapabilityProjection,
) -> Option<ConfigFileDescriptor> {
    let capability = &projection.evidence;
    let path = capability_declared_source_path(capability)?;
    let (exists, size_bytes, modified_unix) = metadata_for_path(&path);
    let is_file = path.is_file();
    let supported_format = is_supported_config_file_format(&capability.format);
    Some(ConfigFileDescriptor {
        id: capability.id.clone(),
        label: capability.label.clone(),
        path: path.to_string_lossy().to_string(),
        format: capability.format.clone(),
        access: capability.access.clone(),
        editable: projection.allows(&ToolCapabilityAction::Save)
            && exists
            && is_file
            && supported_format,
        exists,
        size_bytes,
        modified_unix,
    })
}

pub(crate) fn list_config_files_domain(
    registry: &ToolRegistry,
    tool_id: String,
) -> Vec<ConfigFileDescriptor> {
    let config = app_config::load_config();
    list_config_files_for_config_domain(registry, tool_id, &config)
}

pub(crate) fn list_config_files_for_config_domain(
    registry: &ToolRegistry,
    tool_id: String,
    config: &app_config::AppConfig,
) -> Vec<ConfigFileDescriptor> {
    let Ok(projections) = ordinary_config_projections_for_tool_config(registry, &tool_id, config)
    else {
        return vec![];
    };
    let mut files: Vec<_> = projections
        .iter()
        .filter_map(descriptor_from_projection)
        .collect();
    // Keep declaration order when showing multiple existing client files.
    let canonical = crate::platform::tool_catalog::normalization::canonical_tool_id(&tool_id);
    if matches!(
        canonical.as_str(),
        "opencode"
            | "trae"
            | "trae-cn"
            | "cursor"
            | "kiro"
            | "qoder"
            | "qoder-cn"
            | "codebuddy"
            | "antigravity-2"
            | "deepseek-harness"
    ) && files.iter().any(|item| item.exists)
    {
        files.retain(|item| item.exists);
        return files;
    }
    files.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
    files
}

/// Comments pass here even in plain JSON files, because some agents accept them.
pub(crate) fn is_unreadable_config_file(file: &ConfigFileDescriptor) -> bool {
    let path = Path::new(&file.path);
    if !path.is_file() {
        return false;
    }
    let Ok(content) = fs::read_to_string(path) else {
        return true;
    };
    let format = match file.format {
        ToolCapabilityFormat::Json => ToolCapabilityFormat::Jsonc,
        ref other => other.clone(),
    };
    !content.trim().is_empty()
        && is_supported_config_file_format(&format)
        && validate_config_file_content(&format, &content).is_err()
}

fn registered_config_capability(
    registry: &ToolRegistry,
    tool_id: &str,
    file_id: &str,
) -> Result<(ToolCapability, ToolCapabilityProjection, PathBuf), String> {
    let config = app_config::load_config();
    registered_config_capability_for_config(registry, tool_id, file_id, &config)
}

fn registered_config_capability_for_config(
    registry: &ToolRegistry,
    tool_id: &str,
    file_id: &str,
    config: &app_config::AppConfig,
) -> Result<(ToolCapability, ToolCapabilityProjection, PathBuf), String> {
    let projections = ordinary_config_projections_for_tool_config(registry, tool_id, config)?;
    let projection = projections
        .into_iter()
        .find(|projection| projection.evidence.id == file_id)
        .ok_or("Config file is not registered for this tool")?;
    let capability = projection.evidence.clone();
    let path = capability_declared_source_path(&capability)
        .ok_or("Config file registration has no concrete path")?;
    Ok((capability, projection, path))
}

fn config_snapshot(tool_id: &str, capability: &ToolCapability, path: &Path) -> Result<Snapshot, String> {
    // A file the user chose may be a link, as with every other agent.
    let chosen = capability.source_confidence
        == crate::adapters::ToolCapabilitySourceConfidence::UserConfigured;
    if !chosen
        && (matches!(tool_id, "deepseek-harness" | "antigravity-2")
            || matches!(
                capability.id.as_str(),
                "trae-cli-config" | "opencode-cli" | "opencode-tui" | "opencode-tui-jsonc"
            ))
    {
        Snapshot::open_direct(path)
    } else {
        Snapshot::open_registered(path)
    }
}

pub(crate) fn read_config_file_domain(
    registry: &ToolRegistry,
    tool_id: String,
    file_id: String,
) -> Result<ConfigFileContent, String> {
    let (capability, projection, path) =
        registered_config_capability(registry, &tool_id, &file_id)?;
    if !projection.allows(&ToolCapabilityAction::View) {
        return Err("Config file is not readable for this tool capability".to_string());
    }
    if !path.exists() {
        return Err("Config file is missing".to_string());
    }
    if path.is_dir() {
        return Err("Config file registration points to a directory".to_string());
    }
    let canonical = crate::platform::tool_catalog::normalization::canonical_tool_id(&tool_id);
    let snapshot = config_snapshot(&canonical, &capability, &path)?;
    let revision = Some(snapshot.revision(None, &snapshot.content));
    let content = snapshot.content;
    let editable = projection.allows(&ToolCapabilityAction::Save)
        && path.is_file()
        && is_supported_config_file_format(&capability.format);
    Ok(ConfigFileContent {
        revision,
        id: capability.id,
        label: capability.label,
        path: path.to_string_lossy().to_string(),
        format: capability.format,
        editable,
        content,
    })
}

fn validate_config_file_content(
    format: &ToolCapabilityFormat,
    content: &str,
) -> Result<(), String> {
    match format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => {
            parse_json_value_for_format(format, content).map(|_| ())
        }
        ToolCapabilityFormat::Toml => content
            .parse::<toml::Value>()
            .map(|_| ())
            .map_err(|_| "Invalid TOML: configuration could not be parsed".to_string()),
        ToolCapabilityFormat::Yaml => serde_yaml::from_str::<serde_yaml::Value>(content)
            .map(|_| ())
            .map_err(|e| format!("Invalid YAML: {}", e)),
        ToolCapabilityFormat::Markdown
        | ToolCapabilityFormat::InstructionsMarkdown
        | ToolCapabilityFormat::Mdc
        | ToolCapabilityFormat::Directory
        | ToolCapabilityFormat::SkillDirectory
        | ToolCapabilityFormat::Unknown => {
            Err("Unsupported configuration file format for saving".to_string())
        }
    }
}

fn sanitize_backup_segment(value: &str) -> String {
    let sanitized: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.is_empty() {
        "config".to_string()
    } else {
        sanitized
    }
}

fn config_backup_dir(tool_id: &str, file_id: &str) -> PathBuf {
    crate::platform::env::backups_dir()
        .join("tool-config")
        .join(sanitize_backup_segment(tool_id))
        .join(sanitize_backup_segment(file_id))
}

pub(crate) fn save_config_file_domain(
    registry: &ToolRegistry,
    tool_id: String,
    file_id: String,
    content: String,
    expected_revision: Option<String>,
    config: &app_config::AppConfig,
) -> Result<ConfigFileSaveResult, String> {
    let tool_id = super::canonical_active_tool_id(registry, config, &tool_id)?;
    let (capability, projection, path) =
        registered_config_capability_for_config(registry, &tool_id, &file_id, config)?;
    if !path.exists() {
        return Err(
            "Config file is missing; creation is not supported in this version".to_string(),
        );
    }
    if path.is_dir() {
        return Err("Config file registration points to a directory".to_string());
    }
    if !is_supported_config_file_format(&capability.format) {
        return Err("Config file format is not supported for saving".to_string());
    }
    if !projection.allows(&ToolCapabilityAction::Save) {
        return Err("Config file is not writable for this tool capability".to_string());
    }
    if tool_id == "deepseek-harness" {
        crate::platform::tool_capabilities::mcp_sources::cordis::validate_patch(&content)?;
    } else if capability.id == "trae-cli-config" {
        crate::platform::tool_capabilities::mcp_sources::validate_trae_config(&content)?;
    } else if tool_id == "openclaw" {
        crate::adapters::openclaw::parse_config(&content)?;
    } else if tool_id == "pi-agent" {
        if !serde_json::from_str::<serde_json::Value>(&content).is_ok_and(|v| v.is_object()) {
            return Err("Pi settings must be a JSON object".into());
        }
    } else if matches!(
        tool_id.as_str(),
        "cursor" | "kiro" | "qoder" | "qoder-cn" | "codebuddy" | "antigravity-2" | "opencode" | "zcode"
    ) && matches!(
        capability.format,
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc
    ) {
        if !parse_json_value_for_format(&capability.format, &content)?.is_object() {
            return Err("Settings must be a JSON object".into());
        }
    } else {
        validate_config_file_content(&capability.format, &content)?;
    }
    let snapshot = config_snapshot(&tool_id, &capability, &path)?;
    if snapshot.revision(None, &snapshot.content) != expected_revision.ok_or(STALE_EDIT)? {
        return Err(STALE_EDIT.into());
    }
    let backup_path = snapshot.commit(&path, &config_backup_dir(&tool_id, &file_id), &content)?;
    let revision = Some(snapshot.revision(None, &content));
    let (_, size_bytes, modified_unix) = metadata_for_path(&path);
    Ok(ConfigFileSaveResult {
        revision,
        backup_path: backup_path.to_string_lossy().to_string(),
        size_bytes: size_bytes.unwrap_or(0),
        modified_unix,
    })
}

pub(crate) fn list_configs_domain(registry: &ToolRegistry, tool_id: String) -> Vec<ConfigEntry> {
    let _ = registry;
    let _ = tool_id;
    vec![]
}

pub(crate) fn update_config_domain(
    registry: &ToolRegistry,
    tool_id: String,
    key: String,
    value: String,
) -> Result<(), String> {
    let _ = registry;
    let _ = tool_id;
    let _ = key;
    let _ = value;
    Err("Config key editing has been replaced by registered file editing".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{
        RuleSource, ToolCapabilityKind, ToolCapabilityScope, ToolCapabilitySourceConfidence,
        ToolSourceDiagnosticState,
    };

    struct ConfigTestAdapter {
        access: ToolCapabilityAccess,
        format: ToolCapabilityFormat,
        source_path: PathBuf,
    }

    impl ConfigTestAdapter {
        fn new(access: ToolCapabilityAccess) -> Self {
            Self {
                access,
                format: ToolCapabilityFormat::Json,
                source_path: PathBuf::from("/settings.json"),
            }
        }

        fn with_path(access: ToolCapabilityAccess, source_path: PathBuf) -> Self {
            Self {
                access,
                format: ToolCapabilityFormat::Json,
                source_path,
            }
        }

        fn with_path_and_format(
            access: ToolCapabilityAccess,
            source_path: PathBuf,
            format: ToolCapabilityFormat,
        ) -> Self {
            Self {
                access,
                format,
                source_path,
            }
        }
    }

    impl ToolAdapter for ConfigTestAdapter {
        fn id(&self) -> &str {
            "config-test"
        }
        fn name(&self) -> &str {
            "Config Test"
        }
        fn icon(&self) -> &str {
            "C"
        }
        fn config_dir(&self) -> PathBuf {
            PathBuf::new()
        }
        fn detect(&self) -> bool {
            true
        }
        fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
            Ok(vec![])
        }
        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![
                ToolCapability {
                    id: "settings".to_string(),
                    kind: ToolCapabilityKind::OrdinaryConfig,
                    scope: ToolCapabilityScope::Global,
                    access: self.access.clone(),
                    format: self.format.clone(),
                    source_path: self.source_path.to_string_lossy().to_string(),
                    label: "Settings".to_string(),
                    diagnostics: vec![ToolSourceDiagnosticState::Loaded],
                    source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
                    notes: String::new(),
                    source_kind: crate::adapters::ToolCapabilitySourceKind::FeatureSource,
                    primary_config_dir: None,
                    supporting_sources: vec![],
                    action_evidence: vec![],
                },
                ToolCapability {
                    id: "rules".to_string(),
                    kind: ToolCapabilityKind::Rule,
                    scope: ToolCapabilityScope::Global,
                    access: ToolCapabilityAccess::Writable,
                    format: ToolCapabilityFormat::Markdown,
                    source_path: "/RULES.md".to_string(),
                    label: "Rules".to_string(),
                    diagnostics: vec![ToolSourceDiagnosticState::Loaded],
                    source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
                    notes: String::new(),
                    source_kind: crate::adapters::ToolCapabilitySourceKind::FeatureSource,
                    primary_config_dir: None,
                    supporting_sources: vec![],
                    action_evidence: vec![],
                },
                ToolCapability {
                    id: "mcp".to_string(),
                    kind: ToolCapabilityKind::Mcp,
                    scope: ToolCapabilityScope::Global,
                    access: ToolCapabilityAccess::ReadOnly,
                    format: ToolCapabilityFormat::Json,
                    source_path: "/mcp.json".to_string(),
                    label: "MCP".to_string(),
                    diagnostics: vec![ToolSourceDiagnosticState::Loaded],
                    source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
                    notes: String::new(),
                    source_kind: crate::adapters::ToolCapabilitySourceKind::FeatureSource,
                    primary_config_dir: None,
                    supporting_sources: vec![],
                    action_evidence: vec![],
                },
            ]
        }
    }

    fn opened(path: &Path) -> Option<String> {
        let snapshot = Snapshot::open_registered(path).unwrap();
        Some(snapshot.revision(None, &snapshot.content))
    }

    fn test_registry(adapter: ConfigTestAdapter) -> ToolRegistry {
        ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)])
    }

    #[test]
    fn pi_agent_saves_only_existing_settings_and_rejects_stale_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".pi/agent");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        let registry =
            ToolRegistry::for_config_test(crate::adapters::pi_agent::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        let save = |body: &str, revision| {
            save_config_file_domain(
                &registry,
                "pi".into(),
                "ordinary-settings".into(),
                body.into(),
                revision,
                &config,
            )
        };
        assert!(save("{}", None).is_err());
        assert!(!path.exists());
        let original = r#"{"steeringMode":"one-at-a-time","packages":[],"theme":"dark"}"#;
        let next = original.replace("one-at-a-time", "all");
        fs::write(&path, original).unwrap();
        fs::write(dir.join("mcp.json"), "{}").unwrap();
        let files = list_config_files_for_config_domain(&registry, "pi-agent".into(), &config);
        assert_eq!(files.len(), 1);
        assert!(files[0].editable);
        assert_eq!(files[0].path, path.to_string_lossy());
        let opened =
            read_config_file_domain(&registry, "pi_agent".into(), files[0].id.clone()).unwrap();
        assert!(opened.revision.is_some() && opened.editable);
        for invalid in ["{", "[]", "null", r#"{"a":1,}"#] {
            assert!(save(invalid, opened.revision.clone()).is_err());
        }
        assert_eq!(save(&next, None).unwrap_err(), STALE_EDIT);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let saved = save(&next, opened.revision.clone()).unwrap();
        assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), original);
        assert_eq!(fs::read_to_string(&path).unwrap(), next);
        assert_eq!(save(original, opened.revision).unwrap_err(), STALE_EDIT);
        let restored = save(original, saved.revision).unwrap();
        assert_eq!(fs::read_to_string(restored.backup_path).unwrap(), next);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert_eq!(fs::read_to_string(dir.join("mcp.json")).unwrap(), "{}");
    }

    #[test]
    fn ide_settings_keep_jsonc_and_do_not_overwrite_cli_or_stale_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        for (app, adapter, cli_path) in [
            (
                "Antigravity IDE",
                crate::adapters::antigravity_2::create(home),
                ".gemini/antigravity-cli/settings.json",
            ),
            (
                "Qoder",
                crate::adapters::qoder::create(home),
                ".qoder/settings.json",
            ),
            (
                "QoderCN",
                crate::adapters::qoder_cn::create(home),
                ".qoder-cn/settings.json",
            ),
            (
                "CodeBuddy",
                crate::adapters::codebuddy::create(home),
                ".codebuddy/settings.json",
            ),
            (
                "Cursor",
                crate::adapters::cursor::create(home),
                ".cursor/cli-config.json",
            ),
            (
                "Kiro",
                crate::adapters::kiro::create(home),
                ".kiro/settings/cli.json",
            ),
        ] {
            let id = adapter.id().to_owned();
            let registry = ToolRegistry::for_config_test(adapter, true);
            let config = app_config::AppConfig::default();
            let path = home
                .join("Library/Application Support")
                .join(app)
                .join("User/settings.json");
            let cli = home.join(cli_path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::create_dir_all(cli.parent().unwrap()).unwrap();
            let original = "{\n // keep\n \"editor.tabSize\": 3, \"editor.fontSize\": 21,\n}\n";
            fs::write(&path, original).unwrap();
            fs::write(&cli, "{}").unwrap();
            let files = list_config_files_for_config_domain(&registry, id.clone(), &config);
            assert_eq!(files.len(), 2);
            if id == "cursor" {
                for alias in ["grok", "grok-build"] {
                    assert_eq!(list_config_files_for_config_domain(&registry, alias.into(), &config).len(), 2);
                }
            }
            let opened =
                read_config_file_domain(&registry, id.clone(), "ide-settings".into()).unwrap();
            assert_eq!(opened.content, original);
            let save = |content: &str, revision| {
                save_config_file_domain(
                    &registry,
                    id.clone(),
                    "ide-settings".into(),
                    content.into(),
                    revision,
                    &config,
                )
            };
            assert!(save("[]", opened.revision.clone()).is_err());
            let next = original.replace("21", "29").replace(": 3,", ": 6,");
            let saved = save(&next, opened.revision.clone()).unwrap();
            assert_eq!(fs::read_to_string(&saved.backup_path).unwrap(), original);
            assert_eq!(fs::read_to_string(&path).unwrap(), next);
            assert_eq!(save(original, opened.revision).unwrap_err(), STALE_EDIT);
            save(original, saved.revision).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            assert_eq!(fs::read_to_string(cli).unwrap(), "{}");
        }
    }

    #[test]
    fn openclaw_saves_json5_settings_and_rejects_broken_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(".openclaw/openclaw.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = "{\n  // keep me\n  agents: { defaults: { workspace: '~/.openclaw/workspace' } },\n}\n";
        fs::write(&path, original).unwrap();
        let registry = ToolRegistry::for_config_test(
            Box::new(crate::adapters::openclaw::OpenClawAdapter::new(tmp.path().into())),
            true,
        );
        let config = app_config::AppConfig::default();
        let opened =
            read_config_file_domain(&registry, "openclaw".into(), "ordinary-config".into()).unwrap();
        assert!(opened.editable);
        let save = |content: &str| {
            save_config_file_domain(
                &registry,
                "openclaw".into(),
                "ordinary-config".into(),
                content.into(),
                opened.revision.clone(),
                &config,
            )
        };
        for invalid in ["", "{", "[]", "null", "{ a: 1 b: 2 }"] {
            assert!(save(invalid).is_err(), "{invalid}");
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        let next = original.replace("keep me", "edited");
        let saved = save(&next).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), next);
        assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), original);
    }

    #[test]
    fn antigravity_cli_uses_strict_json_and_guards_the_registered_file() {
        let tmp = tempfile::tempdir().unwrap();
        let registry = ToolRegistry::for_config_test(crate::adapters::antigravity_2::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        let tool = "antigravity-2";
        let id = "cli-settings";
        let path = tmp.path().join(".gemini/antigravity-cli/settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = r#"{"altScreenMode":"always"}"#;
        fs::write(&path, original).unwrap();
        let opened = read_config_file_domain(&registry, tool.into(), id.into()).unwrap();
        let save = |content: &str, revision| {
            save_config_file_domain(&registry, tool.into(), id.into(), content.into(), revision, &config)
        };
        for invalid in ["[]", "{// invalid\n}", "{\"test\":1,}"] {
            assert!(save(invalid, opened.revision.clone()).is_err());
        }
        let updated = original.replace("always", "never");
        let result = save(&updated, opened.revision.clone()).unwrap();
        assert_eq!(fs::read_to_string(result.backup_path).unwrap(), original);
        assert_eq!(save(original, opened.revision).unwrap_err(), STALE_EDIT);
        save(original, result.revision.clone()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        #[cfg(unix)]
        {
            let outside = tmp.path().join("other.json");
            fs::rename(&path, &outside).unwrap();
            std::os::unix::fs::symlink(&outside, &path).unwrap();
            assert!(list_config_files_for_config_domain(&registry, tool.into(), &config)
                .iter().all(|item| item.id != id));
            assert!(read_config_file_domain(&registry, tool.into(), id.into()).is_err());
            assert!(save(&updated, result.revision).is_err());
            assert_eq!(fs::read_to_string(&outside).unwrap(), original);
        }
    }

    #[test]
    fn one_antigravity_settings_file_moves_without_the_other_and_is_backed_up() {
        let tmp = tempfile::tempdir().unwrap();
        let registry = ToolRegistry::for_config_test(crate::adapters::antigravity_2::create(tmp.path()), true);
        let tool = "antigravity-2";
        let own = tmp.path().join(".gemini/antigravity-cli/settings.json");
        fs::create_dir_all(own.parent().unwrap()).unwrap();
        fs::write(&own, "{}").unwrap();
        let ide = registry.get_adapter(tool).unwrap().capabilities().into_iter()
            .find(|cap| cap.id == "ide-settings").unwrap().source_path;
        fs::create_dir_all(Path::new(&ide).parent().unwrap()).unwrap();
        fs::write(&ide, "{}").unwrap();
        let path = tmp.path().join("chosen.json");
        fs::write(&path, r#"{"a":1}"#).unwrap();
        let mut config = app_config::AppConfig::default();
        let listed = |config: &app_config::AppConfig| {
            list_config_files_for_config_domain(&registry, tool.into(), config)
        };
        let defaults = listed(&config);
        assert_eq!(defaults.len(), 2);
        config.tool_capability_overrides.entry(tool.into()).or_default().custom_files
            .insert(own.to_string_lossy().into_owned(), path.to_string_lossy().into_owned());
        let files = listed(&config);
        assert_eq!(files.len(), 2);
        let file = files.iter().find(|file| file.path == path.to_string_lossy()).unwrap();
        let other = |files: &[ConfigFileDescriptor]| {
            files.iter().find(|other| other.id != file.id).unwrap().clone()
        };
        assert_eq!(other(&files), other(&defaults));
        let revision = Snapshot::open_registered(&path).map(|s| s.revision(None, &s.content)).ok();
        let save = |body: &str| save_config_file_domain(
            &registry, tool.into(), file.id.clone(), body.into(), revision.clone(), &config,
        );
        let saved = save(r#"{"a":2}"#).unwrap();
        assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), r#"{"a":1}"#);
        assert_eq!(save(r#"{"a":3}"#).unwrap_err(), STALE_EDIT);
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"a":2}"#);
        assert_eq!(fs::read_to_string(&own).unwrap(), "{}");
    }

    #[test]
    fn pi_agent_custom_settings_require_an_object() {
        let tmp = tempfile::tempdir().unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::pi_agent::create(tmp.path()), true);
        let path = tmp.path().join("selected.json");
        fs::write(&path, "{}").unwrap();
        let mut config = app_config::AppConfig::default();
        config
            .tool_capability_overrides
            .entry("pi-agent".into())
            .or_default()
            .custom_files.insert(
                tmp.path().join(".pi/agent/settings.json").to_string_lossy().into_owned(),
                path.to_string_lossy().into_owned(),
            );
        let files = list_config_files_for_config_domain(&registry, "pi-agent".into(), &config);
        assert_eq!(files.len(), 1);
        let snapshot = Snapshot::open_registered(&path).unwrap();
        let save = |body: &str| {
            save_config_file_domain(
                &registry,
                "pi-agent".into(),
                files[0].id.clone(),
                body.into(),
                Some(snapshot.revision(None, &snapshot.content)),
                &config,
            )
        };
        assert!(save("[]").is_err());
        let updated = r#"{"theme":"dark"}"#;
        save(updated).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), updated);
        assert!(!tmp.path().join(".pi/agent/settings.json").exists());
    }

    #[test]
    fn opencode_config_sources_have_stable_independent_write_targets() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".config/opencode");
        fs::create_dir_all(&dir).unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::opencode::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        for name in ["config.json", "opencode.json", "opencode.jsonc"] {
            fs::write(dir.join(name), "{}").unwrap();
        }
        let files = list_config_files_for_config_domain(&registry, "opencode".into(), &config);
        assert_eq!(
            files
                .iter()
                .map(|file| file.label.as_str())
                .collect::<Vec<_>>(),
            ["config.json", "opencode.json", "opencode.jsonc"]
        );
        assert!(files.iter().all(|f| f.editable));
        let file = files
            .iter()
            .find(|f| f.path.ends_with("/opencode.json"))
            .unwrap();
        let opened = read_config_file_domain(&registry, "opencode".into(), file.id.clone()).unwrap();
        assert!(opened.revision.is_some());
        let save = |body: &str, revision| {
            save_config_file_domain(
                &registry,
                "opencode".into(),
                file.id.clone(),
                body.into(),
                revision,
                &config,
            )
        };
        assert!(save("{", opened.revision.clone()).is_err());
        let next = r#"{"model":"test/updated"}"#;
        assert_eq!(save(next, None).unwrap_err(), STALE_EDIT);
        let result = save(next, opened.revision.clone()).unwrap();
        assert_eq!(fs::read_to_string(result.backup_path).unwrap(), "{}");
        assert_eq!(fs::read_to_string(&file.path).unwrap(), next);
        assert_eq!(save("{}", opened.revision).unwrap_err(), STALE_EDIT);
        let saved = save("{}", result.revision).unwrap();
        let external = r#"{"mcp":{"demo":{"enabled":false}}}"#;
        fs::write(&file.path, external).unwrap();
        assert_eq!(save(next, saved.revision.clone()).unwrap_err(), STALE_EDIT);
        assert_eq!(fs::read_to_string(&file.path).unwrap(), external);
        for name in ["config.json", "opencode.jsonc"] {
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), "{}");
        }
        fs::remove_file(&file.path).unwrap();
        assert!(save(next, saved.revision).is_err());
        assert!(!Path::new(&file.path).exists());
    }

    #[test]
    fn list_config_files_returns_registered_ordinary_files_only() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.json");
        fs::write(&settings, "{\"model\":\"gpt\"}").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path(
            ToolCapabilityAccess::Writable,
            settings.clone(),
        ));

        let files = list_config_files_domain(&registry, "config-test".to_string());

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].id, "settings");
        assert_eq!(files[0].label, "Settings");
        assert_eq!(files[0].format, ToolCapabilityFormat::Json);
        assert!(files[0].exists);
        assert!(files[0].editable);
        assert!(files[0].size_bytes.unwrap() > 0);
        assert!(!files
            .iter()
            .any(|file| file.id == "rules" || file.id == "mcp"));
    }

    #[test]
    fn custom_tool_ordinary_config_projects_to_editable_registered_file() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("custom-settings.json");
        fs::write(&settings, "{\"model\":\"gpt\"}").unwrap();
        let mut config = app_config::default_config();
        config
            .custom_tools
            .push(crate::platform::config::CustomTool {
                id: "custom-config".to_string(),
                name: "Custom Config".to_string(),
                icon: "wrench".to_string(),
                config_dir: String::new(),
                rule_directory: String::new(),
                global_rule_file: String::new(),
                skills_dir: String::new(),
                shared_skill_direct_read: false,
                mcp_config: String::new(),
                tool_config: settings.to_string_lossy().to_string(),
                rule_file: String::new(),
            });
        let registry = ToolRegistry::from_adapters_for_tests(vec![]);
        let projections =
            ordinary_config_projections_for_tool_config(&registry, "custom-config", &config)
                .unwrap();
        let files = projections
            .iter()
            .filter_map(descriptor_from_projection)
            .collect::<Vec<_>>();

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].id, "user-configured-tool-config");
        assert!(files[0].editable);
        let (_capability, projection, path) = registered_config_capability_for_config(
            &registry,
            "custom-config",
            "user-configured-tool-config",
            &config,
        )
        .unwrap();
        assert_eq!(path, settings);
        assert!(projection.allows(&ToolCapabilityAction::Save));

        config.initialized = true;
        config.managed_tools = vec!["custom-config".into()];
        save_config_file_domain(
            &registry, "custom-config".into(), files[0].id.clone(), "{}".into(), opened(&settings), &config,
        ).unwrap();
        assert_eq!(fs::read_to_string(settings).unwrap(), "{}");
    }

    #[test]
    fn list_config_files_marks_missing_and_read_only_files_uneditable() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("settings.json");
        let registry = test_registry(ConfigTestAdapter::with_path(
            ToolCapabilityAccess::ReadOnly,
            missing,
        ));

        let files = list_config_files_domain(&registry, "config-test".to_string());

        assert_eq!(files.len(), 1);
        assert!(!files[0].exists);
        assert!(!files[0].editable);
        assert_eq!(files[0].access, ToolCapabilityAccess::ReadOnly);
    }

    #[test]
    fn list_config_files_marks_non_writable_access_uneditable() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.json");
        fs::write(&settings, "{}").unwrap();
        for access in [
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityAccess::Readable,
            ToolCapabilityAccess::Unknown,
            ToolCapabilityAccess::Unsupported,
        ] {
            let registry = test_registry(ConfigTestAdapter::with_path(
                access.clone(),
                settings.clone(),
            ));

            let files = list_config_files_domain(&registry, "config-test".to_string());

            assert_eq!(files.len(), 1);
            assert!(files[0].exists);
            assert!(!files[0].editable);
            assert_eq!(files[0].access, access);
        }
    }

    #[test]
    fn windsurf_lists_no_ordinary_config_files() {
        let tmp = tempfile::tempdir().unwrap();
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![crate::adapters::windsurf::create(
                tmp.path(),
            )]);

        let files = list_config_files_domain(&registry, "windsurf".to_string());

        assert!(files.is_empty());
    }

    #[test]
    fn github_copilot_lists_settings_not_tool_managed_config_state() {
        let tmp = tempfile::tempdir().unwrap();
        let copilot_dir = tmp.path().join(".copilot");
        fs::create_dir_all(&copilot_dir).unwrap();
        fs::write(copilot_dir.join("settings.json"), "{\"model\":\"gpt-4.1\"}").unwrap();
        fs::write(
            copilot_dir.join("config.json"),
            "// User settings belong in settings.json.\n{\"tool\":\"state\"}",
        )
        .unwrap();
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![crate::adapters::github_copilot::create(
                tmp.path(),
            )]);

        let files = list_config_files_domain(&registry, "github-copilot".to_string());

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].id, "ordinary-settings");
        assert_eq!(files[0].label, "Settings");
        assert_eq!(files[0].format, ToolCapabilityFormat::Json);
        assert!(files[0].editable);
        assert_eq!(
            files[0].path,
            copilot_dir
                .join("settings.json")
                .to_string_lossy()
                .to_string()
        );
    }

    #[test]
    fn read_config_file_returns_raw_content_for_registered_file() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.json");
        fs::write(&settings, "{\"model\":\"gpt\"}").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path(
            ToolCapabilityAccess::Readable,
            settings,
        ));

        let content =
            read_config_file_domain(&registry, "config-test".to_string(), "settings".to_string())
                .unwrap();

        assert_eq!(content.content, "{\"model\":\"gpt\"}");
        assert!(!content.editable);
    }

    #[test]
    fn read_config_file_keeps_unsupported_formats_uneditable() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.conf");
        fs::write(&settings, "model = old").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path_and_format(
            ToolCapabilityAccess::Writable,
            settings,
            ToolCapabilityFormat::Unknown,
        ));

        let content =
            read_config_file_domain(&registry, "config-test".to_string(), "settings".to_string())
                .unwrap();

        assert_eq!(content.content, "model = old");
        assert!(!content.editable);
    }

    #[test]
    fn every_tool_rejects_a_stale_whole_file_edit() {
        let home = tempfile::tempdir().unwrap();
        let config = app_config::AppConfig::default();
        for (adapter, relative, original, next) in [
            (Box::new(crate::adapters::claude_code::ClaudeCodeAdapter::new(home.path().into())) as Box<dyn ToolAdapter>, ".claude/settings.json", "{}", r#"{"a":1}"#),
            (Box::new(crate::adapters::codex::CodexAdapter::new(home.path().into())) as Box<dyn ToolAdapter>, ".codex/config.toml", "a = 1", "a = 2"),
            (crate::adapters::hermes_agent::create(home.path()), ".hermes/config.yaml", "a: 1", "a: 2"),
        ] {
            let path = home.path().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, original).unwrap();
            let id = adapter.id().to_string();
            let registry = ToolRegistry::for_config_test(adapter, true);
            let file = list_config_files_domain(&registry, id.clone())
                .into_iter()
                .find(|file| Path::new(&file.path) == path)
                .unwrap();
            let read = || read_config_file_domain(&registry, id.clone(), file.id.clone()).unwrap();
            let save = |content: &str, revision| {
                save_config_file_domain(
                    &registry, id.clone(), file.id.clone(), content.into(), revision, &config,
                )
            };
            let first = read().revision;
            let external = format!("{original}\n");
            fs::write(&path, &external).unwrap();
            assert_eq!(save(next, first).unwrap_err(), STALE_EDIT, "{id}");
            assert_eq!(save(next, None).unwrap_err(), STALE_EDIT, "{id}");
            assert_eq!(fs::read_to_string(&path).unwrap(), external);
            let saved = save(next, read().revision).unwrap();
            assert_eq!(fs::read_to_string(&saved.backup_path).unwrap(), external);
            save(original, saved.revision).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
    }

    #[test]
    fn inactive_tool_cannot_save_config_file() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        fs::write(&path, "{}").unwrap();

        for (detected, enabled) in [(true, false), (false, true)] {
            let adapter = ConfigTestAdapter::with_path(ToolCapabilityAccess::Writable, path.clone());
            let registry = ToolRegistry::for_config_test(Box::new(adapter), detected);
            let mut config = app_config::AppConfig::default();
            config.initialized = true;
            if enabled {
                config.managed_tools.push("config-test".into());
            }
            let error = save_config_file_domain(
                &registry, "config-test".into(), "settings".into(), r#"{"new":true}"#.into(), None, &config,
            ).unwrap_err();
            assert!(error.contains("not enabled for management"));
            assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        }
    }

    #[test]
    fn save_config_file_validates_json_creates_backup_and_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.json");
        fs::write(&settings, "{\"model\":\"old\"}").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path(
            ToolCapabilityAccess::Writable,
            settings.clone(),
        ));

        let result = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            "{\"model\":\"new\"}".to_string(),
            opened(&settings),
            &app_config::AppConfig::default(),
        )
        .unwrap();

        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            "{\"model\":\"new\"}"
        );
        assert!(PathBuf::from(&result.backup_path).exists());
        assert_eq!(
            fs::read_to_string(&result.backup_path).unwrap(),
            "{\"model\":\"old\"}"
        );
    }

    #[test]
    fn save_config_file_accepts_jsonc_comments_and_trailing_commas() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("opencode.jsonc");
        fs::write(&settings, "{\n  \"$schema\": \"old\"\n}\n").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path_and_format(
            ToolCapabilityAccess::Writable,
            settings.clone(),
            ToolCapabilityFormat::Jsonc,
        ));

        let next = "{\n  // OpenCode config\n  \"$schema\": \"new\",\n}\n";
        let result = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            next.to_string(),
            opened(&settings),
            &app_config::AppConfig::default(),
        )
        .unwrap();

        assert_eq!(fs::read_to_string(&settings).unwrap(), next);
        assert!(PathBuf::from(&result.backup_path).exists());
        assert_eq!(
            fs::read_to_string(&result.backup_path).unwrap(),
            "{\n  \"$schema\": \"old\"\n}\n"
        );
    }

    #[test]
    fn save_config_file_rejects_invalid_json_without_writing() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.json");
        fs::write(&settings, "{\"model\":\"old\"}").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path(
            ToolCapabilityAccess::Writable,
            settings.clone(),
        ));

        let err = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            "{invalid".to_string(),
            None,
            &app_config::AppConfig::default(),
        )
        .unwrap_err();

        assert!(err.contains("Invalid JSON"));
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            "{\"model\":\"old\"}"
        );
    }

    #[test]
    fn save_config_file_rejects_invalid_toml_without_writing() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("config.toml");
        fs::write(&settings, "model = \"old\"").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path_and_format(
            ToolCapabilityAccess::Writable,
            settings.clone(),
            ToolCapabilityFormat::Toml,
        ));

        let err = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            "model = [".to_string(),
            None,
            &app_config::AppConfig::default(),
        )
        .unwrap_err();

        assert!(err.contains("Invalid TOML"));
        assert_eq!(fs::read_to_string(&settings).unwrap(), "model = \"old\"");
    }

    #[test]
    fn save_config_file_validates_yaml_creates_backup_and_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("config.yaml");
        fs::write(&settings, "model: old\n").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path_and_format(
            ToolCapabilityAccess::Writable,
            settings.clone(),
            ToolCapabilityFormat::Yaml,
        ));

        let result = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            "model: new\n".to_string(),
            opened(&settings),
            &app_config::AppConfig::default(),
        )
        .unwrap();

        assert_eq!(fs::read_to_string(&settings).unwrap(), "model: new\n");
        assert!(PathBuf::from(&result.backup_path).exists());
        assert_eq!(
            fs::read_to_string(&result.backup_path).unwrap(),
            "model: old\n"
        );
    }

    #[test]
    fn save_config_file_rejects_unknown_and_directory_formats() {
        let tmp = tempfile::tempdir().unwrap();
        let settings = tmp.path().join("settings.conf");
        fs::write(&settings, "model = old").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path_and_format(
            ToolCapabilityAccess::Writable,
            settings.clone(),
            ToolCapabilityFormat::Unknown,
        ));

        let files = list_config_files_domain(&registry, "config-test".to_string());
        assert_eq!(files.len(), 1);
        assert!(!files[0].editable);

        let err = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            "model = new".to_string(),
            None,
            &app_config::AppConfig::default(),
        )
        .unwrap_err();
        assert!(err.contains("format is not supported"));
        assert_eq!(fs::read_to_string(&settings).unwrap(), "model = old");

        let dir = tmp.path().join("settings-dir");
        fs::create_dir(&dir).unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path_and_format(
            ToolCapabilityAccess::Writable,
            dir,
            ToolCapabilityFormat::Directory,
        ));
        let files = list_config_files_domain(&registry, "config-test".to_string());
        assert_eq!(files.len(), 1);
        assert!(!files[0].editable);
    }

    #[test]
    fn save_config_file_rejects_missing_read_only_and_unregistered_files() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("settings.json");
        let registry = test_registry(ConfigTestAdapter::with_path(
            ToolCapabilityAccess::Writable,
            missing,
        ));
        let err = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            "{}".to_string(),
            None,
            &app_config::AppConfig::default(),
        )
        .unwrap_err();
        assert!(err.contains("missing"));

        let settings = tmp.path().join("readonly.json");
        fs::write(&settings, "{}").unwrap();
        let registry = test_registry(ConfigTestAdapter::with_path(
            ToolCapabilityAccess::ReadOnly,
            settings,
        ));
        let err = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "settings".to_string(),
            "{}".to_string(),
            None,
            &app_config::AppConfig::default(),
        )
        .unwrap_err();
        assert!(err.contains("not writable"));

        let registry = test_registry(ConfigTestAdapter::new(ToolCapabilityAccess::Writable));
        let err = save_config_file_domain(
            &registry,
            "config-test".to_string(),
            "unknown".to_string(),
            "{}".to_string(),
            None,
            &app_config::AppConfig::default(),
        )
        .unwrap_err();
        assert!(err.contains("not registered"));
    }

    #[test]
    fn list_configs_legacy_key_value_view_returns_empty() {
        let registry = test_registry(ConfigTestAdapter::new(ToolCapabilityAccess::Readable));

        let entries = list_configs_domain(&registry, "config-test".to_string());

        assert!(entries.is_empty());
    }

    #[test]
    fn update_config_legacy_key_value_write_is_disabled() {
        let registry = test_registry(ConfigTestAdapter::new(ToolCapabilityAccess::Writable));

        let err = update_config_domain(
            &registry,
            "config-test".to_string(),
            "model".to_string(),
            "\"gpt\"".to_string(),
        )
        .unwrap_err();

        assert!(err.contains("registered file editing"));
    }

    #[test]
    fn terminal_user_config_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        for (adapter, file, source, raw, before, after) in [
            (
                crate::adapters::trae::create(home),
                ".trae/traecli.toml",
                "trae-cli-config",
                "trae_chat_inline_images = true\n[mcp_servers.sample]\ncommand = '/usr/bin/false'\nenabled = false\n",
                "true", "false",
            ),
            (
                crate::adapters::opencode::create(home),
                ".config/opencode/cli.json", "opencode-cli",
                r#"{"theme":"light"}"#, "light", "dark",
            ),
            (
                crate::adapters::opencode::create(home),
                ".config/opencode/tui.json", "opencode-tui",
                r#"{"theme":"light"}"#, "light", "dark",
            ),
            (
                crate::adapters::opencode::create(home),
                ".config/opencode/tui.jsonc", "opencode-tui-jsonc",
                r#"{/* keep */"theme":"light",}"#, "light", "dark",
            ),
            (
                crate::adapters::kiro::create(home),
                ".kiro/settings/cli.json",
                "ordinary-config",
                r#"{"chat.agentEngine":"v3"}"#,
                "v3",
                "v2",
            ),
            (
                crate::adapters::cursor::create(home),
                ".grok/config.toml",
                "grok-tui-config",
                "[compat.cursor]\nmcps = true\n[mcp_servers.same]\ncommand='echo'\n",
                "true",
                "false",
            ),
        ] {
            let id = adapter.id().to_owned();
            let registry = ToolRegistry::for_config_test(adapter, true);
            let path = home.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, raw).unwrap();
            let read = read_config_file_domain(&registry, id.clone(), source.into()).unwrap();
            let save = |content, rev| {
                save_config_file_domain(
                    &registry,
                    id.clone(),
                    source.into(),
                    content,
                    rev,
                    &app_config::AppConfig::default(),
                )
                .unwrap()
            };
            let invalid = if id == "trae" { "[mcp_servers.x]\nargs = [1]" } else { "[]" };
            let checked = |body: &str| save_config_file_domain(
                &registry, id.clone(), source.into(), body.into(), read.revision.clone(),
                &app_config::AppConfig::default(),
            );
            assert!(checked(invalid).is_err());
            let saved = save(read.content.replace(before, after), read.revision.clone());
            assert_eq!(checked(raw).unwrap_err(), STALE_EDIT);
            assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), raw);
            let restored = save(raw.into(), saved.revision);
            assert_eq!(
                fs::read_to_string(restored.backup_path).unwrap(),
                raw.replace(before, after)
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        }
    }
}
