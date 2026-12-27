// Purpose: Resolve certified adapter capability facts with user-configured overlays.

use super::{
    ToolCapability, ToolCapabilityAccess, ToolCapabilityAction, ToolCapabilityActionEvidence,
    ToolCapabilityFormat, ToolCapabilityKind, ToolCapabilityScope, ToolCapabilitySourceConfidence,
    ToolCapabilitySourceKind, ToolSourceDiagnosticState,
};
use crate::platform::config::{AppConfig, ToolCapabilityOverrides};
use crate::platform::tool_catalog::availability::{self, ProtectedSources};
use crate::platform::tool_catalog::registry::{self, is_trae_desktop};
use std::borrow::Cow;
use std::path::Path;

/// The global rule file the user chose in Settings.
pub(crate) const CUSTOM_GLOBAL_RULE_FILE: &str = "user-configured-global-rule-target";

pub fn resolve_effective_capabilities(
    tool_id: &str,
    base_capabilities: &[ToolCapability],
    config: &AppConfig,
) -> Vec<ToolCapability> {
    let protected = ProtectedSources::new(config);
    resolve_capability_layers(tool_id, base_capabilities, config, &protected).1
}

// Settings compares overrides with the same native defaults used for discovery.
pub(crate) fn resolve_capability_layers<'a>(
    tool_id: &str,
    base_capabilities: &'a [ToolCapability],
    config: &AppConfig,
    protected: &ProtectedSources,
) -> (Cow<'a, [ToolCapability]>, Vec<ToolCapability>) {
    if !availability::is_available(tool_id) {
        return (Cow::Borrowed(&[]), Vec::new());
    }
    let canonical_tool_id =
        crate::platform::tool_catalog::normalization::canonical_tool_id(tool_id);
    let overrides = config.tool_capability_overrides.get(&canonical_tool_id);
    let mut defaults = Cow::Borrowed(base_capabilities);
    if is_trae_desktop(&canonical_tool_id)
        && trae_shared_skills_disabled(base_capabilities, protected)
    {
        defaults.to_mut().retain(|cap| cap.id != "shared-skills");
    }
    if canonical_tool_id == "kiro"
        && base_capabilities
            .iter()
            .any(|cap| cap.id == "shared-skills")
        && !kiro_uses_local_v3(
            base_capabilities,
            protected,
            crate::platform::tool_adapters::command_exists("kiro-cli"),
        )
    {
        defaults.to_mut().retain(|cap| cap.id != "shared-skills");
    }
    if canonical_tool_id == "cursor" {
        // Resolve the deployment target on refresh, including after a profile is created.
        let root = |id: &str| base_capabilities.iter().find(|cap| cap.id == id)
            .and_then(|cap| Path::new(&cap.source_path).parent());
        if let (Some(tui), Some(desktop)) = (root("grok-skills"), root("dedicated-skills")) {
            if !protected.blocks(tui, true) && !protected.blocks(desktop, true)
                && tui.is_dir() && !desktop.exists()
            {
                defaults.to_mut().sort_by_key(|cap| cap.id != "grok-skills");
            }
        }
    }
    if canonical_tool_id == "hermes-agent" && hermes_reads_shared_skills(base_capabilities, protected) {
        for shared in defaults.to_mut().iter_mut().filter(|cap| cap.id == "shared-skills") {
            shared.access = ToolCapabilityAccess::ReadOnly;
            shared.action_evidence = super::runtime_action_gates(
                "Hermes Agent skills.external_dirs",
                "~/.hermes/config.yaml#skills.external_dirs",
                &[ToolCapabilityAction::View, ToolCapabilityAction::Read, ToolCapabilityAction::Diagnose],
            );
        }
    }
    let mut capabilities = defaults.to_vec();

    if registry::definition(&canonical_tool_id).is_some() {
        // Settings only moves the folders of a built-in agent, which its adapter already did.
        // The Rules page can still name another global rule file.
        let bounded = registry::uses_bounded_user_sources(&canonical_tool_id);
        if let Some(target) = overrides
            .and_then(ToolCapabilityOverrides::normalized_global_rule_target)
            .filter(|_| !bounded || capabilities.iter().any(|capability| {
                capability.id == "global-rules" && capability.has_supported_action(&ToolCapabilityAction::Inject)
            }))
        {
            capabilities.push(user_configured_global_rule_target(target));
        }
    } else {
        if let Some(overrides) = overrides {
            apply_shared_skill_override(&mut capabilities, overrides);
            apply_rule_source_override(&mut capabilities, overrides);
            apply_mcp_config_override(&mut capabilities, overrides);
            apply_tool_config_override(&mut capabilities, overrides);
        }
        if let Some(skill_dir) = normalized_custom_tool_skill_dir(config, &canonical_tool_id) {
            apply_tool_skill_directory_override(&mut capabilities, skill_dir);
        }
    }

    retain_available_sources(&mut capabilities, protected);
    (defaults, capabilities)
}

// Current interactive Kiro CLI defaults to V3. The IDE and legacy engines
// must not inherit the CLI scanner's support for personal .agents skills.
fn kiro_uses_local_v3(
    capabilities: &[ToolCapability],
    protected: &ProtectedSources,
    cli: bool,
) -> bool {
    if !cli {
        return false;
    }
    let Some(settings) = capabilities.iter().find(|cap| cap.id == "ordinary-config") else {
        return false;
    };
    let path = Path::new(&settings.source_path);
    if protected.blocks(path, false) {
        return false;
    }
    match std::fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str::<serde_json::Value>(&raw).is_ok_and(|settings| {
            settings.is_object() && settings.get("chat.agentEngine").is_none_or(|v| v == "v3")
        }),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

// Hermes Agent reads shared Skills only when its own settings name that folder.
fn hermes_reads_shared_skills(capabilities: &[ToolCapability], protected: &ProtectedSources) -> bool {
    let source = |id: &str| capabilities.iter().find(|cap| cap.id == id);
    let (Some(shared), Some(settings)) = (source("shared-skills"), source("mcp-config")) else {
        return false;
    };
    let path = Path::new(split_section(&settings.source_path).0);
    if protected.blocks(path, false) || !path.is_file() {
        return false;
    }
    let settings = std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_yaml::from_str::<serde_yaml::Value>(&raw).ok());
    let Some(dirs) = settings.as_ref().and_then(|value| value.get("skills")?.get("external_dirs")) else {
        return false;
    };
    let is_shared = |dir: &str| {
        super::normalized_path(Path::new(shellexpand::tilde(dir.trim()).as_ref()))
            == super::normalized_path(Path::new(&shared.source_path))
    };
    match dirs {
        serde_yaml::Value::String(dir) => is_shared(dir),
        serde_yaml::Value::Sequence(dirs) => dirs.iter().filter_map(|dir| dir.as_str()).any(is_shared),
        _ => false,
    }
}

// Only a desktop-dependent shared reader carries the regional setting.
fn trae_shared_skills_disabled(capabilities: &[ToolCapability], protected: &ProtectedSources) -> bool {
    let Some(settings) = capabilities.iter().find(|cap| cap.id == "shared-skills")
        .and_then(|cap| cap.supporting_sources.iter().find(|s| s.id == "ordinary-settings"))
    else {
        return false;
    };
    let path = Path::new(&settings.source_path);
    if protected.blocks(path, false) || !path.is_file() {
        return false;
    }
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| super::parse_json_value_for_format(&ToolCapabilityFormat::Jsonc, &raw).ok())
        .and_then(|value| value.get("AI.skills.enableAgentsDir")?.as_bool())
        == Some(false)
}

pub(crate) fn retain_available_sources(
    capabilities: &mut Vec<ToolCapability>,
    sources: &ProtectedSources,
) {
    if sources.is_empty() {
        return;
    }
    capabilities.retain(|capability| {
        let allows = |value: &str, directory| {
            let path = value.split('#').next().unwrap_or("");
            let expanded = shellexpand::tilde(path);
            !sources.blocks(Path::new(expanded.as_ref()), directory)
        };
        let directory = matches!(capability.format, ToolCapabilityFormat::Directory | ToolCapabilityFormat::SkillDirectory);
        allows(&capability.source_path, directory)
            && capability.supporting_sources.iter().all(|source| allows(&source.source_path, false))
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RuleSourceOverride {
    Directory(String),
}

fn apply_rule_source_override(
    capabilities: &mut Vec<ToolCapability>,
    overrides: &ToolCapabilityOverrides,
) {
    if let Some(source) = normalized_rule_source_override(overrides) {
        match source {
            RuleSourceOverride::Directory(directory) => {
                capabilities.push(user_configured_rule_source_directory(directory));
            }
        }
    }

    if let Some(target) = overrides.normalized_global_rule_target() {
        capabilities.push(user_configured_global_rule_target(target));
    }
}

fn normalized_rule_source_override(
    overrides: &ToolCapabilityOverrides,
) -> Option<RuleSourceOverride> {
    let path = overrides.normalized_rule_source_path()?;
    match overrides
        .normalized_rule_source_type()
        .unwrap_or("directory")
    {
        // Discovered entries use absolute paths. Keep the saved preference untouched.
        "directory" => Some(RuleSourceOverride::Directory(
            shellexpand::tilde(&path).into_owned(),
        )),
        _ => None,
    }
}

fn normalized_custom_tool_skill_dir(config: &AppConfig, tool_id: &str) -> Option<String> {
    let path = config.tool_paths.get(tool_id)?.skills_dir.trim();
    if path.is_empty() {
        return None;
    }
    Some(shellexpand::tilde(path).to_string())
}

fn apply_tool_skill_directory_override(
    capabilities: &mut Vec<ToolCapability>,
    source_path: String,
) {
    let mut found = false;
    for capability in capabilities.iter_mut().filter(|capability| {
        capability.kind == ToolCapabilityKind::Skill
            && capability.scope == ToolCapabilityScope::Tool
            && capability.format == ToolCapabilityFormat::SkillDirectory
            && capability.supporting_sources.is_empty()
    }) {
        found = true;
        apply_tool_skill_directory_state(capability, &source_path);
    }
    if !found {
        capabilities.insert(0, user_configured_tool_skill_directory(source_path));
    }
}

/// The file, and the rest starting at `#`.
pub(crate) fn split_section(source_path: &str) -> (&str, &str) {
    source_path.split_at(source_path.find('#').unwrap_or(source_path.len()))
}

fn apply_mcp_config_override(
    capabilities: &mut Vec<ToolCapability>,
    overrides: &ToolCapabilityOverrides,
) {
    if let Some(source_path) = overrides.normalized_mcp_config_path() {
        capabilities.push(user_configured_mcp_config(source_path));
    }
}

fn apply_tool_config_override(
    capabilities: &mut Vec<ToolCapability>,
    overrides: &ToolCapabilityOverrides,
) {
    if let Some(source_path) = overrides.normalized_tool_config_path() {
        capabilities.push(user_configured_tool_config(source_path));
    }
}

fn apply_tool_skill_directory_state(capability: &mut ToolCapability, source_path: &str) {
    capability.access = ToolCapabilityAccess::Writable;
    capability.format = ToolCapabilityFormat::SkillDirectory;
    capability.source_path = source_path.to_string();
    capability.diagnostics = directory_diagnostics();
    capability.source_confidence = ToolCapabilitySourceConfidence::UserConfigured;
    capability.notes = "Tool Skill directory configured by the user; writes still use Skill preview and confirmation.".to_string();
    capability.source_kind = ToolCapabilitySourceKind::FeatureSource;
    capability.action_evidence = user_configured_actions(&[
        ToolCapabilityAction::View,
        ToolCapabilityAction::Read,
        ToolCapabilityAction::Diagnose,
        ToolCapabilityAction::Install,
        ToolCapabilityAction::Link,
        ToolCapabilityAction::Uninstall,
        ToolCapabilityAction::Copy,
        ToolCapabilityAction::Save,
        ToolCapabilityAction::Delete,
    ]);
}

fn apply_shared_skill_override(
    capabilities: &mut Vec<ToolCapability>,
    overrides: &ToolCapabilityOverrides,
) {
    let Some(direct_read) = overrides.shared_skill_direct_read else {
        return;
    };
    let mut found = false;
    for capability in capabilities.iter_mut().filter(|capability| {
        capability.kind == ToolCapabilityKind::Skill
            && capability.scope == ToolCapabilityScope::Shared
    }) {
        found = true;
        apply_shared_skill_direct_read_state(capability, direct_read);
    }
    if !found {
        capabilities.push(user_configured_shared_skill_capability(direct_read));
    }
}

fn apply_shared_skill_direct_read_state(capability: &mut ToolCapability, direct_read: bool) {
    capability.source_confidence = ToolCapabilitySourceConfidence::UserConfigured;
    capability.notes = if direct_read {
        "Shared Skill direct-read support is enabled by user configuration.".to_string()
    } else {
        "Shared Skill direct-read support is disabled by user configuration.".to_string()
    };
    if direct_read {
        capability.access = ToolCapabilityAccess::ReadOnly;
        capability.format = ToolCapabilityFormat::SkillDirectory;
        capability.diagnostics = shared_skill_diagnostics();
        capability.action_evidence = user_configured_actions(&[
            ToolCapabilityAction::View,
            ToolCapabilityAction::Read,
            ToolCapabilityAction::Diagnose,
        ]);
    } else {
        capability.access = ToolCapabilityAccess::Unsupported;
        capability.diagnostics = vec![ToolSourceDiagnosticState::Unsupported];
        capability.action_evidence = user_configured_actions(&[ToolCapabilityAction::Diagnose]);
    }
}

fn user_configured_global_rule_target(source_path: String) -> ToolCapability {
    ToolCapability {
        id: CUSTOM_GLOBAL_RULE_FILE.to_string(),
        kind: ToolCapabilityKind::Rule,
        scope: ToolCapabilityScope::Global,
        access: ToolCapabilityAccess::Writable,
        format: rule_format_for_path(&source_path),
        source_path,
        label: "Custom Global Rule target".to_string(),
        diagnostics: vec![
            ToolSourceDiagnosticState::Missing,
            ToolSourceDiagnosticState::Loaded,
            ToolSourceDiagnosticState::Unreadable,
        ],
        source_confidence: ToolCapabilitySourceConfidence::UserConfigured,
        notes: "Exact Global Rule target configured by the user; saving this setting does not create or edit the target file.".to_string(),
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: user_configured_actions(&[
            ToolCapabilityAction::View,
            ToolCapabilityAction::Read,
            ToolCapabilityAction::Diagnose,
            ToolCapabilityAction::Edit,
            ToolCapabilityAction::Save,
            ToolCapabilityAction::Inject,
        ]),
    }
}

fn user_configured_rule_source_directory(source_path: String) -> ToolCapability {
    ToolCapability {
        id: "user-configured-rule-source-directory".to_string(),
        kind: ToolCapabilityKind::Rule,
        scope: ToolCapabilityScope::Global,
        access: ToolCapabilityAccess::Writable,
        format: ToolCapabilityFormat::Directory,
        source_path,
        label: "Custom Rule directory".to_string(),
        diagnostics: directory_diagnostics(),
        source_confidence: ToolCapabilitySourceConfidence::UserConfigured,
        notes: "Rule directory configured by the user; writes still use Rules preview and confirmation.".to_string(),
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: user_configured_actions(&[
            ToolCapabilityAction::View,
            ToolCapabilityAction::Read,
            ToolCapabilityAction::Diagnose,
            ToolCapabilityAction::Create,
            ToolCapabilityAction::Edit,
            ToolCapabilityAction::Save,
            ToolCapabilityAction::Delete,
        ]),
    }
}

fn user_configured_mcp_config(source_path: String) -> ToolCapability {
    ToolCapability {
        id: "user-configured-mcp-config".to_string(),
        kind: ToolCapabilityKind::Mcp,
        scope: ToolCapabilityScope::Global,
        access: ToolCapabilityAccess::Writable,
        format: config_format_for_path(&source_path),
        source_path,
        label: "Custom MCP configuration".to_string(),
        diagnostics: config_file_diagnostics(),
        source_confidence: ToolCapabilitySourceConfidence::UserConfigured,
        notes: "MCP configuration path configured by the user; saves still use MCP validation and backup.".to_string(),
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: user_configured_actions(&[
            ToolCapabilityAction::View,
            ToolCapabilityAction::Read,
            ToolCapabilityAction::Diagnose,
            ToolCapabilityAction::Edit,
            ToolCapabilityAction::Save,
            ToolCapabilityAction::Sync,
        ]),
    }
}

fn user_configured_tool_config(source_path: String) -> ToolCapability {
    ToolCapability {
        id: "user-configured-tool-config".to_string(),
        kind: ToolCapabilityKind::OrdinaryConfig,
        scope: ToolCapabilityScope::Global,
        access: ToolCapabilityAccess::Writable,
        format: config_format_for_path(&source_path),
        source_path,
        label: "Custom tool configuration".to_string(),
        diagnostics: config_file_diagnostics(),
        source_confidence: ToolCapabilitySourceConfidence::UserConfigured,
        notes: "Tool configuration path configured by the user; saves still use config validation and backup.".to_string(),
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: user_configured_actions(&[
            ToolCapabilityAction::View,
            ToolCapabilityAction::Read,
            ToolCapabilityAction::Diagnose,
            ToolCapabilityAction::Edit,
            ToolCapabilityAction::Save,
            ToolCapabilityAction::Sync,
        ]),
    }
}

fn user_configured_tool_skill_directory(source_path: String) -> ToolCapability {
    let mut capability = ToolCapability {
        id: "user-configured-tool-skill-directory".to_string(),
        kind: ToolCapabilityKind::Skill,
        scope: ToolCapabilityScope::Tool,
        access: ToolCapabilityAccess::Writable,
        format: ToolCapabilityFormat::SkillDirectory,
        source_path,
        label: "Tool Skills".to_string(),
        diagnostics: directory_diagnostics(),
        source_confidence: ToolCapabilitySourceConfidence::UserConfigured,
        notes: String::new(),
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: vec![],
    };
    let source_path = capability.source_path.clone();
    apply_tool_skill_directory_state(&mut capability, &source_path);
    capability
}

fn user_configured_shared_skill_capability(direct_read: bool) -> ToolCapability {
    let mut capability = ToolCapability {
        id: "shared-skills".to_string(),
        kind: ToolCapabilityKind::Skill,
        scope: ToolCapabilityScope::Shared,
        access: ToolCapabilityAccess::ReadOnly,
        format: ToolCapabilityFormat::SkillDirectory,
        source_path: crate::platform::env::generic_skills_dir()
            .to_string_lossy()
            .to_string(),
        label: "Shared Skills".to_string(),
        diagnostics: shared_skill_diagnostics(),
        source_confidence: ToolCapabilitySourceConfidence::UserConfigured,
        notes: String::new(),
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: vec![],
    };
    apply_shared_skill_direct_read_state(&mut capability, direct_read);
    capability
}

fn user_configured_actions(actions: &[ToolCapabilityAction]) -> Vec<ToolCapabilityActionEvidence> {
    actions
        .iter()
        .map(|action| ToolCapabilityActionEvidence {
            action: action.clone(),
            supported: true,
            evidence: "User-configured capability override.".to_string(),
            variant: None,
            version: None,
            verified_at: None,
        })
        .collect()
}

fn shared_skill_diagnostics() -> Vec<ToolSourceDiagnosticState> {
    vec![
        ToolSourceDiagnosticState::Missing,
        ToolSourceDiagnosticState::Loaded,
        ToolSourceDiagnosticState::Unreadable,
    ]
}

fn config_file_diagnostics() -> Vec<ToolSourceDiagnosticState> {
    vec![
        ToolSourceDiagnosticState::Missing,
        ToolSourceDiagnosticState::Loaded,
        ToolSourceDiagnosticState::Unreadable,
        ToolSourceDiagnosticState::Malformed,
    ]
}

fn directory_diagnostics() -> Vec<ToolSourceDiagnosticState> {
    vec![
        ToolSourceDiagnosticState::Missing,
        ToolSourceDiagnosticState::Loaded,
        ToolSourceDiagnosticState::Unreadable,
    ]
}

fn rule_format_for_path(source_path: &str) -> ToolCapabilityFormat {
    if source_path
        .split('#')
        .next()
        .unwrap_or("")
        .trim()
        .ends_with(".mdc")
    {
        ToolCapabilityFormat::Mdc
    } else {
        ToolCapabilityFormat::Markdown
    }
}

fn config_format_for_path(source_path: &str) -> ToolCapabilityFormat {
    let source = source_path
        .split('#')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if source.ends_with(".jsonc") {
        ToolCapabilityFormat::Jsonc
    } else if source.ends_with(".toml") {
        ToolCapabilityFormat::Toml
    } else if source.ends_with(".yaml") || source.ends_with(".yml") {
        ToolCapabilityFormat::Yaml
    } else {
        ToolCapabilityFormat::Json
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::config::ToolPaths;
    use crate::platform::tool_capabilities::capability_projections::{
        project_capabilities, ToolCapabilityModule, ToolCapabilitySourceRole,
    };
    use crate::platform::tool_capabilities::{
        tool_capability, ToolCapabilitySupportingSource, ToolCapabilitySupportingSourceRole,
    };

    #[test]
    fn custom_rule_root_uses_the_same_absolute_path_as_its_files() {
        let overrides = ToolCapabilityOverrides {
            custom_rule_source_path: Some("~/custom-rules".into()),
            ..Default::default()
        };
        let mut capabilities = vec![];
        apply_rule_source_override(&mut capabilities, &overrides);
        let source = &capabilities[0];
        let root = super::super::capability_declared_source_path(source).unwrap();
        assert!(root.is_absolute());
        assert_eq!(root, Path::new(&source.source_path));
        assert_eq!(
            overrides.custom_rule_source_path.as_deref(),
            Some("~/custom-rules")
        );
    }

    #[test]
    fn kiro_shared_skills_require_cli_and_recheck_the_engine() {
        let tmp = tempfile::tempdir().unwrap();
        let adapter = crate::adapters::kiro::create(tmp.path());
        let protected = ProtectedSources::new(&AppConfig::default());
        let read = |cli| kiro_uses_local_v3(&adapter.capabilities(), &protected, cli);
        let file = tmp.path().join(".kiro/settings/cli.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        assert!(!read(false));
        assert!(read(true));
        std::fs::write(&file, r#"{"chat.agentEngine":"v2"}"#).unwrap();
        assert!(!read(true));
        std::fs::write(&file, r#"{"chat.agentEngine":"v3"}"#).unwrap();
        assert!(read(true));
        std::fs::write(&file, "{").unwrap();
        assert!(!read(true));
    }

    #[test]
    fn hermes_reads_shared_skills_only_when_its_settings_name_them() {
        let tmp = tempfile::tempdir().unwrap();
        let adapter = crate::adapters::hermes_agent::create(tmp.path());
        let reads = || {
            let effective = resolve_effective_capabilities(
                "hermes-agent", &adapter.capabilities(), &AppConfig::default());
            let shared = effective.iter().find(|cap| cap.id == "shared-skills").unwrap();
            shared.is_readable() && shared.has_supported_action(&ToolCapabilityAction::View)
        };
        let shared = crate::platform::env::generic_skills_dir().display().to_string();
        let file = tmp.path().join(".hermes/config.yaml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        assert!(!reads());
        for (text, expected) in [
            (format!("skills:\n  external_dirs:\n    - /other\n    - {shared}/\n"), true),
            (format!("skills:\n  external_dirs: {shared}\n"), true),
            ("skills:\n  external_dirs: [/other]\n".into(), false),
            ("skills: {}\n".into(), false),
            ("skills: [".into(), false),
        ] {
            std::fs::write(&file, &text).unwrap();
            assert_eq!(reads(), expected, "{text}");
        }
    }

    #[test]
    fn grok_primary_skill_root_tracks_profile_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let registry = crate::adapters::ToolRegistry::for_config_test(
            crate::adapters::cursor::create(tmp.path()),
            true,
        );
        let primary = || {
            registry.detect_all_for_config(&AppConfig::default())[0]
                .skills_dir
                .clone()
        };
        std::fs::create_dir(tmp.path().join(".grok")).unwrap();
        assert!(primary().ends_with(".grok/skills"));
        std::fs::create_dir(tmp.path().join(".cursor")).unwrap();
        assert!(primary().ends_with(".cursor/skills"));
    }

    fn rule_capability() -> ToolCapability {
        tool_capability(
            "global-rule",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            "/tmp/base/AGENTS.md",
            "AGENTS.md",
            ToolCapabilitySourceConfidence::OfficialDocs,
            "certified rule target",
        )
    }

    fn shared_skill_capability(access: ToolCapabilityAccess) -> ToolCapability {
        tool_capability(
            "shared-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Shared,
            access,
            ToolCapabilityFormat::SkillDirectory,
            "/tmp/shared-skills",
            "Shared Skills",
            ToolCapabilitySourceConfidence::OfficialDocs,
            "certified shared Skill state",
        )
    }

    fn compound_skill_capability() -> ToolCapability {
        let mut capability = tool_capability(
            "compound-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityAccess::Readable,
            ToolCapabilityFormat::SkillDirectory,
            "/tmp/product-managed-skills",
            "Compound Skills",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            "content plus metadata",
        );
        capability.supporting_sources = vec![ToolCapabilitySupportingSource {
            id: "skill-metadata".to_string(),
            role: ToolCapabilitySupportingSourceRole::Metadata,
            source_path: "/tmp/product-managed-skills/skill-config.json".to_string(),
            format: ToolCapabilityFormat::Json,
            required: true,
            diagnostics: vec![ToolSourceDiagnosticState::Loaded],
            notes: "test metadata".to_string(),
        }];
        capability
    }

    fn config_with_override(tool_id: &str, overrides: ToolCapabilityOverrides) -> AppConfig {
        let mut config = AppConfig::default();
        config
            .tool_capability_overrides
            .insert(tool_id.to_string(), overrides);
        crate::platform::tool_catalog::normalization::normalize_config(&mut config);
        config
    }

    #[test]
    fn certified_defaults_project_without_mutating_base_facts() {
        let base = vec![
            rule_capability(),
            shared_skill_capability(ToolCapabilityAccess::ReadOnly),
        ];
        let config = AppConfig::default();

        let effective = resolve_effective_capabilities("codex", &base, &config);

        assert_eq!(effective, base);
        let skill_projections =
            project_capabilities("codex", ToolCapabilityModule::Skills, &effective);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ToolCapabilityAction::View)
                && projection.evidence.source_confidence
                    == ToolCapabilitySourceConfidence::OfficialDocs
        }));
        assert_eq!(
            base[1].source_confidence,
            ToolCapabilitySourceConfidence::OfficialDocs
        );
    }

    #[test]
    fn user_configured_global_rule_target_projects_as_injectable() {
        let base = vec![shared_skill_capability(ToolCapabilityAccess::ReadOnly)];
        let config = config_with_override(
            "cursor",
            ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: Some("/tmp/cursor/CUSTOM.md".to_string()),
                shared_skill_direct_read: None,
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("cursor", &base, &config);
        let rule_projections =
            project_capabilities("cursor", ToolCapabilityModule::Rules, &effective);
        let custom_projection = rule_projections
            .iter()
            .find(|projection| projection.evidence.id == "user-configured-global-rule-target")
            .expect("expected user-configured rule target");

        assert_eq!(
            custom_projection.source_role,
            ToolCapabilitySourceRole::RuleGlobalTarget
        );
        assert_eq!(custom_projection.exclusion_reason, None);
        assert!(custom_projection.allows(&ToolCapabilityAction::Inject));
        assert!(!custom_projection.allows(&ToolCapabilityAction::Create));
        assert!(!custom_projection.allows(&ToolCapabilityAction::Delete));
        assert!(custom_projection.allows(&ToolCapabilityAction::Save));
        assert!(custom_projection.allows(&ToolCapabilityAction::View));
        assert_eq!(
            custom_projection.evidence.source_confidence,
            ToolCapabilitySourceConfidence::UserConfigured
        );
        assert!(!rule_projections
            .iter()
            .any(|projection| projection.source_role
                == ToolCapabilitySourceRole::RuleNativeFileSource));
        assert_eq!(base.len(), 1);
    }

    #[test]
    fn user_configured_directory_rule_source_and_global_target_project_independently() {
        let base = vec![rule_capability()];
        let config = config_with_override(
            "my-agent",
            ToolCapabilityOverrides {
                custom_rule_source_type: Some("directory".to_string()),
                custom_rule_source_path: Some("/tmp/codex/rules".to_string()),
                custom_global_rule_target: Some("/tmp/outside/AGENTS.md".to_string()),
                shared_skill_direct_read: None,
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("my-agent", &base, &config);
        let rule_projections =
            project_capabilities("my-agent", ToolCapabilityModule::Rules, &effective);

        let directory_projection = rule_projections
            .iter()
            .find(|projection| projection.evidence.id == "user-configured-rule-source-directory")
            .expect("expected user-configured directory rule source");
        assert_eq!(
            directory_projection.source_role,
            ToolCapabilitySourceRole::RuleNativeFileSource
        );
        assert_eq!(
            directory_projection.evidence.source_path,
            "/tmp/codex/rules"
        );
        assert!(directory_projection.allows(&ToolCapabilityAction::Create));
        assert!(!directory_projection.allows(&ToolCapabilityAction::Inject));
        assert!(effective.iter().any(|capability| {
            capability.id == "user-configured-global-rule-target"
                && capability.source_path == "/tmp/outside/AGENTS.md"
        }));
        assert!(effective.iter().any(|capability| {
            capability.id == "global-rule" && capability.source_path == "/tmp/base/AGENTS.md"
        }));
    }

    #[test]
    fn user_configured_directory_rule_source_does_not_constrain_global_target() {
        let config = config_with_override(
            "my-agent",
            ToolCapabilityOverrides {
                custom_rule_source_type: Some("directory".to_string()),
                custom_rule_source_path: Some("/tmp/codex/rules".to_string()),
                custom_global_rule_target: Some("/tmp/codex/rules-sibling/AGENTS.md".to_string()),
                shared_skill_direct_read: None,
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("my-agent", &[], &config);

        assert!(effective.iter().any(|capability| {
            capability.id == "user-configured-global-rule-target"
                && capability.source_path == "/tmp/codex/rules-sibling/AGENTS.md"
        }));
    }

    #[test]
    fn shared_skill_true_override_enables_readable_shared_projection() {
        let base = vec![shared_skill_capability(ToolCapabilityAccess::Unknown)];
        let config = config_with_override(
            "my-agent",
            ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: None,
                shared_skill_direct_read: Some(true),
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("my-agent", &base, &config);
        let skill_projections =
            project_capabilities("my-agent", ToolCapabilityModule::Skills, &effective);
        let shared_projection = skill_projections
            .iter()
            .find(|projection| {
                projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
            })
            .expect("expected shared Skill projection");

        assert_eq!(shared_projection.exclusion_reason, None);
        assert!(shared_projection.allows(&ToolCapabilityAction::View));
        assert_eq!(
            shared_projection.evidence.source_confidence,
            ToolCapabilitySourceConfidence::UserConfigured
        );
        assert_eq!(base[0].access, ToolCapabilityAccess::Unknown);
    }

    #[test]
    fn user_configured_tool_skill_directory_enables_deployable_projection() {
        let mut config = AppConfig::default();
        config.tool_paths.insert(
            "my-agent".to_string(),
            ToolPaths {
                config_dir: String::new(),
                skills_dir: "/tmp/custom-claude-skills".to_string(),
            },
        );

        let effective = resolve_effective_capabilities("my-agent", &[], &config);
        let skill_projections =
            project_capabilities("my-agent", ToolCapabilityModule::Skills, &effective);
        let projection = skill_projections
            .iter()
            .find(|projection| {
                projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
            })
            .expect("expected user configured tool Skill directory");

        assert!(projection.allows(&ToolCapabilityAction::Install));
        assert!(projection.allows(&ToolCapabilityAction::Link));
        assert!(projection.allows(&ToolCapabilityAction::Uninstall));
        assert_eq!(
            projection.evidence.source_confidence,
            ToolCapabilitySourceConfidence::UserConfigured
        );
        assert_eq!(projection.evidence.source_path, "/tmp/custom-claude-skills");
    }

    #[test]
    fn user_configured_tool_skill_directory_does_not_mutate_compound_source() {
        let mut config = AppConfig::default();
        config.tool_paths.insert(
            "my-agent".to_string(),
            ToolPaths {
                config_dir: String::new(),
                skills_dir: "/tmp/custom-trae-cn-skills".to_string(),
            },
        );
        let base = vec![compound_skill_capability()];

        let effective = resolve_effective_capabilities("my-agent", &base, &config);
        let compound = effective
            .iter()
            .find(|capability| capability.id == "compound-skills")
            .expect("expected original compound source");
        assert_eq!(compound.access, ToolCapabilityAccess::Readable);
        assert_eq!(compound.source_path, "/tmp/product-managed-skills");
        assert!(!compound.supporting_sources.is_empty());

        let skill_projections =
            project_capabilities("my-agent", ToolCapabilityModule::Skills, &effective);
        let user_projection = skill_projections
            .iter()
            .find(|projection| projection.evidence.id == "user-configured-tool-skill-directory")
            .expect("expected independent user configured tool Skill directory");
        assert_eq!(
            user_projection.source_role,
            ToolCapabilitySourceRole::SkillToolDirectory
        );
        assert!(user_projection.allows(&ToolCapabilityAction::Install));
        assert_eq!(
            user_projection.evidence.source_path,
            "/tmp/custom-trae-cn-skills"
        );
    }

    #[test]
    fn shared_skill_false_override_closes_certified_shared_projection() {
        let base = vec![shared_skill_capability(ToolCapabilityAccess::ReadOnly)];
        let config = config_with_override(
            "my-agent",
            ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: None,
                shared_skill_direct_read: Some(false),
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("my-agent", &base, &config);
        let skill_projections =
            project_capabilities("my-agent", ToolCapabilityModule::Skills, &effective);
        let shared_projection = skill_projections
            .iter()
            .find(|projection| {
                projection.source_role == ToolCapabilitySourceRole::SkillNonActionableEvidence
            })
            .expect("expected disabled shared Skill projection");

        assert_eq!(
            shared_projection.evidence.access,
            ToolCapabilityAccess::Unsupported
        );
        assert!(!shared_projection.allows(&ToolCapabilityAction::View));
        assert_eq!(
            shared_projection.evidence.source_confidence,
            ToolCapabilitySourceConfidence::UserConfigured
        );
        assert_eq!(base[0].access, ToolCapabilityAccess::ReadOnly);
    }

    #[test]
    fn empty_override_returns_to_certified_projection() {
        let base = vec![shared_skill_capability(ToolCapabilityAccess::ReadOnly)];
        let config = config_with_override(
            "codex",
            ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: Some("  ".to_string()),
                shared_skill_direct_read: None,
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("codex", &base, &config);

        assert_eq!(effective, base);
        assert!(config.tool_capability_overrides.is_empty());
    }

    #[test]
    fn legacy_alias_override_is_resolved_by_canonical_tool_id() {
        let base = vec![shared_skill_capability(ToolCapabilityAccess::ReadOnly)];
        let config = config_with_override(
            "claude_code",
            ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: Some("/tmp/claude/CUSTOM.md".to_string()),
                shared_skill_direct_read: Some(false),
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("claude_code", &base, &config);

        assert!(config.tool_capability_overrides.contains_key("claude-code"));
        assert!(effective
            .iter()
            .any(|capability| capability.id == "user-configured-global-rule-target"));
        // Only the global rule file can be chosen for a built-in agent.
        assert!(effective.iter().any(|capability| {
            capability.kind == ToolCapabilityKind::Skill
                && capability.scope == ToolCapabilityScope::Shared
                && capability.access == ToolCapabilityAccess::ReadOnly
        }));
    }

    #[test]
    fn mcp_and_config_paths_of_an_added_agent_project_as_writable_sources() {
        let config = config_with_override(
            "my-agent",
            ToolCapabilityOverrides {
                custom_mcp_config_path: Some("/tmp/custom/mcp.json".to_string()),
                custom_tool_config_path: Some("/tmp/custom/settings.toml".to_string()),
                ..Default::default()
            },
        );

        let effective = resolve_effective_capabilities("my-agent", &[], &config);
        let mcp_projections = project_capabilities("my-agent", ToolCapabilityModule::Mcp, &effective);
        let mcp_projection = mcp_projections
            .iter()
            .find(|projection| projection.evidence.id == "user-configured-mcp-config")
            .expect("expected custom MCP config projection");
        assert_eq!(
            mcp_projection.evidence.source_confidence,
            ToolCapabilitySourceConfidence::UserConfigured
        );
        assert!(mcp_projection.allows(&ToolCapabilityAction::Save));

        let config_projections =
            project_capabilities("my-agent", ToolCapabilityModule::OrdinaryConfig, &effective);
        let config_projection = config_projections
            .iter()
            .find(|projection| projection.evidence.id == "user-configured-tool-config")
            .expect("expected custom tool config projection");
        assert_eq!(
            config_projection.evidence.source_confidence,
            ToolCapabilitySourceConfidence::UserConfigured
        );
        assert!(config_projection.allows(&ToolCapabilityAction::Save));
    }
}
