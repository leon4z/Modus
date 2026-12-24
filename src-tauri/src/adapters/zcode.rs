// Purpose: ZCode user-level sources and client detection.

use crate::adapters::ToolAdapter;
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
    let definition = registry::definition("zcode").expect("missing ZCode catalog definition");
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
        .with_mac_app(home, "dev.zcode.app", None)
        .with_cli_probe(|| dirs::home_dir().is_some_and(|home| official_cli_installed(&home))),
    )
}

// The official `zcode` command is a plain script that starts this file. Unofficial packages use the
// same command name, so the installed program is checked instead of the command.
fn official_cli_installed(home: &Path) -> bool {
    home.join(".zcode/runtime/current/bin/zcode.mjs").is_file()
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
            &root.join("cli/config.json#mcp.servers"),
            "MCP configuration",
            &[Edit, Save],
        ),
        native_user_source(
            "ordinary-config",
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            ToolCapabilityFormat::Json,
            &root.join("cli/config.json"),
            "config.json",
            &[Edit, Save],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn cli_is_the_official_install_and_not_another_zcode_command() {
        let home = tempfile::tempdir().unwrap();
        let command = home.path().join(".local/bin/zcode");
        fs::create_dir_all(command.parent().unwrap()).unwrap();
        fs::write(&command, "").unwrap();
        fs::create_dir_all(home.path().join(".zcode/cli")).unwrap();
        assert!(!official_cli_installed(home.path()));

        // The official installer unpacks a release and points `current` at it.
        let runtime = home.path().join(".zcode/runtime");
        let release = runtime.join("releases/4.2.0");
        fs::create_dir_all(release.join("bin")).unwrap();
        fs::write(release.join("bin/zcode.mjs"), "").unwrap();
        std::os::unix::fs::symlink(&release, runtime.join("current")).unwrap();
        assert!(official_cli_installed(home.path()));
    }
}
