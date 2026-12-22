// Purpose: DeepSeek Harness Desktop presence and its bounded Cordis and user file sources.

use crate::adapters::{ToolAdapter, ToolCapabilityAction as Action};
use crate::platform::tool_adapters::declared::{
    native_user_source, DeclaredCapability, DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    normalized_path, ToolCapabilityAccess, ToolCapabilityFormat as Format,
    ToolCapabilityKind as Kind, ToolCapabilityScope as Scope,
};
use crate::platform::tool_catalog::{availability, registry};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    let definition =
        registry::definition("deepseek-harness").expect("DeepSeek Harness catalog definition");
    let enabled = availability::is_available(definition.id);
    let dsh_home_value = std::env::var_os("DSH_HOME");
    let dsh_home = if enabled {
        resolve_home(home, dsh_home_value.as_deref(), ".dsh")
    } else {
        declared_home(home, dsh_home_value.as_deref(), ".dsh")
    };
    let agents_override = std::env::var_os("DSH_AGENTS_HOME");
    let agents_home = if enabled {
        match agents_override
            .as_deref()
            .and_then(OsStr::to_str)
            .map(str::trim)
        {
            Some("") => Some(home.join(".agents")),
            Some("~") => Some(home.to_owned()),
            _ => resolve_home(home, agents_override.as_deref(), ".agents"),
        }
    } else {
        None
    };
    let mut adapter = DeclaredToolAdapter::new(
        definition.id,
        definition.name,
        definition.icon,
        dsh_home.clone().unwrap_or_default(),
        capabilities(dsh_home.as_deref(), agents_home.as_deref()),
    )
    .with_mac_app(home, "com.deepseek.dsh", None);
    if let Some(root) = dsh_home {
        adapter = adapter.with_skills_dir(root.join("skills"));
    }
    if agents_home.is_some_and(|root| matches_modus_shared_root(&root.join("skills"))) {
        adapter = adapter.with_generic_skills(false);
    }
    Box::new(adapter)
}

fn resolve_home(home: &Path, value: Option<&OsStr>, default: &str) -> Option<PathBuf> {
    let resolved = declared_home(home, value, default)?;
    if value.is_none() {
        return Some(resolved);
    }
    let directory_or_missing = match resolved.symlink_metadata() {
        Ok(_) => resolved.is_dir(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    };
    directory_or_missing.then_some(resolved)
}

fn declared_home(home: &Path, value: Option<&OsStr>, default: &str) -> Option<PathBuf> {
    let Some(value) = value else {
        return Some(home.join(default));
    };
    let value = value.to_str()?.trim();
    if value.contains(['#', '*']) {
        return None;
    }
    let resolved = match value.strip_prefix("~/") {
        Some(relative) if Path::new(relative).is_relative() && !relative.is_empty() => {
            home.join(relative)
        }
        _ => PathBuf::from(value),
    };
    (resolved.is_absolute()
        && !resolved
            .components()
            .any(|component| component == Component::ParentDir))
    .then_some(resolved)
}

fn matches_modus_shared_root(path: &Path) -> bool {
    let shared = crate::platform::env::generic_skills_dir();
    match (path.canonicalize(), shared.canonicalize()) {
        (Ok(path), Ok(shared)) => path == shared,
        _ => normalized_path(path) == normalized_path(&shared),
    }
}

fn capabilities(home: Option<&Path>, agents_home: Option<&Path>) -> Vec<DeclaredCapability> {
    let mut sources = Vec::new();
    if let Some(home) = home {
        sources.extend([
            native_user_source(
                "global-rules",
                Kind::Rule,
                Scope::Global,
                Format::Markdown,
                &home.join("AGENTS.md"),
                "Global rules",
                &[Action::Create, Action::Edit, Action::Save, Action::Inject],
            ),
            native_user_source(
                "skills",
                Kind::Skill,
                Scope::Tool,
                Format::SkillDirectory,
                &home.join("skills"),
                "Skills",
                &[Action::Copy, Action::Edit, Action::Save, Action::Delete, Action::Uninstall],
            ),
            native_user_source(
                "dsh-mcp-desktop",
                Kind::Mcp,
                Scope::Global,
                Format::Yaml,
                &home.join("profiles/desktop/cordis.patch.yml#cordis-desktop-servers"),
                "Desktop profile",
                &[Action::Edit, Action::Save],
            ),
            native_user_source(
                "dsh-mcp-home",
                Kind::Mcp,
                Scope::Global,
                Format::Yaml,
                &home.join("cordis.patch.yml#cordis-user-insert"),
                "User override",
                &[Action::Edit, Action::Save],
            ),
            native_user_source(
                "dsh-config-desktop",
                Kind::OrdinaryConfig,
                Scope::Global,
                Format::Yaml,
                &home.join("profiles/desktop/cordis.patch.yml"),
                "Desktop · cordis.patch.yml",
                &[Action::Edit, Action::Save],
            ),
            native_user_source(
                "dsh-config-home",
                Kind::OrdinaryConfig,
                Scope::Global,
                Format::Yaml,
                &home.join("cordis.patch.yml"),
                "User · cordis.patch.yml",
                &[Action::Edit, Action::Save],
            ),
        ]);
    }
    if let Some(agents_home) = agents_home {
        if home.is_some_and(|root| normalized_path(root) != normalized_path(agents_home)) {
            sources.push(native_user_source(
                "shared-agents",
                Kind::Rule,
                Scope::Global,
                Format::Markdown,
                &agents_home.join("AGENTS.md"),
                "Shared · AGENTS.md",
                &[Action::Edit, Action::Save],
            ));
        }
        let shared = agents_home.join("skills");
        let mut source = native_user_source(
            "shared-skills",
            Kind::Skill,
            Scope::Shared,
            Format::SkillDirectory,
            &shared,
            "Shared Skills",
            &[],
        );
        if !matches_modus_shared_root(&shared) {
            source.access = ToolCapabilityAccess::Unsupported;
            source.action_evidence.clear();
            source.notes = "DeepSeek Harness uses a different shared Skills root.";
        }
        sources.push(source);
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool_capabilities::ToolCapabilityAccess;

    #[test]
    fn resolves_only_absolute_or_home_relative_explicit_roots() {
        let home = Path::new("/home/example");
        assert_eq!(resolve_home(home, None, ".dsh"), Some(home.join(".dsh")));
        for (input, expected) in [
            ("~/dsh-dev", Some(home.join("dsh-dev"))),
            ("/alternate", Some(PathBuf::from("/alternate"))),
            ("", None),
            ("dsh", None),
            ("~//outside", None),
            ("~/../outside", None),
            ("/alternate#invalid", None),
            ("/alternate*", None),
        ] {
            assert_eq!(
                resolve_home(home, Some(OsStr::new(input)), ".dsh"),
                expected
            );
        }
        let file = tempfile::NamedTempFile::new().unwrap();
        assert_eq!(
            resolve_home(home, Some(file.path().as_os_str()), ".dsh"),
            None
        );
    }

    #[test]
    fn invalid_home_does_not_expose_default_mcp_or_rules() {
        let agents = Path::new("/alternate/agents");
        let sources = capabilities(None, Some(agents));
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].source_path, "/alternate/agents/skills");
    }

    #[test]
    fn native_mcp_and_settings_are_scoped_to_the_same_two_patches() {
        let sources = capabilities(Some(Path::new("/alternate/dsh")), None);
        let source = |id| sources.iter().find(|source| source.id == id).unwrap();
        assert!(source("global-rules")
            .action_evidence
            .iter()
            .any(|evidence| evidence.action == Action::Inject));
        assert!(source("skills")
            .action_evidence
            .iter()
            .any(|evidence| evidence.action == Action::Save));
        let mcp: Vec<_> = sources.iter().filter(|cap| cap.kind == Kind::Mcp).collect();
        assert_eq!(mcp.len(), 2);
        assert!(mcp
            .iter()
            .all(|cap| cap.access == ToolCapabilityAccess::Writable));
        for cap in mcp {
            assert!(sources.iter().any(|file| file.kind == Kind::OrdinaryConfig
                && cap.source_path.split('#').next() == Some(file.source_path.as_str())));
        }
    }

    #[test]
    fn shared_instructions_do_not_duplicate_or_redirect_local_injection() {
        let root = Path::new("/example/local");
        let shared = Path::new("/example/shared");
        assert!(!capabilities(Some(root), Some(root))
            .iter()
            .any(|cap| cap.id == "shared-agents"));
        let sources = capabilities(Some(root), Some(shared));
        let other = sources
            .iter()
            .find(|cap| cap.id == "shared-agents")
            .unwrap();
        assert_eq!(other.source_path, "/example/shared/AGENTS.md");
        assert!(!other
            .action_evidence
            .iter()
            .any(|action| action.action == Action::Inject));
    }
}
