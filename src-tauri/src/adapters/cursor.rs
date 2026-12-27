// Purpose: Grok Build retains the Cursor identity and exposes separate desktop and TUI files.

use crate::adapters::ToolAdapter;
use crate::platform::tool_adapters::declared::{
    ide_settings, native_user_source, DeclaredCapability, DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    ToolCapabilityAction::*, ToolCapabilityFormat::*, ToolCapabilityKind::*, ToolCapabilityScope::*,
};
use crate::platform::tool_catalog::registry;
use std::path::Path;

pub(crate) const DEFAULT_RULE: &str = "rules/AGENTS.mdc";
pub(crate) const MDC_HEADER: &str = "---\nalwaysApply: true\n---\n\n";

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    let definition = registry::definition("cursor").expect("missing Grok Build catalog definition");
    Box::new(
        DeclaredToolAdapter::new(
            definition.id,
            definition.name,
            definition.icon,
            definition.config_dir.resolve_path(home),
            capabilities(home),
        )
        .with_agent_folder(home.join(".cursor"), &["APP", "CLI"])
        .with_agent_folder(home.join(".grok"), &["CLI"])
        .with_skills_dir(home.join(".cursor/skills"))
        .with_generic_skills(true)
        .with_mac_app(home, "com.todesktop.230313mzl4w4u92", None)
        .with_detection_commands(&["cursor-agent", "grok"]),
    )
}

fn capabilities(home: &Path) -> Vec<DeclaredCapability> {
    let rules = &[Create, Edit, Save, Delete];
    let skills = &[Edit, Save, Install, Copy, Uninstall, Delete];
    let edit = &[Edit, Save];
    let mut sources = vec![
        native_user_source(
            "cursor-user-rules",
            Rule,
            Global,
            Mdc,
            &home.join(".cursor/rules"),
            "Cursor · rules",
            rules,
        ),
        native_user_source(
            "grok-user-rules",
            Rule,
            Global,
            Directory,
            &home.join(".grok/rules"),
            "Grok TUI · rules",
            rules,
        ),
        native_user_source(
            "agents-rule",
            Rule,
            Global,
            Mdc,
            &home.join(".cursor").join(DEFAULT_RULE),
            "Grok Build · AGENTS.mdc",
            &[Create, Edit, Save, Inject],
        ),
        native_user_source(
            "dedicated-skills",
            Skill,
            Tool,
            SkillDirectory,
            &home.join(".cursor/skills"),
            "Cursor · skills",
            skills,
        ),
        native_user_source(
            "grok-skills",
            Skill,
            Tool,
            SkillDirectory,
            &home.join(".grok/skills"),
            "Grok TUI · skills",
            skills,
        ),
        native_user_source(
            "shared-skills",
            Skill,
            Shared,
            SkillDirectory,
            &crate::platform::env::generic_skills_dir(),
            "Shared Skills",
            &[Copy],
        ),
        native_user_source(
            "cursor-desktop-mcp",
            Mcp,
            Global,
            Jsonc,
            &home.join(".cursor/mcp.json#mcpServers"),
            "Cursor · mcp.json",
            edit,
        ),
        native_user_source(
            "grok-tui-mcp",
            Mcp,
            Global,
            Toml,
            &home.join(".grok/config.toml#mcp_servers"),
            "Grok TUI · config.toml",
            edit,
        ),
        native_user_source(
            "ordinary-config",
            OrdinaryConfig,
            Global,
            Json,
            &home.join(".cursor/cli-config.json"),
            "Cursor Agent · cli-config.json",
            edit,
        ),
        native_user_source(
            "grok-tui-config",
            OrdinaryConfig,
            Global,
            Toml,
            &home.join(".grok/config.toml"),
            "Grok TUI · config.toml",
            edit,
        ),
        ide_settings(home, "Cursor"),
    ];
    // These instruction files are only managed when already present. No implicit injection.
    for (id, path, label) in [
        ("grok-agents", ".grok/AGENTS.md", "Grok TUI · AGENTS.md"),
        ("grok-agent", ".grok/AGENT.md", "Grok TUI · AGENT.md"),
        ("grok-claude", ".grok/CLAUDE.md", "Grok TUI · CLAUDE.md"),
        (
            "grok-claude-local",
            ".grok/CLAUDE.local.md",
            "Grok TUI · CLAUDE.local.md",
        ),
        ("cursor-agents", ".cursor/AGENTS.md", "Cursor · AGENTS.md"),
        ("cursor-agent", ".cursor/AGENT.md", "Cursor · AGENT.md"),
        ("cursor-claude", ".cursor/CLAUDE.md", "Cursor · CLAUDE.md"),
        (
            "cursor-claude-local",
            ".cursor/CLAUDE.local.md",
            "Cursor · CLAUDE.local.md",
        ),
    ] {
        sources.push(native_user_source(
            id,
            Rule,
            Global,
            Markdown,
            &home.join(path),
            label,
            edit,
        ));
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::ToolCapabilitySourceConfidence;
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
            .all(|capability| capability.source_confidence
                == ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior));
        assert!(capabilities
            .iter()
            .filter(|capability| !capability.action_evidence.is_empty())
            .all(|capability| capability
                .action_evidence
                .iter()
                .all(|evidence| evidence.version.is_none() && evidence.verified_at.is_none())));
        assert!(capabilities
            .iter()
            .any(|c| c.source_path.ends_with(".cursor/rules")));
        assert!(capabilities
            .iter()
            .any(|c| c.source_path.ends_with(".grok/rules")));
        let targets: Vec<_> = capabilities
            .iter()
            .filter(|c| c.has_supported_action(&Inject))
            .map(|c| c.source_path.as_str())
            .collect();
        assert_eq!(targets, ["/Users/example/.cursor/rules/AGENTS.mdc"]);

        let skill_projections =
            project_capabilities("cursor", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
                && projection.evidence.source_path == "/Users/example/.cursor/skills"
        }));
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ProjectedAction::Read)
                && !projection.allows(&ProjectedAction::Install)
        }));

        let mcp_projections =
            project_capabilities("cursor", ToolCapabilityModule::Mcp, &capabilities);
        assert!(mcp_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::McpGlobalConfig
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == "/Users/example/.cursor/mcp.json#mcpServers"
        }));

        let config_projections = project_capabilities(
            "cursor",
            ToolCapabilityModule::OrdinaryConfig,
            &capabilities,
        );
        assert!(config_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::OrdinaryConfigFile
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == "/Users/example/.cursor/cli-config.json"
        }));
    }

    #[test]
    fn cursor_rules_are_recursive_grok_rules_are_direct_and_fixed_files_are_existing_only() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let adapter = create(home);
        let fixed = home.join(".grok/AGENTS.md");
        assert!(adapter.write_rule(fixed.to_str().unwrap(), "new").is_err());
        for root in [".cursor/rules", ".grok/rules"] {
            std::fs::create_dir_all(home.join(root).join("nested")).unwrap();
            for name in ["same.md", "desktop.mdc", "nested/deep.mdc"] {
                std::fs::write(home.join(root).join(name), "probe").unwrap();
            }
        }
        std::fs::write(&fixed, "before").unwrap();
        std::fs::write(home.join(".cursor/rules/AGENTS.mdc"), MDC_HEADER).unwrap();
        adapter
            .write_rule(fixed.to_str().unwrap(), "after")
            .unwrap();
        let rules = adapter.read_rules().unwrap();
        assert_eq!(rules.iter().filter(|r| r.label == "AGENTS.mdc").count(), 1);
        assert_eq!(rules.iter().filter(|r| r.label == "same.md").count(), 2);
        assert_eq!(rules.iter().filter(|r| r.label == "desktop.mdc").count(), 1);
        assert_eq!(rules.iter().filter(|r| r.label == "deep.mdc").count(), 1);
        assert!(rules
            .iter()
            .any(|r| r.path.ends_with(".cursor/rules/nested/deep.mdc")));
        assert_eq!(std::fs::read_to_string(fixed).unwrap(), "after");
        assert!(adapter
            .write_rule(home.join(".grok/rules/bad.mdc").to_str().unwrap(), "no")
            .is_err());
    }

    #[test]
    fn read_mcp_servers_maps_cursor_user_mcp_servers() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join(".cursor");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(
            config_dir.join("mcp.json"),
            r#"{
              "mcpServers": {
                "enabled-demo": { "command": "node" },
                "disabled-demo": { "command": "node", "disabled": true }
              }
            }"#,
        )
        .unwrap();
        let adapter = create(tmp.path());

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
