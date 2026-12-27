// Purpose: Pi Agent adapter entry and runtime capability boundary.

use crate::adapters::{
    adapter_can_write_path, discover_rule_sources_for_adapter, RuleSource, ToolAdapter,
    ToolCapability, ToolCapabilityAccess, ToolCapabilityAction, ToolCapabilityActionEvidence,
    ToolCapabilityFormat, ToolCapabilityKind, ToolCapabilityScope, ToolCapabilitySourceConfidence,
    ToolCapabilitySourceKind, ToolCapabilitySupportingSource, ToolCapabilitySupportingSourceRole,
    ToolSourceDiagnosticState,
};
use crate::platform::tool_adapters::declared::{directory_diagnostics, file_diagnostics};
use crate::platform::tool_adapters::{command_exists, is_executable_file, Folders, ToolPresence};
use crate::platform::tool_capabilities::runtime_action_gates;
use crate::platform::tool_catalog::registry;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub struct PiAgentAdapter {
    home: PathBuf,
    config_dir: PathBuf,
    folders: Folders,
}

impl PiAgentAdapter {
    fn new(home: PathBuf, config_dir: PathBuf) -> Self {
        Self { home, config_dir, folders: Folders::default() }
    }
}

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    let definition = registry::definition("pi-agent").expect("missing Pi Agent catalog definition");
    Box::new(PiAgentAdapter::new(
        home.to_path_buf(),
        definition.config_dir.resolve_path(home),
    ))
}

impl ToolAdapter for PiAgentAdapter {
    fn id(&self) -> &str {
        "pi-agent"
    }

    fn name(&self) -> &str {
        "Pi Agent"
    }

    fn icon(&self) -> &str {
        "pi-agent"
    }

    fn config_dir(&self) -> PathBuf {
        self.folders.path(&self.config_dir)
    }

    fn default_config_dir(&self) -> PathBuf {
        self.config_dir.clone()
    }

    fn follow_folders(&mut self, folders: Folders) {
        self.folders = folders;
    }

    fn detect(&self) -> bool {
        self.presence().detected
    }

    fn presence(&self) -> ToolPresence {
        pi_presence(pi_cli_detected())
    }

    fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
        discover_rule_sources_for_adapter(self.id(), &self.capabilities())
    }

    fn write_rule(&self, path: &str, content: &str) -> Result<(), String> {
        let target = PathBuf::from(shellexpand::tilde(path).to_string());
        if !adapter_can_write_path(self, ToolCapabilityKind::Rule, &target) {
            return Err("Rule writing is not enabled for this Pi Agent target".to_string());
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(target, content).map_err(|error| error.to_string())
    }

    fn skills_dir(&self) -> Option<PathBuf> {
        Some(self.folders.usable(&self.config_dir)?.join("skills"))
    }

    fn supports_generic_skills(&self) -> bool {
        true
    }

    fn allow_external_generic_symlink(&self) -> bool {
        true
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        let dir = self.folders.usable(&self.config_dir);
        dir.map(|dir| capabilities(&self.home, &dir)).unwrap_or_default()
    }
}

fn pi_cli_detected() -> bool {
    command_exists("pi")
        || ["/opt/homebrew/bin/pi", "/usr/local/bin/pi"]
            .iter()
            .any(|path| is_executable_file(Path::new(path)))
}

fn pi_presence(cli_detected: bool) -> ToolPresence {
    ToolPresence::from_presence(false, cli_detected)
}

fn capabilities(home: &Path, config_dir: &Path) -> Vec<ToolCapability> {
    let settings_path = config_dir.join("settings.json");
    let mut capabilities = vec![
        capability(
            "global-rule",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            config_dir.join("AGENTS.md"),
            "AGENTS.md",
            file_diagnostics(),
            "Pi Agent loads ~/.pi/agent/AGENTS.md as user-level global instruction context.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            runtime_action_gates(
                "Pi Agent global instructions",
                "~/.pi/agent/AGENTS.md",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Create,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                    ToolCapabilityAction::Inject,
                ],
            ),
        ),
        capability(
            "claude-fallback-rule",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            config_dir.join("CLAUDE.md"),
            "CLAUDE.md",
            file_diagnostics(),
            "Pi Agent uses this existing file only when AGENTS.md is absent. Modus does not create or inject it.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            runtime_action_gates(
                "Pi Agent CLAUDE.md fallback instructions",
                "~/.pi/agent/CLAUDE.md",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
        capability(
            "system-prompt",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            config_dir.join("SYSTEM.md"),
            "SYSTEM.md · system prompt",
            file_diagnostics(),
            "Pi Agent treats this existing file as a system prompt replacement, separate from ordinary instruction rules.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            runtime_action_gates(
                "Pi Agent SYSTEM.md system prompt",
                "~/.pi/agent/SYSTEM.md",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
        capability(
            "system-prompt-append",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            config_dir.join("APPEND_SYSTEM.md"),
            "APPEND_SYSTEM.md · system prompt",
            file_diagnostics(),
            "Pi Agent appends this existing file to its system prompt, separate from ordinary instruction rules.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            runtime_action_gates(
                "Pi Agent APPEND_SYSTEM.md system prompt",
                "~/.pi/agent/APPEND_SYSTEM.md",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
        capability(
            "rule-directory",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Unsupported,
            ToolCapabilityFormat::Unknown,
            PathBuf::new(),
            "Rule Directory",
            vec![ToolSourceDiagnosticState::Unsupported],
            "No global/user-level Pi Agent rule directory is certified; Modus must not invent ~/.pi/agent/rules.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            vec![],
        ),
        capability(
            "shared-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Shared,
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityFormat::SkillDirectory,
            crate::platform::env::generic_skills_dir(),
            "Shared Skills",
            directory_diagnostics(),
            "Pi Agent discovers shared personal Skills from ~/.agents/skills; Skill management owns shared writes.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            runtime_action_gates(
                "Pi Agent shared Skills directory",
                "~/.agents/skills",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                ],
            ),
        ),
        capability(
            "agent-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::SkillDirectory,
            config_dir.join("skills"),
            "Agent Skills",
            directory_diagnostics(),
            "Pi Agent discovers Pi-owned user Skills from ~/.pi/agent/skills.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            runtime_action_gates(
                "Pi Agent user Skills directory",
                "~/.pi/agent/skills",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                    ToolCapabilityAction::Install,
                    ToolCapabilityAction::Copy,
                    ToolCapabilityAction::Uninstall,
                    ToolCapabilityAction::Delete,
                    ToolCapabilityAction::Link,
                ],
            ),
        ),
    ];

    for (id, kind, path, name, notes) in [
        (
            "pi-mcp-config",
            ToolCapabilityKind::Mcp,
            config_dir.join("mcp.json"),
            "Pi MCP configuration",
            "Pi reads the user mcpServers map without loading extensions.",
        ),
        (
            "ordinary-settings",
            ToolCapabilityKind::OrdinaryConfig,
            settings_path.clone(),
            "Settings",
            "Pi user settings are independent of MCP, model definitions and credentials.",
        ),
    ] {
        let actions = runtime_action_gates(
            name,
            &path.to_string_lossy(),
            &[
                ToolCapabilityAction::View,
                ToolCapabilityAction::Read,
                ToolCapabilityAction::Diagnose,
                ToolCapabilityAction::Edit,
                ToolCapabilityAction::Save,
            ],
        );
        capabilities.push(capability(
            id,
            kind,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Json,
            path,
            name,
            file_diagnostics(),
            notes,
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![],
            actions,
        ));
    }

    // Only the optional extension uses the shared file. Never merge it into Pi's user file.
    if pi_mcp_adapter_configured(&settings_path) {
        capabilities.push(capability(
            "shared-mcp-config",
            ToolCapabilityKind::Mcp,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityFormat::Json,
            home.join(".config/mcp/mcp.json"),
            "Shared MCP (pi-mcp-adapter)",
            file_diagnostics(),
            "Shared configuration for the optional pi-mcp-adapter extension.",
            ToolCapabilitySourceConfidence::OfficialDocs,
            ToolCapabilitySourceKind::FeatureSource,
            None,
            vec![settings_supporting_source(&settings_path)],
            runtime_action_gates(
                "Shared MCP",
                "~/.config/mcp/mcp.json",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                ],
            ),
        ));
    }
    capabilities
}

fn settings_supporting_source(settings_path: &Path) -> ToolCapabilitySupportingSource {
    ToolCapabilitySupportingSource {
        id: "pi-agent-settings".to_string(),
        role: ToolCapabilitySupportingSourceRole::Settings,
        source_path: settings_path.to_string_lossy().to_string(),
        format: ToolCapabilityFormat::Json,
        required: true,
        diagnostics: file_diagnostics(),
        notes: "The package declaration identifies the optional shared MCP source.".to_string(),
    }
}

fn capability(
    id: &'static str,
    kind: ToolCapabilityKind,
    scope: ToolCapabilityScope,
    access: ToolCapabilityAccess,
    format: ToolCapabilityFormat,
    source_path: PathBuf,
    label: &'static str,
    diagnostics: Vec<ToolSourceDiagnosticState>,
    notes: &'static str,
    source_confidence: ToolCapabilitySourceConfidence,
    source_kind: ToolCapabilitySourceKind,
    primary_config_dir: Option<String>,
    supporting_sources: Vec<ToolCapabilitySupportingSource>,
    action_evidence: Vec<ToolCapabilityActionEvidence>,
) -> ToolCapability {
    ToolCapability {
        id: id.to_string(),
        kind,
        scope,
        access,
        format,
        source_path: source_path.to_string_lossy().to_string(),
        label: label.to_string(),
        diagnostics,
        source_confidence,
        notes: notes.to_string(),
        source_kind,
        primary_config_dir,
        supporting_sources,
        action_evidence,
    }
}

fn pi_mcp_adapter_configured(settings_path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(settings_path) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<Value>(&content) else {
        return false;
    };
    let Some(packages) = value
        .get("packages")
        .and_then(|packages| packages.as_array())
    else {
        return false;
    };
    packages.iter().filter_map(package_source).any(|source| {
        let package = source.trim().trim_end_matches('/');
        let package = package.rsplit('/').next().unwrap_or(package);
        let package = package.strip_prefix("npm:").unwrap_or(package);
        matches!(
            package.split('@').next(),
            Some("pi-mcp-adapter" | "pi-mcp-adapter.git")
        )
    })
}

fn package_source(package: &Value) -> Option<&str> {
    package
        .as_str()
        .or_else(|| package.get("source").and_then(|source| source.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool_capabilities::capability_projections::{
        project_capabilities, ToolCapabilityAction as ProjectedAction,
        ToolCapabilityExclusionReason, ToolCapabilityModule, ToolCapabilitySourceRole,
    };

    #[test]
    fn presence_is_cli_only() {
        let detected = pi_presence(true);
        assert!(detected.detected);
        assert!(!detected.app_detected);
        assert!(detected.cli_detected);
        assert_eq!(detected.label, "CLI");

        let missing = pi_presence(false);
        assert!(!missing.detected);
        assert!(!missing.app_detected);
        assert!(!missing.cli_detected);
        assert_eq!(missing.label, "");
    }

    #[test]
    fn runtime_capabilities_expose_native_mcp_and_settings_without_packages() {
        let tmp = tempfile::tempdir().unwrap();

        let adapter = create(tmp.path());
        let capabilities = adapter.capabilities();

        assert!(capabilities
            .iter()
            .filter(|capability| !capability.action_evidence.is_empty())
            .all(|capability| capability
                .action_evidence
                .iter()
                .all(|evidence| evidence.version.is_none() && evidence.verified_at.is_none())));

        let rule_projections =
            project_capabilities("pi-agent", ToolCapabilityModule::Rules, &capabilities);
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleGlobalTarget
                && projection.allows(&ProjectedAction::Inject)
                && projection
                    .evidence
                    .source_path
                    .ends_with(".pi/agent/AGENTS.md")
        }));
        let rule_directory = rule_projections
            .iter()
            .find(|projection| projection.evidence.id == "rule-directory")
            .expect("Pi Agent Rule Directory evidence");
        assert_eq!(
            rule_directory.source_role,
            ToolCapabilitySourceRole::RuleNonActionableEvidence
        );
        assert_eq!(
            rule_directory.exclusion_reason,
            Some(ToolCapabilityExclusionReason::Unsupported)
        );

        let skill_projections =
            project_capabilities("pi-agent", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
                && projection
                    .evidence
                    .source_path
                    .ends_with(".pi/agent/skills")
        }));
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ProjectedAction::View)
        }));

        for (module, id, file) in [
            (ToolCapabilityModule::Mcp, "pi-mcp-config", "mcp.json"),
            (
                ToolCapabilityModule::OrdinaryConfig,
                "ordinary-settings",
                "settings.json",
            ),
        ] {
            let projections = project_capabilities("pi-agent", module, &capabilities);
            let source = projections.iter().find(|p| p.evidence.id == id).unwrap();
            assert!(source.evidence.supporting_sources.is_empty());
            assert_eq!(
                Path::new(&source.evidence.source_path),
                tmp.path().join(".pi/agent").join(file)
            );
            assert!(source.allows(&ProjectedAction::View));
            assert!(source.allows(&ProjectedAction::Edit));
            assert!(source.allows(&ProjectedAction::Save));
            assert!(!source.allows(&ProjectedAction::Create));
        }
    }

    #[test]
    fn fallback_and_system_prompt_files_are_existing_only_rule_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join(".pi/agent");
        std::fs::create_dir_all(&config).unwrap();
        for name in ["AGENTS.md", "CLAUDE.md", "SYSTEM.md", "APPEND_SYSTEM.md"] {
            std::fs::write(config.join(name), name).unwrap();
        }
        let adapter = create(tmp.path());
        let rules = adapter.read_rules().unwrap();

        assert_eq!(rules.len(), 4);
        assert!(rules.iter().any(|rule| rule.label == "CLAUDE.md"));
        assert!(rules
            .iter()
            .any(|rule| rule.label == "SYSTEM.md · system prompt"));
        assert!(rules
            .iter()
            .any(|rule| rule.label == "APPEND_SYSTEM.md · system prompt"));

        std::fs::remove_file(config.join("CLAUDE.md")).unwrap();
        assert!(adapter
            .write_rule(config.join("CLAUDE.md").to_str().unwrap(), "new")
            .is_err());
        assert!(adapter
            .write_rule(config.join("AGENTS.md").to_str().unwrap(), "updated")
            .is_ok());
    }
}
