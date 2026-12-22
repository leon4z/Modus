// Purpose: Trae adapter entry and runtime capability boundary.

use crate::adapters::{ToolAdapter, ToolPresence};
use crate::platform::tool_adapters::MacAppInventory;
use crate::platform::tool_adapters::declared::{
    agents_markdown_target, directory_diagnostics, file_diagnostics, native_user_source, DeclaredCapability,
    DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    runtime_action_gates, ToolCapability, ToolCapabilityAccess, ToolCapabilityAction, ToolCapabilityFormat,
    ToolCapabilityKind, ToolCapabilityScope, ToolCapabilitySourceConfidence,
    ToolCapabilitySourceKind, ToolCapabilitySupportingSource, ToolCapabilitySupportingSourceRole,
    ToolSourceDiagnosticState,
};
use crate::platform::tool_catalog::registry;
use std::path::{Path, PathBuf};

const INTERNATIONAL: &str = "com.trae.app";
const CHINA: &str = "cn.trae.app";

pub(crate) struct Clients {
    pub presence: ToolPresence,
    owns_cli: bool,
}

impl Clients {
    pub(crate) fn detect(id: &str, apps: &MacAppInventory, cli: bool) -> Self {
        Self::select(id, apps.matches(INTERNATIONAL, None), apps.matches(CHINA, None), cli)
    }

    fn select(id: &str, international: bool, china: bool, cli: bool) -> Self {
        let app = if id == "trae-cn" { china } else { international };
        // Only one adapter exposes the physical CLI files, even with two badges.
        // Existing profiles remain accessible under TRAE if the command is gone.
        let owner = if cli && china && !international { "trae-cn" } else { "trae" };
        Self {
            presence: ToolPresence::from_presence(app, cli && (app || id == owner)),
            owns_cli: id == owner,
        }
    }

    // The standalone CLI reads shared skills independently of the desktop switch.
    // Only its owning row can claim that support when the desktop opts out.
    pub(crate) fn project_shared_skills(&self, shared: &mut ToolCapability, sources: &[DeclaredCapability]) {
        if self.owns_cli && self.presence.cli_detected {
            shared.notes = "TRAE CLI reads shared Agent Skills independently of the desktop setting.".into();
        } else if let Some(settings) = sources.iter().find(|source| source.id == "ordinary-settings") {
            shared.supporting_sources.push(ToolCapabilitySupportingSource {
                id: settings.id.into(),
                role: ToolCapabilitySupportingSourceRole::Settings,
                source_path: settings.source_path.clone(),
                format: ToolCapabilityFormat::Jsonc,
                required: false,
                diagnostics: file_diagnostics(),
                notes: "The regional desktop can disable AI.skills.enableAgentsDir.".into(),
            });
        }
    }

    pub(crate) fn includes(&self, id: &str) -> bool {
        if id.starts_with("trae-cli-") {
            return self.owns_cli;
        }
        self.presence.app_detected || !self.presence.cli_detected
            || matches!(id, "primary-config-directory" | "skills" | "shared-skills")
    }
}

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    Box::new(desktop(home, "trae", "Trae"))
}

#[cfg(test)]
pub(crate) fn test_desktop(home: &Path, id: &'static str) -> Box<dyn ToolAdapter> {
    let folder = if id == "trae-cn" { "Trae CN" } else { "Trae" };
    Box::new(desktop(home, id, folder).with_detection_commands(&[]))
}

// Data directories can outlive an installation. Detect each region by its bundle ID.
pub(super) fn desktop(
    home: &Path,
    id: &'static str,
    app_folder: &str,
) -> DeclaredToolAdapter {
    let definition = registry::definition(id).expect("missing TRAE catalog definition");
    let root = definition.config_dir.resolve_path(home);
    let user = home
        .join("Library/Application Support")
        .join(app_folder)
        .join("User");
    let mut sources = capabilities(&root, &user);
    // A CN desktop can own the CLI profile but cannot move it into .trae-cn.
    add_cli_sources(
        &mut sources,
        &home.join(".trae"),
        std::env::var_os("TRAE_HOME").map(PathBuf::from),
    );
    DeclaredToolAdapter::new(
        definition.id,
        definition.name,
        definition.icon,
        root.clone(),
        sources,
    )
    .with_skills_dir(root.join("skills"))
    .with_generic_skills(true)
    .with_mac_app(home, if id == "trae-cn" { CHINA } else { INTERNATIONAL }, None)
    .with_detection_commands(&["traecli"])
}

fn add_cli_sources(sources: &mut Vec<DeclaredCapability>, root: &Path, custom: Option<PathBuf>) {
    use ToolCapabilityAction::{Delete, Edit, Save, Uninstall};
    use ToolCapabilityFormat::{Markdown, SkillDirectory, Toml};
    use ToolCapabilityKind::{Mcp, OrdinaryConfig, Rule, Skill};
    use ToolCapabilityScope::{Global, Tool};

    let cli = custom.as_deref().unwrap_or(root);
    if cli != root
        && (!cli.is_absolute()
            || cli.parent().is_none()
            || cli
                .components()
                .any(|c| c == std::path::Component::ParentDir)
            || !cli.to_str().is_some_and(|p| !p.contains(['#', '*']))
            || !cli.is_dir()
            || !root.parent().is_some_and(|home| {
                cli.starts_with(home)
                    && cli != home
                    && !crate::platform::tool_catalog::availability::other_user_roots(home, "trae")(
                        cli, true,
                    )
            })
            || !crate::platform::config_writeback::Snapshot::is_direct(cli))
    {
        return;
    }
    for (id, file, label) in [
        (
            "trae-cli-override",
            "AGENTS.override.md",
            "CLI · AGENTS.override.md",
        ),
        ("trae-cli-agents", "AGENTS.md", "CLI · AGENTS.md"),
    ] {
        sources.push(native_user_source(
            id,
            Rule,
            Global,
            Markdown,
            &cli.join(file),
            label,
            &[Edit, Save],
        ));
    }
    if !sources.iter().any(|source| {
        source.id == "skills" && Path::new(&source.source_path) == cli.join("skills")
    }) {
        sources.push(native_user_source(
            "trae-cli-skills",
            Skill,
            Tool,
            SkillDirectory,
            &cli.join("skills"),
            "CLI · skills",
            &[Edit, Save, Delete, Uninstall],
        ));
    }
    sources.push(native_user_source(
        "trae-cli-mcp",
        Mcp,
        Global,
        Toml,
        &cli.join("traecli.toml#mcp_servers"),
        "TRAE CLI",
        &[Edit, Save],
    ));
    sources.push(native_user_source(
        "trae-cli-config",
        OrdinaryConfig,
        Global,
        Toml,
        &cli.join("traecli.toml"),
        "CLI · traecli.toml",
        &[Edit, Save],
    ));
}

fn capabilities(root: &Path, user: &Path) -> Vec<DeclaredCapability> {
    // Keep the original source ID attached to the same section on every client.
    let mcp = |key: &'static str, source_id: &'static str| {
        let source = user.join(format!("mcp.json#{key}"));
        capability(
            root,
            source_id,
            ToolCapabilityKind::Mcp,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Jsonc,
            source.clone(),
            key,
            file_diagnostics(),
            "The desktop manager reads mcpServers. The bundled launcher writes servers.",
            ToolCapabilitySourceKind::FeatureSource,
            runtime_action_gates(
                "TRAE MCP",
                &source.to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        )
    };
    let mut sources = vec![
        agents_markdown_target(&root.join("user_rules")),
        capability(
            root,
            "primary-config-directory",
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Readable,
            ToolCapabilityFormat::Directory,
            root.to_owned(),
            "Primary configuration directory",
            directory_diagnostics(),
            "Trae primary local data root. Dedicated Rules, Skills, MCP, and Settings sources are declared separately.",
            ToolCapabilitySourceKind::PrimaryConfigDirectory,
            runtime_action_gates(
                "Trae primary configuration directory",
                &root.to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                ],
            ),
        ),
        capability(
            root,
            "user-rules",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Directory,
            root.join("user_rules"),
            "User Rules",
            directory_diagnostics(),
            "Trae user Rules persist as markdown files in the regional user_rules directory.",
            ToolCapabilitySourceKind::FeatureSource,
            runtime_action_gates(
                "Trae user Rules directory",
                &root.join("user_rules").to_string_lossy(),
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
            root,
            "skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::SkillDirectory,
            root.join("skills"),
            "Skills",
            directory_diagnostics(),
            "Trae discovers user-level Skills in the regional skills directory. A child directory is a Skill only when it contains SKILL.md.",
            ToolCapabilitySourceKind::FeatureSource,
            runtime_action_gates(
                "Trae Skills directory",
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
                    ToolCapabilityAction::Link,
                ],
            ),
        ),
        capability(
            root,
            "shared-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Shared,
            ToolCapabilityAccess::ReadOnly,
            ToolCapabilityFormat::SkillDirectory,
            crate::platform::env::generic_skills_dir(),
            "Shared Skills",
            directory_diagnostics(),
            "Trae can consume shared Agent Skills from ~/.agents/skills when the native .agents Skills setting is enabled. Skill management owns shared writes.",
            ToolCapabilitySourceKind::FeatureSource,
            runtime_action_gates(
                "Trae shared Skills directory",
                "~/.agents/skills",
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                ],
            ),
        ),
        mcp("mcpServers", "mcp-config"),
        mcp("servers", "launcher-mcp"),
        capability(
            root,
            "ordinary-settings",
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Json,
            user.join("settings.json"),
            "Settings",
            file_diagnostics(),
            "Trae user settings file. Rules, Skills, MCP, caches, logs, and runtime state remain separate feature sources.",
            ToolCapabilitySourceKind::FeatureSource,
            runtime_action_gates(
                "Trae settings",
                &user.join("settings.json").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
    ];
    let legacy = root.join("user_rules.md");
    sources.push(capability(
        root,
        "legacy-user-rules",
        ToolCapabilityKind::Rule,
        ToolCapabilityScope::Global,
        ToolCapabilityAccess::Writable,
        ToolCapabilityFormat::Markdown,
        legacy.clone(),
        "user_rules.md",
        file_diagnostics(),
        "TRAE reads the existing legacy file alongside its user_rules directory.",
        ToolCapabilitySourceKind::FeatureSource,
        runtime_action_gates(
            "TRAE legacy user rules",
            &legacy.to_string_lossy(),
            &[
                ToolCapabilityAction::View,
                ToolCapabilityAction::Read,
                ToolCapabilityAction::Diagnose,
                ToolCapabilityAction::Edit,
                ToolCapabilityAction::Save,
            ],
        ),
    ));
    sources
}

fn capability(
    root: &Path,
    id: &'static str,
    kind: ToolCapabilityKind,
    scope: ToolCapabilityScope,
    access: ToolCapabilityAccess,
    format: ToolCapabilityFormat,
    source_path: PathBuf,
    label: &'static str,
    diagnostics: Vec<ToolSourceDiagnosticState>,
    notes: &'static str,
    source_kind: ToolCapabilitySourceKind,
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
        source_confidence: ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
        notes,
        source_kind,
        primary_config_dir: Some(root.to_string_lossy().to_string()),
        supporting_sources: vec![],
        action_evidence,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn desktops_share_only_one_cli_profile() {
        for (international, china, cli, global_label, cn_label, owner) in [
            (false, false, false, "", "", ""),
            (true, false, false, "APP", "", ""),
            (false, true, false, "", "APP", ""),
            (true, true, false, "APP", "APP", ""),
            (false, false, true, "CLI", "", "trae"),
            (true, false, true, "APP+CLI", "", "trae"),
            (false, true, true, "", "APP+CLI", "trae-cn"),
            (true, true, true, "APP+CLI", "APP+CLI", "trae"),
        ] {
            for (id, label) in [("trae", global_label), ("trae-cn", cn_label)] {
                let selection = Clients::select(id, international, china, cli);
                assert_eq!(selection.presence.label, label);
                assert_eq!(selection.presence.detected, !label.is_empty());
                if cli {
                    assert_eq!(selection.includes("trae-cli-mcp"), id == owner);
                    assert_eq!(selection.includes("trae-cli-agents"), id == owner);
                    assert_eq!(selection.includes("trae-cli-config"), id == owner);
                }
                if label == "CLI" {
                    assert!(!selection.includes("ordinary-settings"));
                    assert!(!selection.includes("user-rules"));
                    assert!(!selection.includes("agents-rule"));
                    assert!(!selection.includes("mcp-config"));
                }
            }
        }
    }

    #[test]
    fn cli_rules_follow_one_profile_without_creating_or_injecting() {
        use std::fs;
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let root = home.join(".trae");
        fs::create_dir_all(&root).unwrap();
        let tool = super::create(home);
        let file = root.join("AGENTS.md");
        let override_file = root.join("AGENTS.override.md");
        assert!(tool.write_rule(file.to_str().unwrap(), "new").is_err());
        fs::write(&file, "base").unwrap();
        fs::write(&override_file, "active").unwrap();
        assert_eq!(tool.read_rules().unwrap().len(), 2);
        assert!(crate::adapters::trae_cn::create(home)
            .read_rules()
            .unwrap()
            .is_empty());
        tool.write_rule(override_file.to_str().unwrap(), "edited")
            .unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "base");
        assert_eq!(fs::read_to_string(&override_file).unwrap(), "edited");
        assert!(tool.capabilities().iter()
            .filter(|cap| cap.id.starts_with("trae-cli-"))
            .all(|cap| !cap.has_supported_action(&ToolCapabilityAction::Inject)));
        let mut sources = Vec::new();
        super::add_cli_sources(&mut sources, &root, Some("relative".into()));
        assert!(sources.is_empty());
        for foreign in [".agents", ".claude", ".trae-cn", ".codeium/windsurf", ""] {
            let path = home.join(foreign);
            std::fs::create_dir_all(&path).unwrap();
            super::add_cli_sources(&mut sources, &root, Some(path));
            assert!(sources.is_empty());
        }
        let alt = home.join("other");
        fs::create_dir_all(&alt).unwrap();
        super::add_cli_sources(&mut sources, &root, Some(alt.clone()));
        assert_eq!(sources.len(), 5);
        let skills = sources.iter().find(|s| s.id == "trae-cli-skills").unwrap();
        assert!(skills.action_evidence.iter().any(|a| a.action == ToolCapabilityAction::Uninstall));
        assert!(!skills.action_evidence.iter().any(|a| a.action == ToolCapabilityAction::Install));
        assert!(sources
            .iter()
            .all(|s| std::path::Path::new(&s.source_path).starts_with(&alt)));
    }

    use super::*;
    use crate::platform::tool_capabilities::capability_projections::{
        project_capabilities, ToolCapabilityAction as ProjectedAction, ToolCapabilityModule,
        ToolCapabilitySourceRole,
    };

    #[test]
    fn runtime_capabilities_include_verified_shared_and_tool_skill_directories() {
        let adapter = create(Path::new("/Users/example"));
        let capabilities = adapter.capabilities();

        assert_eq!(
            adapter.primary_config_dir(),
            Path::new("/Users/example").join(".trae")
        );
        assert!(capabilities
            .iter()
            .filter(|capability| !capability.action_evidence.is_empty())
            .all(|capability| capability
                .action_evidence
                .iter()
                .all(|evidence| evidence.version.is_none() && evidence.verified_at.is_none())));

        let rule_projections =
            project_capabilities("trae", ToolCapabilityModule::Rules, &capabilities);
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleNativeFileSource
                && projection.allows(&ProjectedAction::Create)
                && projection.allows(&ProjectedAction::Save)
                && projection.allows(&ProjectedAction::Delete)
                && !projection.allows(&ProjectedAction::Inject)
                && projection.evidence.source_path == "/Users/example/.trae/user_rules"
        }));

        let skill_projections =
            project_capabilities("trae", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
                && projection.allows(&ProjectedAction::Link)
                && projection.evidence.source_path == "/Users/example/.trae/skills"
        }));
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ProjectedAction::View)
        }));

        let mcp_projections =
            project_capabilities("trae", ToolCapabilityModule::Mcp, &capabilities);
        assert!(mcp_projections.iter().any(|projection| {
            projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/Library/Application Support/Trae/User/mcp.json#mcpServers"
        }));

        let ordinary_projections =
            project_capabilities("trae", ToolCapabilityModule::OrdinaryConfig, &capabilities);
        assert!(ordinary_projections.iter().any(|projection| {
            projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/Library/Application Support/Trae/User/settings.json"
        }));
    }

    #[test]
    fn regional_apps_use_their_own_rules_skills_and_settings() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        for (app, root, folder) in [
            (create(home), ".trae", "Trae"),
            (crate::adapters::trae_cn::create(home), ".trae-cn", "Trae CN"),
        ] {
            let base = home.join(root);
            assert_eq!(app.skills_dir(), Some(base.join("skills")));
            assert!(app.supports_generic_skills());
            let settings = app.capabilities().into_iter()
                .find(|c| c.id == "ordinary-settings").unwrap();
            assert_eq!(settings.source_path, home.join("Library/Application Support")
                .join(folder).join("User/settings.json").to_string_lossy());
            std::fs::create_dir_all(base.join("user_rules")).unwrap();
            std::fs::write(base.join("user_rules.md"), "legacy").unwrap();
            std::fs::write(base.join("user_rules/rule.md"), root).unwrap();
            let rules = app.read_rules().unwrap();
            assert_eq!(rules.len(), 2);
            assert!(rules.iter().any(|rule| rule.content == "legacy"));
            assert!(rules.iter().any(|rule| rule.content == root));
        }
    }

    #[test]
    fn desktop_rule_depth_and_lowercase_extension_match_native_limits() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join(".trae/user_rules");
        for relative in [
            "root.md",
            "one/two/three/depth-three.md",
            "one/two/three/four/depth-four.md",
            "legacy.MD",
        ] {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, relative).unwrap();
        }
        let adapter = create(temp.path());
        let rules = adapter.read_rules().unwrap();

        assert!(rules.iter().any(|rule| rule.label == "depth-three.md"));
        assert!(rules.iter().any(|rule| rule.label == "depth-four.md"));
        assert!(rules.iter().any(|rule| rule.label == "legacy.MD"));
        assert!(adapter
            .write_rule(root.join("new.MD").to_str().unwrap(), "no")
            .is_err());
        assert!(adapter
            .write_rule(
                root.join("one/two/three/four/new.md").to_str().unwrap(),
                "no",
            )
            .is_err());
    }

    #[test]
    fn trae_saves_existing_rule_only_and_creates_in_the_directory() {
        use crate::adapters::ToolRegistry;
        use crate::domains::rules::{create_rule_file_domain, plan_rule_delete, write_rule_domain};
        use std::fs;

        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        for tool in [
            test_desktop(home, "trae"),
            test_desktop(home, "trae-cn"),
        ] {
            let id = tool.id().to_owned();
            let root = tool.config_dir();
            let legacy = root.join("user_rules.md");
            let path = legacy.to_string_lossy().to_string();
            let new = root.join("user_rules").join(format!("{id}.md"));
            let registry = ToolRegistry::from_adapters_for_tests(vec![tool]);
            let save =
                || write_rule_domain(&registry, id.clone(), path.clone(), "edited".into(), None);
            assert!(
                create_rule_file_domain(&registry, id.clone(), path.clone(), "".into()).is_err()
            );
            assert!(save().is_err());
            create_rule_file_domain(
                &registry,
                id.clone(),
                new.to_string_lossy().into_owned(),
                "new".into(),
            )
            .unwrap();
            assert!(!legacy.exists());

            fs::write(&legacy, "original rule").unwrap();
            let locked = fs::File::open(&legacy).unwrap();
            locked.lock().unwrap();
            assert!(save().is_err());
            assert_eq!(fs::read_to_string(&legacy).unwrap(), "original rule");
            drop(locked);
            save().unwrap();
            assert_eq!(fs::read_to_string(&legacy).unwrap(), "edited");
            let adapter = registry.get_adapter(&id).unwrap();
            assert!(
                crate::platform::tool_adapters::adapter_has_default_global_rule_file_target(
                    adapter
                )
            );
            assert!(adapter
                .read_rules()
                .unwrap()
                .iter()
                .any(|rule| rule.path == path && rule.content == "edited"));
            assert_eq!(fs::read_to_string(&new).unwrap(), "new");
            assert!(plan_rule_delete(&registry, id.clone(), path.clone()).is_err());

            fs::remove_file(&legacy).unwrap();
            assert!(save().is_err());
            assert!(!legacy.exists());
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&new, &legacy).unwrap();
                assert!(adapter
                    .read_rules()
                    .unwrap()
                    .iter()
                    .any(|rule| rule.path == path));
                let linked = adapter
                    .capabilities()
                    .into_iter()
                    .find(|cap| cap.id == "legacy-user-rules")
                    .unwrap();
                assert_eq!(linked.access, ToolCapabilityAccess::ReadOnly);
                assert!(!linked.has_supported_action(&ToolCapabilityAction::Save));
                assert!(save().is_err());
                assert_eq!(fs::read_to_string(&new).unwrap(), "new");
                fs::remove_file(&legacy).unwrap();
            }
            fs::create_dir(&legacy).unwrap();
            let child = legacy.join("other.md");
            fs::write(&child, "other").unwrap();
            assert!(adapter
                .write_rule(child.to_str().unwrap(), "edited")
                .is_err());
            fs::remove_dir_all(&legacy).unwrap();
        }
    }

    #[test]
    fn shared_skill_switch_is_per_app_and_modus_override_wins() {
        use crate::adapters::ToolRegistry;
        use crate::platform::config::{AppConfig, ToolCapabilityOverrides};
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("Library/Application Support/Trae CN/User/settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let fixture = |id, folder| ToolRegistry::for_config_test(
            Box::new(desktop(temp.path(), id, folder).with_detection_commands(&[])), true,
        );
        let cn = fixture("trae-cn", "Trae CN");
        let app = fixture("trae", "Trae");
        let state = |registry: &ToolRegistry, config: &AppConfig| {
            let tool = registry.detect_all_for_config(config).remove(0);
            (tool.certified_shared_skill_direct_read, tool.supports_generic_skills)
        };
        let mut config = AppConfig::default();
        assert_eq!(state(&cn, &config), (true, true));
        std::fs::write(&settings, r#"{/* user */"AI.skills.enableAgentsDir":false,}"#).unwrap();
        assert_eq!(state(&cn, &config), (false, false));
        assert_eq!(state(&app, &config), (true, true));
        config.tool_capability_overrides.insert("trae-cn".to_string(), ToolCapabilityOverrides {
            shared_skill_direct_read: Some(true),
            ..Default::default()
        });
        assert_eq!(state(&cn, &config), (false, true));
        config.tool_capability_overrides.clear();
        assert_eq!(state(&cn, &config), (false, false));
        std::fs::write(&settings, "{}").unwrap();
        assert_eq!(state(&cn, &config), (true, true));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn renamed_apps_are_detected_by_bundle_without_inventing_a_second_install() {
        use crate::platform::tool_adapters::MacAppInventory;
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let desktops = [
            create(home),
            crate::adapters::trae_cn::create(home),
        ];
        for (index, bundle) in [
            "com.trae.app",
            "cn.trae.app",
            "com.trae.solo.app",
            "cn.trae.solo.app",
        ]
        .into_iter()
        .enumerate()
        {
            let folder = home.join(index.to_string());
            let contents = folder.join("Renamed.app/Contents");
            std::fs::create_dir_all(&contents).unwrap();
            let mut info = plist::Dictionary::new();
            info.insert("CFBundleIdentifier".into(), bundle.into());
            plist::Value::Dictionary(info)
                .to_file_xml(contents.join("Info.plist"))
                .unwrap();
            let apps = MacAppInventory::scan(&[folder]);
            for (candidate, tool) in desktops.iter().enumerate() {
                let seen = tool.presence_with_apps(&apps);
                assert_eq!(seen.app_detected, candidate == index);
                assert_eq!(
                    seen.cli_detected,
                    candidate == usize::from(index == 1)
                        && crate::platform::tool_adapters::command_exists("traecli")
                );
            }
        }
    }
}
