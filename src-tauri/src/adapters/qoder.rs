// Purpose: Qoder adapter entry and runtime capability boundary.

use crate::adapters::ToolAdapter;
use crate::platform::tool_adapters::declared::{
    directory_diagnostics, existing_rule, file_diagnostics, ide_settings, native_user_source,
    DeclaredCapability, DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    runtime_action_gates, ToolCapabilityAccess, ToolCapabilityAction, ToolCapabilityFormat,
    ToolCapabilityKind, ToolCapabilityScope, ToolCapabilitySourceConfidence,
    ToolCapabilitySourceKind, ToolSourceDiagnosticState,
};
use crate::platform::tool_catalog::registry;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    regional(home, "qoder", "Qoder", "com.qoder.app", "com.qoder.ide")
}

pub(super) fn regional(
    home: &Path,
    id: &str,
    ide_folder: &str,
    app: &'static str,
    ide: &'static str,
) -> Box<dyn ToolAdapter> {
    let definition = registry::definition(id).expect("missing Qoder catalog definition");
    let root = definition.config_dir.resolve_path(home);
    Box::new(
        DeclaredToolAdapter::new(
            definition.id,
            definition.name,
            definition.icon,
            root.clone(),
            capabilities(home, &root, ide_folder),
        )
        .with_existing_rules(qoder_existing_context_rules)
        .with_skills_dir(root.join("skills"))
        .with_generic_skills(true)
        .with_mac_app(home, app, None)
        .with_mac_ide(home, ide, None)
        .with_cli_probe(if id == "qoder-cn" {
            || has_cli("qodercn", "qoderclicn", crate::platform::tool_adapters::command_search_paths())
        } else {
            || has_cli("qoder", "qodercli", crate::platform::tool_adapters::command_search_paths())
        }),
    )
}

// Qoder's IDE installs a shell bridge under the same short name as the CLI.
// Follow symlinks without launching either program or counting the IDE twice.
fn has_cli(short: &str, binary: &str, mut dirs: impl Iterator<Item = PathBuf>) -> bool {
    use crate::platform::tool_adapters::is_executable_file;
    dirs.any(|dir| {
        [short, binary].iter().any(|name| {
            let path = dir.join(name);
            is_executable_file(&path) && path.canonicalize().is_ok_and(|real| {
                !real.ancestors().any(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
            })
        })
    })
}

fn capabilities(home: &Path, root: &Path, ide_folder: &str) -> Vec<DeclaredCapability> {
    vec![
        ide_settings(home, ide_folder),
        capability(
            "global-rule",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            root.join("AGENTS.md"),
            "AGENTS.md",
            file_diagnostics(),
            "Qoder App and CLI share user-level AGENTS.md by default.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "Qoder global AGENTS.md",
                &root.join("AGENTS.md").to_string_lossy(),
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
            "project-agents-md",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Project,
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityFormat::Markdown,
            PathBuf::from("AGENTS.md"),
            "Project AGENTS.md",
            file_diagnostics(),
            "Qoder CLI documents project AGENTS.md; Modus does not write project sources.",
            ToolCapabilitySourceConfidence::OfficialDocs,
            vec![],
        ),
        capability(
            "qoder-user-rules",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Mdc,
            root.join("rules"),
            "User rules",
            directory_diagnostics(),
            "The regional rules directory contains user-level Markdown and MDC files.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "Qoder user rules directory",
                &root.join("rules").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Create,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                    ToolCapabilityAction::Delete,
                ],
            ),
        ),
        capability(
            "agent-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::SkillDirectory,
            root.join("skills"),
            "Agent Skills",
            directory_diagnostics(),
            "Qoder uses the regional user-level skills directory.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "Qoder user Skills directory",
                &root.join("skills").to_string_lossy(),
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
                ],
            ),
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
            "Qoder CLI can consume shared Agent Skills; Skill management owns shared writes.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "Qoder shared Skills directory",
                "~/.agents/skills",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                ],
            ),
        ),
        native_user_source(
            "qoder-cli-mcp",
            ToolCapabilityKind::Mcp,
            ToolCapabilityScope::Global,
            ToolCapabilityFormat::Jsonc,
            &root.join("settings.json#mcpServers"),
            "APP / CLI · settings.json",
            &[ToolCapabilityAction::Edit, ToolCapabilityAction::Save],
        ),
        capability(
            "mcp-config",
            ToolCapabilityKind::Mcp,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Json,
            root.join("mcp.json"),
            "IDE · mcp.json",
            file_diagnostics(),
            "The IDE reads its own mcp.json in the regional user directory.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "Qoder GUI MCP configuration",
                &root.join("mcp.json").to_string_lossy(),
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
            "ordinary-settings",
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Jsonc,
            root.join("settings.json"),
            "APP / CLI · settings.json",
            file_diagnostics(),
            "Qoder App and CLI share regional settings.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "Qoder settings",
                &root.join("settings.json").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
    ]
}

pub(crate) fn qoder_context_file_names(
    config_dir: &Path,
    user_source_enabled: bool,
) -> Vec<String> {
    read_context(config_dir, user_source_enabled).0
}

// Preserve safe discoveries while keeping ambiguous lists out of automatic injection.
pub(crate) fn read_context(config_dir: &Path, user_source_enabled: bool) -> (Vec<String>, bool) {
    // user_source_enabled comes from the runtime's settingSources startup
    // option. It is intentionally not inferred from the persistent settings.
    if !user_source_enabled || !crate::platform::config_writeback::Snapshot::is_direct(config_dir) {
        return (vec![], false);
    }
    let settings = config_dir.join("settings.json");
    let value = match fs::symlink_metadata(&settings) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Ok(metadata) if metadata.is_file() && metadata.len() <= 4 * 1024 * 1024 => {
            let Ok(content) = fs::read_to_string(settings) else {
                return (vec![], false);
            };
            let Ok(value) = crate::platform::tool_capabilities::parse_json_value_for_format(
                &ToolCapabilityFormat::Jsonc,
                &content,
            ) else {
                return (vec![], false);
            };
            Some(value)
        }
        _ => return (vec![], false),
    };
    let configured = value
        .as_ref()
        .and_then(|root| root.get("context"))
        .and_then(|context| context.get("fileName"));
    let candidates: Vec<&str> = match configured {
        Some(serde_json::Value::String(name)) => vec![name],
        Some(serde_json::Value::Array(names)) => {
            names.iter().filter_map(serde_json::Value::as_str).collect()
        }
        None => vec!["AGENTS.md"],
        Some(_) => return (vec![], false),
    };
    let count = configured
        .and_then(serde_json::Value::as_array)
        .map_or(1, Vec::len);
    let mut seen = HashSet::new();
    let names: Vec<_> = candidates
        .into_iter()
        .map(str::trim)
        .filter(|name| {
            let path = Path::new(name);
            !name.is_empty()
                && name.len() <= 255
                && !name.chars().any(char::is_control)
                && !name.contains(['#', '*', '?', '[', ']', '$', '/', '\\'])
                && path.file_name().is_some_and(|file| file == *name)
                && path.extension().is_some_and(|extension| extension == "md")
        })
        .filter(|name| seen.insert(name.to_string()))
        .take(16)
        .map(str::to_string)
        .collect();
    let complete = !names.is_empty() && names.len() == count;
    (names, complete)
}

fn qoder_existing_context_rules(config_dir: &Path) -> Vec<crate::adapters::ToolCapability> {
    qoder_context_file_names(config_dir, true)
        .into_iter()
        .filter(|name| name != "AGENTS.md")
        .filter_map(|name| {
            existing_rule(
                format!("qoder-context-{name}"),
                format!("APP / CLI · {name}"),
                &config_dir.join(name),
            )
        })
        .collect()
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
    action_evidence: Vec<crate::platform::tool_capabilities::ToolCapabilityActionEvidence>,
) -> DeclaredCapability {
    DeclaredCapability {
        id,
        kind,
        scope,
        access,
        format,
        source_path: source_path.to_string_lossy().to_string(),
        label,
        diagnostics,
        source_confidence,
        notes,
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool_capabilities::capability_projections::{
        project_capabilities, ToolCapabilityAction as ProjectedAction, ToolCapabilityModule,
        ToolCapabilitySourceRole,
    };

    #[test]
    fn runtime_capabilities_are_adapter_owned_and_snapshot_free() {
        let adapter = create(Path::new("/Users/example"));
        let capabilities = adapter.capabilities();

        assert!(capabilities
            .iter()
            .filter(|capability| !capability.action_evidence.is_empty())
            .all(|capability| capability
                .action_evidence
                .iter()
                .all(|evidence| evidence.version.is_none() && evidence.verified_at.is_none())));

        let rule_projections =
            project_capabilities("qoder", ToolCapabilityModule::Rules, &capabilities);
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleGlobalTarget
                && projection.allows(&ProjectedAction::Inject)
                && projection.evidence.source_path == "/Users/example/.qoder/AGENTS.md"
        }));
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleProjectSource
                && projection.evidence.source_path == "AGENTS.md"
        }));
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleNativeFileSource
                && projection.allows(&ProjectedAction::Create)
                && !projection.allows(&ProjectedAction::Inject)
                && projection.evidence.source_path == "/Users/example/.qoder/rules"
        }));

        let skill_projections =
            project_capabilities("qoder", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
        }));
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ProjectedAction::View)
        }));

        let mcp_projections =
            project_capabilities("qoder", ToolCapabilityModule::Mcp, &capabilities);
        assert!(mcp_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::McpGlobalConfig
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/.qoder/mcp.json"
        }));

        let settings_projections =
            project_capabilities("qoder", ToolCapabilityModule::OrdinaryConfig, &capabilities);
        assert!(settings_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::OrdinaryConfigFile
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == "/Users/example/.qoder/settings.json"
        }));
    }

    #[test]
    fn context_file_names_are_bounded_to_user_config_files_and_can_be_disabled() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join(".qoder");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(
            config_dir.join("settings.json"),
            r#"{"context":{"fileName":["QODER.md","TEAM.md","QODER.md","../PRIVATE.md","bad.txt"]}}"#,
        )
        .unwrap();
        std::fs::write(config_dir.join("QODER.md"), "custom").unwrap();

        assert_eq!(
            qoder_context_file_names(&config_dir, true),
            vec!["QODER.md", "TEAM.md"]
        );
        assert!(qoder_context_file_names(&config_dir, false).is_empty());
        std::fs::write(config_dir.join("settings.json"), "{invalid").unwrap();
        assert!(qoder_context_file_names(&config_dir, true).is_empty());
        std::fs::write(
            config_dir.join("settings.json"),
            r#"{"context":{"fileName":"QODER.md"}}"#,
        )
        .unwrap();
        let adapter = create(tmp.path());
        let rules = adapter.read_rules().unwrap();
        assert!(rules.iter().any(|rule| rule.label == "APP / CLI · QODER.md"));
        assert!(!rules.iter().any(|rule| rule.path.contains("PRIVATE.md")));
    }

    #[cfg(unix)]
    #[test]
    fn context_files_reject_linked_configuration_roots() {
        let tmp = tempfile::tempdir().unwrap();
        let actual = tmp.path().join("actual");
        std::fs::create_dir_all(&actual).unwrap();
        std::fs::write(
            actual.join("settings.json"),
            r#"{"context":{"fileName":"QODER.md"}}"#,
        )
        .unwrap();
        std::os::unix::fs::symlink(&actual, tmp.path().join(".qoder")).unwrap();

        assert!(qoder_context_file_names(&tmp.path().join(".qoder"), true).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn qoder_ide_shell_bridges_do_not_count_as_independent_clis() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        for (short, binary) in [("qoder", "qodercli"), ("qodercn", "qoderclicn")] {
            let launcher = tmp.path().join("IDE.app/Contents/Resources/app/bin").join(short);
            fs::create_dir_all(launcher.parent().unwrap()).unwrap();
            fs::write(&launcher, "launcher").unwrap();
            fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
            symlink(&launcher, bin.join(short)).unwrap();
            assert!(!has_cli(short, binary, std::iter::once(bin.clone())));
            fs::copy(launcher, bin.join(binary)).unwrap();
            assert!(has_cli(short, binary, std::iter::once(bin.clone())));
        }
    }

    #[test]
    fn qoder_user_rules_discover_markdown_and_mdc_recursively() {
        let tmp = tempfile::tempdir().unwrap();
        let rules = tmp.path().join(".qoder/rules/team");
        std::fs::create_dir_all(&rules).unwrap();
        std::fs::write(rules.join("always.md"), "md").unwrap();
        std::fs::write(rules.join("manual.mdc"), "mdc").unwrap();

        let discovered = create(tmp.path()).read_rules().unwrap();

        assert!(discovered.iter().any(|rule| rule.label == "always.md"));
        assert!(discovered.iter().any(|rule| rule.label == "manual.mdc"));
    }
}
