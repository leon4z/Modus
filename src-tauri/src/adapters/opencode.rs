// Purpose: OpenCode adapter entry and runtime capability boundary.

use crate::adapters::ToolAdapter;
use crate::platform::tool_adapters::declared::{
    directory_diagnostics, existing_rule, file_diagnostics, native_user_source, resolve_home,
    DeclaredCapability, DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    runtime_action_gates, ToolCapabilityAccess, ToolCapabilityAction, ToolCapabilityFormat,
    ToolCapabilityKind, ToolCapabilityScope, ToolCapabilitySourceConfidence,
    ToolCapabilitySourceKind, ToolSourceDiagnosticState,
};
use crate::platform::tool_catalog::registry;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub(crate) const INSTRUCTION_CONFIGS: [&str; 2] = ["opencode.json", "opencode.jsonc"];

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    create_at(home, None)
}

/// OpenCode merges several files from one folder. `chosen` is the folder from Settings. An
/// unusable one lists none of its own files instead of falling back.
pub fn create_at(home: &Path, chosen: Option<&str>) -> Box<dyn ToolAdapter> {
    let definition = registry::definition("opencode").expect("missing OpenCode catalog definition");
    let default_dir = definition.config_dir.resolve_path(home);
    let dir = match chosen {
        Some(folder) => resolve_home(home, Some(OsStr::new(folder)), ".config/opencode"),
        None => Some(default_dir.clone()),
    };
    let mut adapter = DeclaredToolAdapter::new(
        definition.id,
        definition.name,
        definition.icon,
        dir.clone().unwrap_or_default(),
        capabilities(dir.as_deref()),
    )
    .with_default_config_dir(default_dir)
    .with_generic_skills(true)
    .with_mac_app(home, "ai.opencode.desktop", None)
    .with_detection_commands(&["opencode"]);
    if let Some(dir) = dir {
        let home = home.to_owned();
        adapter = adapter
            .with_existing_rules(move |dir| instruction_files(&home, dir))
            .with_skills_dir(dir.join("skills"));
    }
    Box::new(adapter)
}

fn capabilities(dir: Option<&Path>) -> Vec<DeclaredCapability> {
    let mut result = dir.map(own_capabilities).unwrap_or_default();
    result.extend([
        capability(
            "project-agents-md",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Project,
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityFormat::Markdown,
            PathBuf::from("AGENTS.md"),
            "AGENTS.md",
            file_diagnostics(),
            "OpenCode supports project AGENTS.md as rule context.",
            ToolCapabilitySourceConfidence::OfficialDocs,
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
            "OpenCode can consume shared Agent Skills from ~/.agents/skills; Skill management owns shared writes.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "OpenCode shared Skills directory",
                "~/.agents/skills",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                ],
            ),
        ),
    ]);
    result
}

fn own_capabilities(dir: &Path) -> Vec<DeclaredCapability> {
    let mut result = vec![
        capability(
            "global-rule",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            dir.join("AGENTS.md"),
            "AGENTS.md",
            file_diagnostics(),
            "OpenCode global AGENTS.md was verified locally through opencode run.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "OpenCode global AGENTS.md",
                "~/.config/opencode/AGENTS.md",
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
            "agent-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::SkillDirectory,
            dir.join("skills"),
            "Agent Skills",
            directory_diagnostics(),
            "OpenCode global Skills under ~/.config/opencode/skills were verified locally through debug skill and opencode run.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            runtime_action_gates(
                "OpenCode global Skills directory",
                "~/.config/opencode/skills",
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
    ];
    for (name, instructions_id) in INSTRUCTION_CONFIGS
        .into_iter()
        .zip(["json-instructions", "instructions-config"])
    {
        result.push(capability(
            instructions_id,
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityFormat::Jsonc,
            dir.join(format!("{name}#instructions")),
            "Instructions",
            file_diagnostics(),
            "OpenCode instructions are references, not a rule directory or injection target.",
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
            vec![],
        ));
    }
    // Legacy config.json is still managed by MCP and Config only.
    for (name, mcp_id, config_id) in [
        ("config.json", "legacy-mcp", "legacy-config"),
        ("opencode.json", "json-mcp", "json-config"),
        ("opencode.jsonc", "mcp-config", "ordinary-config"),
    ] {
        for (id, kind, suffix) in [
            (mcp_id, ToolCapabilityKind::Mcp, "#mcp"),
            (config_id, ToolCapabilityKind::OrdinaryConfig, ""),
        ] {
            result.push(capability(
                id,
                kind,
                ToolCapabilityScope::Global,
                ToolCapabilityAccess::Writable,
                ToolCapabilityFormat::Jsonc,
                dir.join(format!("{name}{suffix}")),
                name,
                file_diagnostics(),
                "OpenCode merges user configuration sources in order. Edits target one source.",
                ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
                runtime_action_gates(
                    "OpenCode user configuration",
                    &format!("~/.config/opencode/{name}{suffix}"),
                    &[
                        ToolCapabilityAction::View,
                        ToolCapabilityAction::Read,
                        ToolCapabilityAction::Diagnose,
                        ToolCapabilityAction::Edit,
                        ToolCapabilityAction::Save,
                    ],
                ),
            ));
        }
    }
    // V2 imports V1 settings once. Neither is a layer of the main config.
    for (id, file, label, format) in [
        (
            "opencode-cli",
            "cli.json",
            "V2 · cli.json",
            ToolCapabilityFormat::Json,
        ),
        (
            "opencode-tui-jsonc",
            "tui.jsonc",
            "V1 · tui.jsonc",
            ToolCapabilityFormat::Jsonc,
        ),
        (
            "opencode-tui",
            "tui.json",
            "V1 · tui.json",
            ToolCapabilityFormat::Jsonc,
        ),
    ] {
        result.push(native_user_source(
            id,
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            format,
            &dir.join(file),
            label,
            &[ToolCapabilityAction::Edit, ToolCapabilityAction::Save],
        ));
    }
    result
}

fn instruction_files(home: &Path, dir: &Path) -> Vec<crate::adapters::ToolCapability> {
    use crate::platform::config_writeback::Snapshot;
    use crate::platform::tool_capabilities::parse_json_value_for_format;
    use crate::platform::tool_catalog::availability;

    if !availability::is_available("opencode") || !Snapshot::is_direct(dir) {
        return vec![];
    }
    let protected = availability::ProtectedSources::current();
    let foreign = std::cell::LazyCell::new(|| availability::other_user_roots(home, "opencode"));
    let mut paths = std::collections::BTreeSet::new();
    for file in INSTRUCTION_CONFIGS {
        let source = dir.join(file);
        if !source
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
            || protected.blocks(&source, false)
        {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&source) else {
            continue;
        };
        let Ok(config) = parse_json_value_for_format(&ToolCapabilityFormat::Jsonc, &raw) else {
            continue;
        };
        let Some(entries) = config.get("instructions").and_then(|v| v.as_array()) else {
            continue;
        };
        for entry in entries.iter().filter_map(|v| v.as_str()) {
            // Relative entries depend on the active project. Never fetch URLs or
            // traverse a directory pattern while inspecting global instructions.
            let path = match entry.strip_prefix("~/") {
                Some(rel) if Path::new(rel).is_relative() => home.join(rel),
                _ => PathBuf::from(entry),
            };
            if !path.is_absolute()
                || !path.starts_with(home)
                || entry.contains(['#', '$', '\0'])
                || path
                    .components()
                    .any(|c| c == std::path::Component::ParentDir)
            {
                continue;
            }
            let Some(parent) = path.parent() else {
                continue;
            };
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !name.to_ascii_lowercase().ends_with(".md")
                || parent.to_string_lossy().contains(['*', '?', '['])
                || !Snapshot::is_direct(parent)
            {
                continue;
            }
            if !name.contains(['*', '?', '[']) {
                paths.insert(path);
                continue;
            }
            if parent == home || protected.blocks(parent, true) || foreign(parent, true) {
                continue;
            }
            let Ok(pattern) = glob::Pattern::new(name) else {
                continue;
            };
            let Ok(files) = std::fs::read_dir(parent) else {
                continue;
            };
            for f in files.flatten() {
                if f.file_name()
                    .to_str()
                    .is_some_and(|s| !s.starts_with('.') && pattern.matches(s))
                {
                    paths.insert(f.path());
                }
            }
        }
    }
    let Ok(canonical_home) = home.canonicalize() else {
        return vec![];
    };
    let mut seen = std::collections::BTreeSet::new();
    if let Ok(primary) = dir.join("AGENTS.md").canonicalize() {
        seen.insert(primary);
    }
    paths
        .into_iter()
        .filter_map(|path| {
            if !path.symlink_metadata().ok()?.is_file()
                || protected.blocks(&path, false)
                || foreign(&path, false)
            {
                return None;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if path.symlink_metadata().ok()?.nlink() != 1 {
                    return None;
                }
            }
            // Use the actual case on case-insensitive volumes, retaining the
            // original home prefix (macOS may expose it via /var).
            let real = path.canonicalize().ok()?;
            if !seen.insert(real.clone()) {
                return None;
            }
            let path = home.join(real.strip_prefix(&canonical_home).ok()?);
            let label = format!("~/{}", path.strip_prefix(home).ok()?.to_str()?);
            existing_rule(format!("instructions-{label}"), label, &path)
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
    #[test]
    fn referenced_rules_are_existing_local_files_rechecked_on_save() {
        use std::fs;
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let tool = super::create(home);
        let dir = home.join(".config/opencode");
        let rules = home.join("rules");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&rules).unwrap();
        let a = rules.join("a.md");
        let b = rules.join("b.md");
        fs::write(&a, "first").unwrap();
        fs::write(&b, "second").unwrap();
        fs::write(rules.join("other.txt"), "skip").unwrap();
        fs::write(home.join("skip.md"), "skip").unwrap();
        fs::hard_link(home.join("skip.md"), rules.join("alias.md")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&b, rules.join("0-linked.md")).unwrap();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::write(home.join(".claude/CLAUDE.md"), "private").unwrap();
        fs::write(
            dir.join("opencode.json"),
            r#"{"instructions":["~/.claude/CLAUDE.md","~/rules/A.md"]}"#,
        )
        .unwrap();
        let config = dir.join("opencode.jsonc");
        fs::write(
            &config,
            format!(
                r#"{{// comment
            "instructions":["~/rules/a.md", "{}/*.md", "skip.md", "~/rules/../skip.md",
                "https://example.invalid/ignore.md","~/rules/other.txt","~/rules/missing.md"],}}"#,
                rules.display()
            ),
        )
        .unwrap();
        let found = tool.read_rules().unwrap();
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().any(|r| r.content == "second"));
        assert!(tool
            .write_rule(rules.join("missing.md").to_str().unwrap(), "no")
            .is_err());
        tool.write_rule(a.to_str().unwrap(), "updated").unwrap();
        assert_eq!(fs::read_to_string(&a).unwrap(), "updated");
        assert_eq!(fs::read_to_string(&b).unwrap(), "second");
        fs::write(&config, "{}").unwrap();
        fs::remove_file(dir.join("opencode.json")).unwrap();
        assert!(tool.read_rules().unwrap().is_empty());
        assert!(tool.write_rule(a.to_str().unwrap(), "stale").is_err());
        assert_eq!(fs::read_to_string(a).unwrap(), "updated");
    }

    use super::*;
    use crate::platform::tool_capabilities::capability_projections::{
        project_capabilities, ToolCapabilityAction as ProjectedAction,
        ToolCapabilityExclusionReason, ToolCapabilityModule, ToolCapabilitySourceRole,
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
            project_capabilities("opencode", ToolCapabilityModule::Rules, &capabilities);
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleGlobalTarget
                && projection.allows(&ProjectedAction::Inject)
                && projection.evidence.source_path == "/Users/example/.config/opencode/AGENTS.md"
        }));

        let instructions_projection = rule_projections
            .iter()
            .find(|projection| projection.evidence.id == "instructions-config")
            .expect("OpenCode instructions projection");
        assert_eq!(
            instructions_projection.source_role,
            ToolCapabilitySourceRole::RuleNonActionableEvidence
        );
        assert_eq!(
            instructions_projection.exclusion_reason,
            Some(ToolCapabilityExclusionReason::UnsupportedFormat)
        );
        for action in [
            ProjectedAction::Create,
            ProjectedAction::Edit,
            ProjectedAction::Save,
            ProjectedAction::Inject,
        ] {
            assert!(!instructions_projection.allows(&action));
        }

        let skill_projections =
            project_capabilities("opencode", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
        }));
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ProjectedAction::View)
        }));

        let mcp_projections =
            project_capabilities("opencode", ToolCapabilityModule::Mcp, &capabilities);
        assert!(mcp_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::McpGlobalConfig
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/.config/opencode/opencode.jsonc#mcp"
        }));

        let settings_projections = project_capabilities(
            "opencode",
            ToolCapabilityModule::OrdinaryConfig,
            &capabilities,
        );
        assert!(settings_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::OrdinaryConfigFile
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/.config/opencode/opencode.jsonc"
        }));
    }
}
