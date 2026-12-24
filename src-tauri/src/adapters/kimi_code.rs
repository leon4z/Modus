// Purpose: Kimi Code user-level sources and client detection.

use crate::adapters::ToolAdapter;
use crate::platform::tool_adapters::official_cli_exists;
use crate::platform::tool_adapters::declared::{
    agents_markdown_target, native_user_source, DeclaredCapability, DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    ToolCapabilityAction::{Copy, Delete, Edit, Install, Save, Uninstall},
    ToolCapabilityFormat, ToolCapabilityKind, ToolCapabilityScope,
};
use crate::platform::tool_catalog::registry;
use std::path::Path;

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    let definition = registry::definition("kimi-code").expect("missing Kimi Code catalog definition");
    let root = definition.config_dir.resolve_path(home);
    Box::new(
        DeclaredToolAdapter::new(
            definition.id,
            definition.name,
            definition.icon,
            root.clone(),
            capabilities(&root),
        )
        .with_skills_dir(root.join("skills"))
        .with_generic_skills(true)
        .with_mac_app(home, "com.kimi.code.desktop", None)
        // The retired Python kimi-cli uses the same command name but keeps its files in ~/.kimi.
        .with_cli_probe(|| official_cli_exists("kimi", ".kimi-code/bin", "@moonshot-ai/kimi-code")),
    )
}

fn capabilities(root: &Path) -> Vec<DeclaredCapability> {
    vec![
        agents_markdown_target(root),
        native_user_source(
            "agent-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityFormat::SkillDirectory,
            &root.join("skills"),
            "Skills",
            &[Edit, Save, Install, Copy, Uninstall, Delete],
        ),
        native_user_source(
            "shared-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Shared,
            ToolCapabilityFormat::SkillDirectory,
            &crate::platform::env::generic_skills_dir(),
            "Shared Skills",
            &[],
        ),
        native_user_source(
            "mcp-config",
            ToolCapabilityKind::Mcp,
            ToolCapabilityScope::Global,
            ToolCapabilityFormat::Json,
            &root.join("mcp.json#mcpServers"),
            "MCP configuration",
            &[Edit, Save],
        ),
        native_user_source(
            "ordinary-config",
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            ToolCapabilityFormat::Toml,
            &root.join("config.toml"),
            "config.toml",
            &[Edit, Save],
        ),
    ]
}
