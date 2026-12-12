// Purpose: Antigravity 2.x installation probes and verified user-level sources.

use crate::adapters::{ToolAdapter, ToolCapabilityAction as Action};
use crate::platform::tool_adapters::declared::{
    native_user_source, DeclaredCapability, DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    ToolCapabilityFormat as Format, ToolCapabilityKind as Kind, ToolCapabilityScope as Scope,
};
use crate::platform::tool_catalog::registry;
use std::path::Path;

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    let definition = registry::definition("antigravity-2").expect("Antigravity catalog definition");
    let config = definition.config_dir.resolve_path(home);
    let shared = home.join(".agents/skills");
    Box::new(
        DeclaredToolAdapter::new(
            definition.id,
            definition.name,
            definition.icon,
            config.clone(),
            capabilities(home, &config, &shared),
        )
        .with_skills_dir(config.join("skills"))
        .with_generic_skills(false)
        .with_mac_app(home, "com.google.antigravity", Some(2))
        .with_mac_app(home, "com.google.antigravity-ide", Some(2))
        .with_detection_commands(&["agy"]),
    )
}

fn capabilities(home: &Path, config: &Path, shared: &Path) -> Vec<DeclaredCapability> {
    vec![
        native_user_source(
            "global-rules",
            Kind::Rule,
            Scope::Global,
            Format::Markdown,
            &home.join(".gemini/GEMINI.md"),
            "Global rules",
            &[Action::Inject],
        ),
        native_user_source(
            "direct-rule-files",
            Kind::Rule,
            Scope::Global,
            Format::Directory,
            &config.join("rules"),
            "Rules directory",
            &[],
        ),
        native_user_source(
            "shared-skills",
            Kind::Skill,
            Scope::Shared,
            Format::SkillDirectory,
            shared,
            "Shared Skills",
            &[],
        ),
        native_user_source(
            "skills",
            Kind::Skill,
            Scope::Tool,
            Format::SkillDirectory,
            &config.join("skills"),
            "Skills",
            &[Action::Copy, Action::Edit, Action::Save, Action::Delete],
        ),
        native_user_source(
            "antigravity-mcp",
            Kind::Mcp,
            Scope::Global,
            Format::Json,
            &config.join("mcp_config.json#mcpServers"),
            "MCP configuration",
            &[Action::Edit, Action::Save],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool_capabilities::ToolCapabilityAccess;

    #[test]
    fn native_capabilities_grant_only_certified_writes() {
        let home = Path::new("/home/example");
        let sources = create(home).capabilities();
        let source = |id| sources.iter().find(|source| source.id == id).unwrap();
        let rules = source("global-rules");
        assert_eq!(rules.source_path, "/home/example/.gemini/GEMINI.md");
        assert!(rules.has_supported_action(&Action::Inject));
        assert_eq!(
            source("direct-rule-files").access,
            ToolCapabilityAccess::ReadOnly
        );
        assert_eq!(
            source("shared-skills").source_path,
            "/home/example/.agents/skills"
        );
        assert_eq!(
            source("shared-skills").access,
            ToolCapabilityAccess::ReadOnly
        );
        assert!(source("skills").has_supported_action(&Action::Copy));
        assert!(source("skills").has_supported_action(&Action::Save));
        assert!(!source("skills").has_supported_action(&Action::Install));
        assert!(source("antigravity-mcp").has_supported_action(&Action::Save));
        assert!(!source("antigravity-mcp").has_supported_action(&Action::Delete));
    }

    #[test]
    fn reads_only_direct_markdown_rules_without_granting_directory_writes() {
        let home = tempfile::tempdir().unwrap();
        let rules = home.path().join(".gemini/config/rules");
        std::fs::create_dir_all(rules.join("nested")).unwrap();
        std::fs::write(
            rules.join("DIRECT.md"),
            "---\ntrigger: always_on\n---\nrule",
        )
        .unwrap();
        std::fs::write(rules.join("nested/hidden.md"), "nested").unwrap();
        std::fs::write(rules.join("ignored.txt"), "ignored").unwrap();
        let adapter = create(home.path());
        let sources = adapter.read_rules().unwrap();
        assert_eq!(sources.len(), 1);
        assert!(sources[0].content.contains("trigger: always_on"));
        assert!(adapter.write_rule(&sources[0].path, "replacement").is_err());
    }
}
