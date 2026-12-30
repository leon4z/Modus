// Purpose: Move the folders of a built-in agent, and look for known files in one.

use super::*;
use crate::adapters::{ToolAdapter, ToolRegistry};
use crate::platform::env;
use crate::platform::tool_adapters::declared::declared_home;
use crate::platform::tool_capabilities::{
    effective_capabilities::{resolve_effective_capabilities, split_section, CUSTOM_GLOBAL_RULE_FILE},
    mcp_sources::parse_mcp_servers_for_capability,
    rule_sources::discover_rule_sources_for_adapter,
    skills::scan_skills_dir,
    RuleFormat, ToolCapabilityKind,
};
use crate::platform::tool_catalog::{availability, registry::canonical_id};
use serde::Serialize;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// What Modus found in the folder of an agent.
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct FolderContents {
    pub rules: usize,
    pub skills: usize,
    pub servers: usize,
    pub configs: usize,
}

const MISSING: &str = "folder_missing";
const IN_USE: &str = "folder_in_use";
const NOTHING_FOUND: &str = "folder_nothing_found";

/// Checks the folder before saving, so a wrong one never replaces a working one.
/// An empty `folder` goes back to the built-in location.
pub(crate) fn set_tool_folder_domain(
    registry: &mut ToolRegistry,
    home: &Path,
    tool_id: &str,
    default_folder: &str,
    folder: &str,
) -> Result<FolderContents, String> {
    availability::require_tool(tool_id)?;
    let config = app_config::load_config();
    let (change, found) = choose(registry, home, &config, tool_id, default_folder, folder)?;
    // Settings saved while the folder was read stay.
    let saved = app_config::update_config(|config| {
        change.apply(config, home);
        Ok(())
    });
    if let Err(error) = saved {
        registry.follow_settings(home, &config);
        return Err(error);
    }
    Ok(found)
}

/// What the folder holds, or why it is refused. The registry is left as it was.
pub(crate) fn try_tool_folder_domain(
    registry: &mut ToolRegistry,
    home: &Path,
    tool_id: &str,
    default_folder: &str,
    folder: &str,
) -> Result<FolderContents, String> {
    availability::require_tool(tool_id)?;
    let config = app_config::load_config();
    let found = choose(registry, home, &config, tool_id, default_folder, folder).map(|(_, found)| found);
    registry.follow_settings(home, &config);
    found
}

/// Leaves the registry on the new folder, or as it was when the folder is refused.
fn choose(
    registry: &mut ToolRegistry,
    home: &Path,
    config: &app_config::AppConfig,
    tool_id: &str,
    default_folder: &str,
    folder: &str,
) -> Result<(FolderChange, FolderContents), String> {
    const UNKNOWN: &str = "Unknown folder of this tool";
    let id = canonical_id(tool_id);
    let current = registry.get_adapter(&id).ok_or(UNKNOWN)?.agent_folders().into_iter()
        .find(|known| known.default == Path::new(default_folder))
        .ok_or(UNKNOWN)?;
    let chosen = opened(home, folder)?.filter(|chosen| *chosen != current.default);
    if let Some(chosen) = &chosen {
        if used_elsewhere(registry, home, config, &id, &current.default, chosen) {
            return Err(IN_USE.into());
        }
    }
    let mut next = config.clone();
    let change = FolderChange { id, current, chosen };
    change.apply(&mut next, home);
    let FolderChange { id, current, chosen } = &change;
    registry.follow_settings(home, &next);
    let adapter = registry.get_adapter(id).ok_or(UNKNOWN)?;
    let found = contents(adapter, &next, chosen.as_deref().unwrap_or(&current.default));
    if chosen.is_some() && found == FolderContents::default() {
        registry.follow_settings(home, config);
        return Err(NOTHING_FOUND.into());
    }
    Ok((change, found))
}

struct FolderChange {
    id: String,
    current: crate::platform::tool_adapters::AgentFolder,
    chosen: Option<PathBuf>,
}

impl FolderChange {
    fn apply(&self, config: &mut app_config::AppConfig, home: &Path) {
        let Self { id, current, chosen } = self;
        let folders = config.tool_folders.entry(id.to_string()).or_default();
        let default = current.default.to_string_lossy().into_owned();
        match chosen {
            Some(chosen) => folders.insert(default, chosen.to_string_lossy().into_owned()),
            None => folders.remove(&default),
        };
        config.tool_folders.retain(|_, folders| !folders.is_empty());
        // A rule file chosen in the old folder would keep receiving the global rule.
        if let Some(overrides) = config.tool_capability_overrides.get_mut(id) {
            let in_old_folder = overrides.normalized_global_rule_target().is_some_and(|target| {
                declared_home(home, Some(OsStr::new(&target)), "")
                    .is_some_and(|target| target.starts_with(&current.path))
            });
            if in_old_folder {
                overrides.custom_global_rule_target = None;
            }
        }
        config.tool_capability_overrides.retain(|_, overrides| !overrides.is_empty());
    }
}

/// `None` for an empty value.
fn opened(home: &Path, folder: &str) -> Result<Option<PathBuf>, String> {
    let folder = folder.trim();
    if folder.is_empty() {
        return Ok(None);
    }
    let folder: PathBuf = declared_home(home, Some(OsStr::new(folder)), "")
        .ok_or(MISSING)?
        .components()
        .collect();
    if folder.is_dir() { Ok(Some(folder)) } else { Err(MISSING.into()) }
}

/// The home folder, the shared folder and the places of other agents hold files of others. Their
/// built-in folders count even when moved, or going back would lead to a folder in use.
fn used_elsewhere(
    registry: &ToolRegistry,
    home: &Path,
    config: &app_config::AppConfig,
    id: &str,
    default: &Path,
    chosen: &Path,
) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let chosen = real(chosen);
    let shared = env::generic_skills_dir();
    if real(home).starts_with(&chosen) || chosen.starts_with(real(shared.parent().unwrap_or(&shared))) {
        return true;
    }
    let overlaps = |place: &Path| {
        let place = real(place);
        place.is_absolute() && (chosen.starts_with(&place) || place.starts_with(&chosen))
    };
    let built_in = registry.tool_ids().iter().filter_map(|other| registry.get_adapter(other)).any(|adapter| {
        let files = (adapter.id() != id).then(|| adapter.capabilities()).unwrap_or_default();
        adapter.agent_folders().iter()
            .filter(|folder| adapter.id() != id || folder.default != default)
            .any(|folder| overlaps(&folder.default) || overlaps(&folder.path))
            // Such as the settings of an editor, which are not in the folder of the agent.
            || files.iter().any(|file| overlaps(Path::new(split_section(&file.source_path).0)))
    });
    built_in || config.custom_tools.iter()
        .flat_map(|tool| [&tool.rule_directory, &tool.global_rule_file, &tool.rule_file, &tool.skills_dir, &tool.mcp_config, &tool.tool_config])
        .filter(|path| !path.trim().is_empty())
        .filter_map(|path| declared_home(home, Some(OsStr::new(path.trim())), ""))
        .any(|path| overlaps(&path))
}

fn contents(adapter: &dyn ToolAdapter, config: &app_config::AppConfig, folder: &Path) -> FolderContents {
    let mut capabilities =
        resolve_effective_capabilities(adapter.id(), &adapter.capabilities(), config);
    capabilities.retain(|capability| {
        capability.id != CUSTOM_GLOBAL_RULE_FILE
            && (Path::new(&capability.source_path).starts_with(folder)
                // Next to the default folder of Claude Code, inside any other.
                || capability.kind == ToolCapabilityKind::Mcp && adapter.id() == "claude-code")
    });
    let file = |capability: &crate::adapters::ToolCapability| {
        let path = PathBuf::from(split_section(&capability.source_path).0);
        path.is_file().then_some(path)
    };
    let of = |kind: ToolCapabilityKind| capabilities.iter().filter(move |cap| cap.kind == kind);
    let rules = discover_rule_sources_for_adapter(adapter.id(), &capabilities).unwrap_or_default();
    let skills = of(ToolCapabilityKind::Skill)
        .flat_map(|cap| scan_skills_dir(Path::new(&cap.source_path), adapter.id()));
    FolderContents {
        rules: rules.iter()
            .filter(|rule| !matches!(rule.format, RuleFormat::Directory) && !rule.content.trim().is_empty())
            .count(),
        skills: skills.filter(|skill| !skill.broken_symlink).map(|skill| skill.name)
            .collect::<BTreeSet<_>>().len(),
        servers: of(ToolCapabilityKind::Mcp)
            .filter_map(|cap| parse_mcp_servers_for_capability(cap).ok())
            .map(|servers| servers.len()).sum(),
        configs: capabilities.iter()
            .filter(|cap| matches!(cap.kind, ToolCapabilityKind::Mcp | ToolCapabilityKind::OrdinaryConfig))
            .filter_map(file).collect::<BTreeSet<_>>().len(),
    }
}

/// What a folder of an agent Modus does not know seems to hold. Empty when nothing matches.
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct FolderSources {
    pub rule_directory: String,
    pub global_rule_file: String,
    pub skills_dir: String,
    pub mcp_config: String,
    pub tool_config: String,
}

/// Looks at names other agents use, directly in the folder. Files are only read to tell whether
/// they hold MCP servers.
pub(crate) fn find_folder_sources_domain(home: &Path, folder: &str) -> Result<FolderSources, String> {
    let folder = opened(home, folder)?.ok_or(MISSING)?;
    let first = |names: &[&str], matches: &dyn Fn(&Path) -> bool| {
        let found = names.iter().map(|name| folder.join(name)).find(|path| matches(path));
        found.map(|path| path.to_string_lossy().into_owned()).unwrap_or_default()
    };
    let file = |path: &Path| path.is_file();
    let dir = |path: &Path| path.is_dir();
    let settings = ["settings.json", "config.json", "config.toml", "config.yaml", "config.yml"];
    let mcp = first(&["mcp.json", ".mcp.json", "mcp_config.json"], &file);
    Ok(FolderSources {
        rule_directory: first(&["rules"], &dir),
        global_rule_file: first(&["AGENTS.md", "CLAUDE.md", "GEMINI.md"], &file),
        skills_dir: first(&["skills"], &dir),
        mcp_config: if mcp.is_empty() { first(&settings, &holds_servers) } else { mcp },
        tool_config: first(&settings, &file),
    })
}

fn holds_servers(path: &Path) -> bool {
    let small = path.metadata().is_ok_and(|file| file.is_file() && file.len() <= 4 * 1024 * 1024);
    let Some(text) = small.then(|| std::fs::read_to_string(path).ok()).flatten() else {
        return false;
    };
    match path.extension().and_then(OsStr::to_str) {
        Some("toml") => toml::from_str::<toml::Value>(&text)
            .is_ok_and(|file| file.get("mcp_servers").is_some_and(|servers| servers.is_table())),
        Some("json") => serde_json::from_str::<serde_json::Value>(&text)
            .is_ok_and(|file| file.get("mcpServers").is_some_and(|servers| servers.is_object())),
        _ => serde_yaml::from_str::<serde_yaml::Value>(&text)
            .is_ok_and(|file| file.get("mcp_servers").is_some_and(|servers| servers.is_mapping())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_only_taken_when_it_holds_files_of_the_agent() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let write = |path: &str, text: &str| {
            let path = home.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("new/CLAUDE.md", "rule");
        write("new/skills/demo/SKILL.md", "---\nname: demo\ndescription: x\n---\n");
        write("new/.claude.json", r#"{"mcpServers":{"a":{"command":"x"},"b":{"command":"x"}}}"#);
        write("empty/notes.txt", "x");
        write(".codex/AGENTS.md", "codex");
        write(".codex/skills/demo/SKILL.md", "---\nname: demo\ndescription: x\n---\n");
        let mut registry = ToolRegistry::builtin_for_tests(home);
        let default = home.join(".claude").to_string_lossy().into_owned();
        let mut config = app_config::default_config();
        config.tool_capability_overrides.entry("claude-code".into()).or_default()
            .custom_global_rule_target = Some("~/.claude/MINE.md".into());
        let mut choose = |config: &app_config::AppConfig, folder: &str| {
            let result = choose(&mut registry, home, config, "claude-code", &default, folder);
            let now = registry.get_adapter("claude-code").unwrap().config_dir();
            (result, now.strip_prefix(home).unwrap().to_string_lossy().into_owned())
        };
        for (folder, reason) in [
            ("~/none", MISSING),
            ("relative", MISSING),
            ("~/new/CLAUDE.md", MISSING),
            ("~/empty", NOTHING_FOUND),
            ("~/.codex", IN_USE),
            ("~/.codex/skills", IN_USE),
            (home.to_str().unwrap(), IN_USE),
        ] {
            let (result, now) = choose(&config, folder);
            assert_eq!((result.err().unwrap().as_str(), now.as_str()), (reason, ".claude"), "{folder}");
        }

        let (result, now) = choose(&config, " ~/new/ ");
        let (change, found) = result.unwrap();
        // Something else was saved in the meantime.
        config.tool_capability_overrides.entry("codex".into()).or_default()
            .custom_global_rule_target = Some("~/other.md".into());
        let mut next = config.clone();
        change.apply(&mut next, home);
        assert!(next.tool_capability_overrides.remove("codex").is_some());
        assert_eq!(found, FolderContents { rules: 1, skills: 1, servers: 2, configs: 1 });
        assert_eq!(now, "new");
        let new = home.join("new").to_string_lossy().into_owned();
        assert_eq!(next.tool_folders["claude-code"], [(default.clone(), new)].into());
        // It named a file in the folder that is no longer used.
        assert!(next.tool_capability_overrides.is_empty());

        for back in ["", "~/.claude"] {
            std::fs::create_dir_all(home.join(".claude")).unwrap();
            let (result, now) = choose(&next, back);
            let mut restored = next.clone();
            result.unwrap().0.apply(&mut restored, home);
            assert!(restored.tool_folders.is_empty());
            assert_eq!(now, ".claude");
        }
    }

    #[test]
    fn a_folder_with_files_of_another_agent_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let write = |path: &str| {
            let path = home.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "{}").unwrap();
        };
        for file in [".codex/AGENTS.md", "codex/AGENTS.md", "nova/skills/a/SKILL.md", "nova/CLAUDE.md",
            "Library/Application Support/Cursor/User/settings.json"] {
            write(file);
        }
        let folder = |name: &str| home.join(name).to_string_lossy().into_owned();
        let mut registry = ToolRegistry::builtin_for_tests(home);
        let mut config = app_config::default_config();
        let (change, _) = choose(&mut registry, home, &config, "codex", &folder(".codex"), "~/codex").unwrap();
        change.apply(&mut config, home);
        config.custom_tools.push(serde_json::from_str(r#"{"skills_dir":"~/nova/skills"}"#).unwrap());
        // Codex can always go back to its own folder.
        for taken in ["~/.codex", "~/codex", "~/nova", "~/nova/skills/a", "~/Library/Application Support/Cursor/User"] {
            let result = choose(&mut registry, home, &config, "claude-code", &folder(".claude"), taken);
            assert_eq!(result.err().as_deref(), Some(IN_USE), "{taken}");
        }
    }

    #[test]
    fn known_files_are_found_and_the_rest_is_left_to_the_user() {
        let tmp = tempfile::tempdir().unwrap();
        let at = |path: &str| tmp.path().join(path).to_string_lossy().into_owned();
        let find = |folder: &str| find_folder_sources_domain(tmp.path(), folder);
        assert_eq!(find("").unwrap_err(), MISSING);
        assert_eq!(find("~/none").unwrap_err(), MISSING);
        std::fs::create_dir_all(at("mine/skills")).unwrap();
        std::fs::write(at("mine/CLAUDE.md"), "x").unwrap();
        std::fs::write(at("mine/settings.json"), r#"{"theme":"dark"}"#).unwrap();
        let mut expected = FolderSources {
            global_rule_file: at("mine/CLAUDE.md"),
            skills_dir: at("mine/skills"),
            tool_config: at("mine/settings.json"),
            ..Default::default()
        };
        assert_eq!(find("~/mine").unwrap(), expected);
        // One settings file can hold both.
        std::fs::write(at("mine/settings.json"), r#"{"mcpServers":{}}"#).unwrap();
        expected.mcp_config = at("mine/settings.json");
        assert_eq!(find("~/mine").unwrap(), expected);
        std::fs::write(at("mine/mcp.json"), "{}").unwrap();
        expected.mcp_config = at("mine/mcp.json");
        assert_eq!(find("~/mine").unwrap(), expected);
    }
}
