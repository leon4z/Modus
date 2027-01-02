// Purpose: OpenClaw tool adapter for paths, rules, skills, and MCP listings.

use super::{
    discover_rule_sources_for_adapter, RuleSource, ToolAdapter, ToolCapability, ToolCapabilityKind,
};
use crate::platform::tool_adapters::declared::{
    directory_diagnostics, existing_rule, file_diagnostics, write_registered_rule,
};
use crate::platform::tool_adapters::{command_exists, Folders, MacAppInventory, Member, ToolPresence};
use crate::platform::tool_capabilities::{
    runtime_action_gates, ToolCapabilityAccess, ToolCapabilityAction, ToolCapabilityActionEvidence,
    ToolCapabilityFormat, ToolCapabilityScope, ToolCapabilitySourceConfidence,
    ToolCapabilitySourceKind, ToolSourceDiagnosticState,
};
use crate::platform::tool_catalog::{registry, types::ToolDefinition};
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub struct OpenClawAdapter {
    home: PathBuf,
    folders: Folders,
    /// Only the files of this agent, out of those OpenClaw runs side by side.
    member: Option<Member>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenClawWorkspaceBinding {
    pub path: PathBuf,
    pub agent_ids: Vec<String>,
    pub is_default: bool,
    pub only_skills: Option<Vec<String>>,
}

impl OpenClawAdapter {
    pub fn new(home: PathBuf) -> Self {
        Self { home, folders: Folders::default(), member: None }
    }

    fn definition(&self) -> &'static ToolDefinition {
        registry::definition("openclaw").expect("missing OpenClaw catalog definition")
    }

    fn workspace_path(&self, raw: &str) -> Option<PathBuf> {
        let raw = raw.trim();
        if raw.contains(['#', '*', '$', '\0']) {
            return None;
        }
        let path = match raw.strip_prefix("~/") {
            Some(relative) if Path::new(relative).is_relative() => self.home.join(relative),
            _ => PathBuf::from(raw),
        };
        // lstat follows a directory link when the caller leaves a trailing slash.
        // Rebuild the path before inspecting each component, without resolving '..'.
        let path: PathBuf = path.components().collect();
        if !path.is_absolute()
            || path == self.home
            || !path.starts_with(&self.home)
            || path.components().any(|c| c == Component::ParentDir)
            || path
                .ancestors()
                .take_while(|p| *p != self.home)
                .any(Path::is_symlink)
        {
            return None;
        }
        Some(path)
    }

    // A workspace setting can point at an ordinary project. Only register existing
    // bootstrap files there, never a recursive directory or a new injection target.
    fn resolve_configured_workspace_bindings(&self) -> Vec<OpenClawWorkspaceBinding> {
        let root = self.config_dir();
        if root.is_symlink()
            || !crate::platform::tool_catalog::availability::is_available(self.id())
        {
            return vec![];
        }
        let standard = root.join("workspace");
        let path = root.join("openclaw.json");
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (!standard.is_symlink() && standard.is_dir())
                    .then_some(OpenClawWorkspaceBinding {
                        path: standard,
                        agent_ids: vec!["main".to_string()],
                        is_default: true,
                        only_skills: None,
                    })
                    .into_iter()
                    .collect();
            }
            Ok(meta) if meta.is_file() && meta.len() <= 4 * 1024 * 1024 => {}
            _ => return vec![],
        }
        let Ok(content) = fs::read_to_string(path) else {
            return vec![];
        };
        let Ok(config) = parse_config(&content) else {
            return vec![];
        };
        if config.get("$include").is_some() {
            return vec![];
        }
        let Some(agents) = config.get("agents") else {
            return (!standard.is_symlink() && standard.is_dir())
                .then_some(OpenClawWorkspaceBinding {
                    path: standard,
                    agent_ids: vec!["main".to_string()],
                    is_default: true,
                    only_skills: None,
                })
                .into_iter()
                .collect();
        };
        if !agents.is_object() || agents.get("$include").is_some() {
            return vec![];
        }
        let defaults = agents.get("defaults");
        if defaults.is_some_and(|d| !d.is_object() || d.get("$include").is_some()) {
            return vec![];
        }
        let configured_base = defaults.and_then(|d| d.get("workspace"));
        let base = configured_base
            .and_then(Value::as_str)
            .and_then(|raw| self.workspace_path(raw));
        let allowed = |row: Option<&Value>| -> Option<Vec<String>> {
            let names = row?.get("skills")?.as_array()?;
            Some(names.iter().filter_map(Value::as_str).map(str::to_string).collect())
        };
        let usual = allowed(defaults);
        let mut roots = std::collections::BTreeMap::<PathBuf, (Vec<String>, Option<Vec<String>>)>::new();
        let mut default = None;
        let mut add = |id: &str, row: &Value, primary: bool| {
            let id = id.trim().to_ascii_lowercase();
            if id.is_empty()
                || id.len() > 64
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                || !row.is_object()
                || row.get("$include").is_some()
            {
                return;
            }
            let path = match row.get("workspace") {
                Some(value) => value.as_str().and_then(|raw| self.workspace_path(raw)),
                None if primary && configured_base.is_none() => Some(standard.clone()),
                None if primary => base.clone(),
                None if configured_base.is_none() => Some(root.join(format!("workspace-{id}"))),
                None => base.as_ref().map(|dir| dir.join(&id)),
            };
            let Some(path) = path.filter(|p| p.is_dir() && !p.is_symlink()) else {
                return;
            };
            if primary {
                default = Some(path.clone());
            }
            // A list of its own replaces the usual one. Where agents share a workspace, a Skill
            // is only sure to work when each of them may use it.
            let only = allowed(Some(row)).or_else(|| usual.clone());
            let (ids, known) = roots.entry(path).or_default();
            ids.push(id);
            *known = match (known.take(), only) {
                (Some(known), Some(only)) => Some(known.into_iter().filter(|name| only.contains(name)).collect()),
                (known, only) => known.or(only),
            };
        };
        if let Some(entries) = agents.get("entries") {
            // Explicit ownership has no implicit first agent.
            let Some(entries) = entries.as_object() else {
                return vec![];
            };
            for (id, row) in entries {
                add(id, row, false);
            }
        } else {
            let rows = match agents.get("list") {
                Some(list) => {
                    let Some(list) = list.as_array() else {
                        return vec![];
                    };
                    list.as_slice()
                }
                None => &[],
            };
            let primary = rows
                .iter()
                .position(|row| row.get("default") == Some(&Value::Bool(true)))
                .unwrap_or(0);
            if rows.is_empty() {
                add("main", &serde_json::json!({}), true);
            }
            for (index, row) in rows.iter().enumerate() {
                if let Some(id) = row.get("id").and_then(Value::as_str) {
                    add(
                        id,
                        row,
                        index == primary && agents.get("ownership").is_none(),
                    );
                }
            }
        }
        roots
            .into_iter()
            .map(|(path, (mut agent_ids, only_skills))| {
                agent_ids.sort();
                OpenClawWorkspaceBinding {
                    is_default: default.as_ref() == Some(&path),
                    path,
                    agent_ids,
                    only_skills,
                }
            })
            .collect()
    }

    /// The agent that answers when nothing else is set up, by the settings of newer versions.
    fn system_agent(&self) -> Option<String> {
        let text = fs::read_to_string(self.config_dir().join("openclaw.json")).ok()?;
        let config = parse_config(&text).ok()?;
        let id = config.pointer("/agents/defaults/systemAgent/agentId")?.as_str()?;
        Some(id.trim().to_ascii_lowercase())
    }

    fn is_mine(&self, workspace: &Path) -> bool {
        self.member.as_ref().is_none_or(|member| member.root == workspace)
    }

    fn configured_workspaces(&self, capabilities: &mut Vec<ToolCapability>) -> Option<PathBuf> {
        let mut bindings = self.resolve_configured_workspace_bindings();
        bindings.retain(|binding| self.is_mine(&binding.path));
        for binding in &bindings {
            if capabilities.iter().any(|cap| {
                cap.kind == ToolCapabilityKind::Rule
                    && cap.format == ToolCapabilityFormat::Directory
                    && Path::new(&cap.source_path) == binding.path
            }) {
                continue;
            }
            for file in [
                "AGENTS.md",
                "SOUL.md",
                "TOOLS.md",
                "IDENTITY.md",
                "USER.md",
                "HEARTBEAT.md",
                "BOOTSTRAP.md",
            ] {
                capabilities.extend(existing_rule(
                    format!("agent-{}-{file}", binding.agent_ids[0]),
                    format!("{} · {file}", binding.agent_ids.join(", ")),
                    &binding.path.join(file),
                ));
            }
        }
        bindings
            .into_iter()
            .find(|binding| binding.is_default)
            .map(|binding| binding.path)
    }

    fn workspace_rule_dirs(&self) -> Vec<(String, PathBuf)> {
        let config_dir = self.config_dir();
        let mut dirs = vec![];
        if config_dir.is_symlink() {
            return dirs;
        }
        if let Ok(entries) = fs::read_dir(&config_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    continue;
                }
                let Some(name) = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                else {
                    continue;
                };
                if (name == "workspace" || name.starts_with("workspace-"))
                    && !name.contains(['#', '*'])
                {
                    dirs.push((name, path));
                }
            }
        }
        dirs.sort_by(|a, b| a.0.cmp(&b.0));
        dirs
    }
}

/// OpenClaw accepts JSON5, so comments, trailing commas, bare keys and single quotes are valid.
pub(crate) fn parse_config(content: &str) -> Result<Value, String> {
    let value: Value = jsonc_parser::parse_to_serde_value(
        content,
        &jsonc_parser::ParseOptions {
            allow_missing_commas: false,
            ..Default::default()
        },
    )
    .map_err(|error| format!("Invalid JSON5: {error}"))?;
    if !value.is_object() {
        return Err("Settings must be a JSON object".into());
    }
    Ok(value)
}

fn openclaw_presence(app_detected: bool, cli_detected: bool) -> ToolPresence {
    ToolPresence::from_presence(app_detected, cli_detected)
}

fn title_case_words(value: &str) -> String {
    value
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn capability(
    id: &str,
    kind: ToolCapabilityKind,
    scope: ToolCapabilityScope,
    access: ToolCapabilityAccess,
    format: ToolCapabilityFormat,
    source_path: String,
    label: &str,
    diagnostics: Vec<ToolSourceDiagnosticState>,
    notes: &str,
    action_evidence: Vec<ToolCapabilityActionEvidence>,
) -> ToolCapability {
    ToolCapability {
        id: id.to_string(),
        kind,
        scope,
        access,
        format,
        source_path,
        label: label.to_string(),
        diagnostics,
        source_confidence: ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
        notes: notes.to_string(),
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
    fn openclaw_presence_labels_app_only_cli_only_and_app_plus_cli() {
        let app_only = openclaw_presence(true, false);
        assert!(app_only.detected);
        assert!(app_only.app_detected);
        assert!(!app_only.cli_detected);
        assert_eq!(app_only.label, "APP");

        let cli_only = openclaw_presence(false, true);
        assert!(cli_only.detected);
        assert!(!cli_only.app_detected);
        assert!(cli_only.cli_detected);
        assert_eq!(cli_only.label, "CLI");

        let both = openclaw_presence(true, true);
        assert!(both.detected);
        assert!(both.app_detected);
        assert!(both.cli_detected);
        assert_eq!(both.label, "APP+CLI");
    }

    #[test]
    fn declares_trusted_workspace_agents_as_writable() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".openclaw").join("workspace")).unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());

        let capability = adapter
            .capabilities()
            .into_iter()
            .find(|capability| capability.id == "trusted-workspace-agents")
            .expect("expected trusted workspace AGENTS capability");

        assert_eq!(capability.access, ToolCapabilityAccess::Writable);
        assert_eq!(capability.kind, ToolCapabilityKind::Rule);
        assert!(capability.source_path.ends_with("workspace/AGENTS.md"));
    }

    #[test]
    fn declares_workspace_rule_directories_as_writable() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".openclaw").join("workspace")).unwrap();
        std::fs::create_dir_all(tmp.path().join(".openclaw").join("workspace-mac")).unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());
        let capabilities = adapter.capabilities();

        for id in ["workspace-rules", "workspace-mac-rules"] {
            let capability = capabilities
                .iter()
                .find(|capability| capability.id == id)
                .expect("expected OpenClaw workspace directory rule capability");
            assert_eq!(capability.access, ToolCapabilityAccess::Writable);
            assert_eq!(capability.kind, ToolCapabilityKind::Rule);
            assert_eq!(capability.format, ToolCapabilityFormat::Directory);
            assert_eq!(
                capability.source_confidence,
                ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior
            );
        }
    }

    #[test]
    fn declares_openclaw_config_as_writable() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join(".openclaw");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(config_dir.join("openclaw.json"), "{}").unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());

        let capability = adapter
            .capabilities()
            .into_iter()
            .find(|capability| capability.id == "ordinary-config")
            .expect("expected OpenClaw ordinary config capability");

        assert_eq!(capability.access, ToolCapabilityAccess::Writable);
        assert_eq!(capability.kind, ToolCapabilityKind::OrdinaryConfig);
        assert!(capability.source_path.ends_with("openclaw.json"));
    }

    #[test]
    fn declares_openclaw_skills_as_writable() {
        let tmp = tempfile::tempdir().unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());

        let capability = adapter
            .capabilities()
            .into_iter()
            .find(|capability| capability.id == "dedicated-skills")
            .expect("expected OpenClaw dedicated skills capability");

        assert_eq!(capability.access, ToolCapabilityAccess::Writable);
        assert_eq!(capability.kind, ToolCapabilityKind::Skill);
        assert!(capability.source_path.ends_with(".openclaw/skills"));
    }

    #[test]
    fn runtime_capabilities_are_adapter_owned_and_snapshot_free() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join(".openclaw");
        std::fs::create_dir_all(config_dir.join("workspace")).unwrap();
        std::fs::create_dir_all(config_dir.join("workspace-mac")).unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());
        let capabilities = adapter.capabilities();

        assert!(capabilities
            .iter()
            .all(|capability| capability.source_confidence
                == ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior));
        assert!(capabilities
            .iter()
            .filter(|capability| !capability.action_evidence.is_empty())
            .all(|capability| capability
                .action_evidence
                .iter()
                .all(|evidence| evidence.version.is_none() && evidence.verified_at.is_none())));

        let workspace = config_dir.join("workspace").to_string_lossy().to_string();
        let workspace_mac = config_dir
            .join("workspace-mac")
            .to_string_lossy()
            .to_string();
        let agents = config_dir
            .join("workspace")
            .join("AGENTS.md")
            .to_string_lossy()
            .to_string();
        let skills = config_dir.join("skills").to_string_lossy().to_string();
        let config = config_dir
            .join("openclaw.json")
            .to_string_lossy()
            .to_string();

        let rule_projections =
            project_capabilities("openclaw", ToolCapabilityModule::Rules, &capabilities);
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleGlobalTarget
                && projection.allows(&ProjectedAction::Inject)
                && projection.evidence.source_path == agents
        }));
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleNativeFileSource
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == workspace
                && !projection.allows(&ProjectedAction::Inject)
        }));
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleNativeFileSource
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == workspace_mac
        }));

        let skill_projections =
            project_capabilities("openclaw", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
                && projection.evidence.source_path == skills
        }));
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ProjectedAction::Read)
                && !projection.allows(&ProjectedAction::Install)
        }));

        let mcp_projections =
            project_capabilities("openclaw", ToolCapabilityModule::Mcp, &capabilities);
        assert!(mcp_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::McpGlobalConfig
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == format!("{config}#mcp.servers")
        }));

        let config_projections = project_capabilities(
            "openclaw",
            ToolCapabilityModule::OrdinaryConfig,
            &capabilities,
        );
        assert!(config_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::OrdinaryConfigFile
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == config
        }));
    }

    #[test]
    fn hides_missing_workspace_rule_directories() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".openclaw").join("workspace")).unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());
        let capabilities = adapter.capabilities();

        assert!(capabilities
            .iter()
            .any(|capability| capability.id == "workspace-rules"));
        assert!(!capabilities
            .iter()
            .any(|capability| capability.id == "workspace-mac-rules"));
    }

    #[cfg(unix)]
    #[test]
    fn trailing_separators_cannot_hide_a_linked_workspace_or_its_inherited_root() {
        let home = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join(".openclaw")).unwrap();
        fs::create_dir(other.path().join("second")).unwrap();
        for file in ["AGENTS.md", "second/AGENTS.md"] {
            fs::write(other.path().join(file), "private").unwrap();
        }
        std::os::unix::fs::symlink(other.path(), home.path().join("link")).unwrap();
        let adapter = OpenClawAdapter::new(home.path().to_owned());
        for workspace in ["~/link", "~/link/", "~/link/."] {
            let settings = serde_json::json!({"agents":{"defaults":{"workspace":workspace},"list":[{"id":"main"},{"id":"second"}]}});
            fs::write(home.path().join(".openclaw/openclaw.json"), settings.to_string()).unwrap();
            assert!(adapter.read_rules().unwrap().is_empty(), "{workspace}");
            assert!(adapter.write_rule(home.path().join("link/AGENTS.md").to_str().unwrap(), "x").is_err());
        }
        assert_eq!(fs::read_to_string(other.path().join("AGENTS.md")).unwrap(), "private");
    }

    #[test]
    fn configured_agent_workspaces_are_exact_files_not_recursive_write_roots() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let adapter = OpenClawAdapter::new(home.into());
        let config = home.join(".openclaw/openclaw.json");
        for dir in [
            ".openclaw/workspace",
            "company/other",
            "team/ops",
            "company/ops",
            "company",
        ] {
            fs::create_dir_all(home.join(dir)).unwrap();
            fs::write(home.join(dir).join("AGENTS.md"), dir).unwrap();
            fs::write(home.join(dir).join("PRIVATE.md"), "skip").unwrap();
        }
        fs::write(
            &config,
            r#"{
          // The first agent is not the default
          agents: { defaults: { workspace: '~/company' }, list: [
            {id:'other'}, {id:'lead', default:true, workspace:'~/team/ops'},
            {id:'another', workspace:'~/company/ops'}, {id:'second',workspace:'~/team/ops'},
          ] },
        }"#,
        )
        .unwrap();
        let bindings = adapter.resolve_configured_workspace_bindings();
        assert_eq!(bindings.len(), 3);
        assert!(bindings.iter().any(|binding| {
            binding.agent_ids == ["lead", "second"]
                && binding.path == home.join("team/ops")
                && binding.is_default
        }));
        let rules = adapter.read_rules().unwrap();
        assert!(rules.iter().any(|r| r.label == "lead, second · AGENTS.md"));
        assert_eq!(rules.iter().filter(|r| r.label.contains(" · ")).count(), 3);
        let path = home.join("team/ops/AGENTS.md");
        adapter.write_rule(path.to_str().unwrap(), "saved").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "saved");
        for file in [
            "team/ops/PRIVATE.md",
            "team/ops/USER.md",
            "company/AGENTS.md",
        ] {
            assert!(adapter
                .write_rule(home.join(file).to_str().unwrap(), "x")
                .is_err());
        }
        assert!(!adapter
            .capabilities()
            .iter()
            .any(|cap| cap.has_supported_action(&ToolCapabilityAction::Inject)));
        fs::write(&config, "{agents:{defaults:{workspace:'~/company'}}}").unwrap();
        assert!(adapter.write_rule(path.to_str().unwrap(), "stale").is_err());
        assert!(adapter
            .read_rules()
            .unwrap()
            .iter()
            .any(|rule| rule.content == "company"));
        fs::write(
            &config,
            "{agents:{entries:{custom:{workspace:'~/team/ops'}}}}",
        )
        .unwrap();
        assert!(adapter
            .read_rules()
            .unwrap()
            .iter()
            .any(|rule| rule.content == "saved"));
        fs::write(&config, "{agents:{defaults:{workspace:'/outside'},list:[{id:'main'},{id:'local',workspace:'~/team/ops'}]}}").unwrap();
        assert!(adapter.read_rules().unwrap().iter().any(|r| r.label == "local · AGENTS.md"));
        assert!(!adapter.capabilities().iter().any(|cap| cap.has_supported_action(&ToolCapabilityAction::Inject)));
        #[cfg(unix)]
        std::os::unix::fs::symlink(home.join("team"), home.join("link")).unwrap();
        for bad in [
            "~/../elsewhere",
            "/outside",
            "~/link/ops",
            "~/link/",
            "~/link/.",
            "relative",
            "~/",
            "~/other#x",
        ] {
            assert!(adapter.workspace_path(bad).is_none());
        }
    }

    #[test]
    fn discovers_only_workspace_prefixed_rule_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join(".openclaw");
        std::fs::create_dir_all(config_dir.join("workspace/team")).unwrap();
        std::fs::create_dir_all(config_dir.join("workspace-mac")).unwrap();
        std::fs::create_dir_all(config_dir.join("other")).unwrap();
        std::fs::create_dir_all(config_dir.join("skills/demo")).unwrap();
        std::fs::write(config_dir.join("workspace/AGENTS.md"), "agents").unwrap();
        std::fs::write(config_dir.join("workspace/MEMORY.md"), "sensitive memory").unwrap();
        std::fs::write(config_dir.join("workspace/team/rules.md"), "team").unwrap();
        std::fs::write(config_dir.join("workspace-mac/MAC.md"), "mac").unwrap();
        std::fs::write(config_dir.join("other/OTHER.md"), "other").unwrap();
        std::fs::write(config_dir.join("skills/demo/SKILL.md"), "skill").unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());

        let rules = adapter.read_rules().unwrap();
        let paths: Vec<_> = rules.iter().map(|rule| rule.path.as_str()).collect();

        assert_eq!(rules.len(), 4);
        let agents_rule = rules
            .iter()
            .find(|rule| rule.path.ends_with("workspace/AGENTS.md"))
            .expect("expected workspace AGENTS.md rule");
        assert_eq!(agents_rule.group, "workspace");
        assert_eq!(agents_rule.label, "AGENTS.md");
        assert!(paths
            .iter()
            .any(|path| path.ends_with("workspace/AGENTS.md")));
        assert!(paths
            .iter()
            .any(|path| path.ends_with("workspace/team/rules.md")));
        assert!(paths.iter().any(|path| path.ends_with("workspace/team")));
        assert!(paths
            .iter()
            .any(|path| path.ends_with("workspace-mac/MAC.md")));
        assert!(!paths.iter().any(|path| path.contains("OTHER.md")));
        assert!(!paths.iter().any(|path| path.contains("SKILL.md")));
        assert!(!paths.iter().any(|path| path.ends_with("MEMORY.md")));
        assert!(!format!("{rules:?}").contains("sensitive memory"));
    }

    #[test]
    fn read_mcp_servers_maps_openclaw_mcp_servers_to_activation_state() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join(".openclaw");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(
            config_dir.join("openclaw.json"),
            r#"{
              "mcp": {
                "servers": {
                  "enabled-demo": { "command": "node" },
                  "disabled-demo": { "command": "node", "disabled": true }
                }
              }
            }"#,
        )
        .unwrap();
        let adapter = OpenClawAdapter::new(tmp.path().to_path_buf());

        let servers = adapter.read_mcp_servers().unwrap();
        let enabled = servers
            .iter()
            .find(|server| server.name == "enabled-demo")
            .unwrap();
        let disabled = servers
            .iter()
            .find(|server| server.name == "disabled-demo")
            .unwrap();

        assert!(enabled.enabled);
        assert_eq!(
            enabled.activation_state,
            crate::adapters::skills::McpServerActivationState::Enabled
        );
        assert!(!disabled.enabled);
        assert_eq!(
            disabled.activation_state,
            crate::adapters::skills::McpServerActivationState::Disabled
        );
    }
}

impl ToolAdapter for OpenClawAdapter {
    fn id(&self) -> &str {
        self.definition().id
    }
    fn name(&self) -> &str {
        self.definition().name
    }
    fn icon(&self) -> &str {
        self.definition().icon
    }

    fn config_dir(&self) -> PathBuf {
        self.folders.path(&self.default_config_dir())
    }

    fn default_config_dir(&self) -> PathBuf {
        self.definition().config_dir.resolve_path(&self.home)
    }

    fn follow_folders(&mut self, folders: Folders) {
        self.folders = folders;
    }

    fn members(&self) -> Vec<Member> {
        if self.member.is_some() {
            return vec![];
        }
        let bindings = self.resolve_configured_workspace_bindings();
        let system = bindings.iter().all(|binding| !binding.is_default).then(|| self.system_agent()).flatten();
        let only = bindings.len() == 1;
        let mut known = std::collections::HashSet::new();
        bindings.into_iter()
            // OpenClaw does not tell ids apart by case, so one address never stands for two.
            .filter(|binding| known.insert(binding.agent_ids[0].clone()))
            .map(|binding| Member {
                is_default: only || binding.is_default
                    || system.as_ref().is_some_and(|id| binding.agent_ids.contains(id)),
                is_agent: false,
                only_skills: binding.only_skills,
                // Agents that share a workspace share every file Modus manages in it.
                name: binding.agent_ids.join(", "),
                id: binding.agent_ids[0].clone(),
                rule_file: binding.path.join("AGENTS.md"),
                root: binding.path,
            })
            .collect()
    }

    fn for_member(&self, member: &Member) -> Option<Box<dyn ToolAdapter>> {
        Some(Box::new(Self {
            home: self.home.clone(),
            folders: self.folders.clone(),
            member: Some(member.clone()),
        }))
    }

    fn detect(&self) -> bool {
        self.presence().detected
    }

    fn presence(&self) -> ToolPresence {
        let apps = MacAppInventory::scan(&MacAppInventory::standard_directories(&self.home));
        self.presence_with_apps(&apps)
    }

    fn presence_with_apps(&self, apps: &MacAppInventory) -> ToolPresence {
        openclaw_presence(apps.matches("ai.openclaw.mac", None), command_exists("openclaw"))
    }

    fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
        discover_rule_sources_for_adapter(self.id(), &self.capabilities())
    }

    fn write_rule(&self, path: &str, content: &str) -> Result<(), String> {
        let target = PathBuf::from(shellexpand::tilde(path).to_string());
        write_registered_rule(self, &target, content)
    }

    fn skills_dir(&self) -> Option<PathBuf> {
        if let Some(member) = &self.member {
            return Some(member.skills_dir());
        }
        Some(self.folders.usable(&self.default_config_dir())?.join("skills"))
    }

    fn supports_generic_skills(&self) -> bool {
        true
    }

    fn allow_external_generic_symlink(&self) -> bool {
        true
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        let Some(root) = self.folders.usable(&self.default_config_dir()) else {
            return vec![];
        };
        let mut workspace_dirs = self.workspace_rule_dirs();
        workspace_dirs.retain(|(_, path)| self.is_mine(path));
        let mut capabilities = vec![];
        for (name, path) in workspace_dirs {
            let display_name = title_case_words(&name.replace('-', " "));
            let source_label = format!("~/.openclaw/{name}");
            capabilities.push(capability(
                &format!("{}-rules", name),
                ToolCapabilityKind::Rule,
                ToolCapabilityScope::Global,
                ToolCapabilityAccess::Writable,
                ToolCapabilityFormat::Directory,
                path.to_string_lossy().to_string(),
                &format!("{display_name} rules"),
                directory_diagnostics(),
                "OpenClaw agent workspace rule directory discovered under ~/.openclaw/workspace*; each agent may have its own workspace with similar rule files.",
                runtime_action_gates(
                    "OpenClaw agent workspace rule directory",
                    &source_label,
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
            ));
        }
        let workspace_dir = self.configured_workspaces(&mut capabilities).filter(|dir| {
            *dir == root.join("workspace")
                && dir.is_dir()
                && !dir.is_symlink()
                && !dir.join("AGENTS.md").is_dir()
                && !dir.join("AGENTS.md").is_symlink()
        });
        if let Some(workspace_dir) = workspace_dir {
            capabilities.push(capability(
                "trusted-workspace-agents",
                ToolCapabilityKind::Rule,
                ToolCapabilityScope::Global,
                ToolCapabilityAccess::Writable,
                ToolCapabilityFormat::Markdown,
                workspace_dir
                    .join("AGENTS.md")
                    .to_string_lossy()
                    .to_string(),
                "Workspace AGENTS.md",
                file_diagnostics(),
                "Default OpenClaw agent workspace AGENTS.md instruction file.",
                runtime_action_gates(
                    "OpenClaw default workspace AGENTS.md instruction file",
                    "~/.openclaw/workspace/AGENTS.md",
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
            ));
        }

        let skills_dir = match &self.member {
            Some(member) => member.skills_dir(),
            None => root.join("skills"),
        };
        capabilities.push(capability(
            "dedicated-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::SkillDirectory,
            skills_dir.to_string_lossy().to_string(),
            "Dedicated Skills",
            directory_diagnostics(),
            "OpenClaw discovers managed user-level Skills from ~/.openclaw/skills.",
            runtime_action_gates(
                "OpenClaw managed user Skills directory",
                "~/.openclaw/skills",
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
        ));
        capabilities.push(capability(
            "shared-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Shared,
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityFormat::SkillDirectory,
            crate::platform::env::generic_skills_dir()
                .to_string_lossy()
                .to_string(),
            "Shared Skills",
            directory_diagnostics(),
            "OpenClaw discovers shared personal Skills from ~/.agents/skills; Skill management owns writes.",
            runtime_action_gates(
                "OpenClaw shared personal Skills source",
                "~/.agents/skills",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Copy,
                ],
            ),
        ));
        if let Some(folder) = self.member.as_ref().map(|member| member.root.join(".agents/skills")) {
            // Other agents read this folder too when the workspace is a project.
            if folder.is_dir() && !folder.is_symlink() {
                capabilities.push(capability(
                    "workspace-agents-skills",
                    ToolCapabilityKind::Skill,
                    ToolCapabilityScope::Tool,
                    ToolCapabilityAccess::ReadOnly,
                    ToolCapabilityFormat::SkillDirectory,
                    folder.to_string_lossy().to_string(),
                    "Workspace .agents Skills",
                    directory_diagnostics(),
                    "OpenClaw discovers Skills from .agents/skills in the workspace of an agent.",
                    runtime_action_gates(
                        "OpenClaw workspace .agents Skills directory",
                        "<workspace>/.agents/skills",
                        &[
                            ToolCapabilityAction::View,
                            ToolCapabilityAction::Read,
                            ToolCapabilityAction::Diagnose,
                        ],
                    ),
                ));
            }
        }
        let config = root.join("openclaw.json");
        capabilities.push(capability(
            "ordinary-config",
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Jsonc,
            config.to_string_lossy().to_string(),
            "OpenClaw config",
            file_diagnostics(),
            "OpenClaw reads and validates the user-level openclaw.json file; Rules, Skills, and MCP remain separate capability rows.",
            runtime_action_gates(
                "OpenClaw user configuration",
                "~/.openclaw/openclaw.json",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ));
        capabilities.push(capability(
            "mcp-config",
            ToolCapabilityKind::Mcp,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Jsonc,
            format!("{}#mcp.servers", config.to_string_lossy()),
            "MCP configuration",
            file_diagnostics(),
            "OpenClaw user-scope MCP configuration is stored under mcp.servers in openclaw.json; this does not certify server lifecycle or connectivity.",
            runtime_action_gates(
                "OpenClaw user MCP configuration",
                "~/.openclaw/openclaw.json#mcp.servers",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ));
        if self.member.is_some() {
            // The configuration file is listed for OpenClaw. What it says about servers applies to this member too.
            capabilities.retain(|capability| capability.kind != ToolCapabilityKind::OrdinaryConfig);
        }
        capabilities
    }
}
