// Purpose: Tauri command adapters for the Agents page.

use super::editing::{self, OpenedItem};
use super::general::{self, Personal, Scene};
use super::places::Places;
use super::{
    claude_code, codex, plugins, profiles, projects, removal, AgentContext, ContextItem, Hook, LoadState, Origin,
    PluginSummary, Section,
};
use crate::adapters::{DetectedTool, RuleFormat, Seen, ToolRegistry};
use crate::domains::mcp::list_mcp_config_sources_domain;
use crate::domains::skills::{detected_tool_can_read_shared_skills, list_detected_tool_skills};
use crate::platform::env;
use crate::platform::tool_adapters::members::split_member;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

/// Lists recorded paths without opening them, so projects the user has not picked never raise
/// a macOS permission prompt.
#[tauri::command(async)]
pub fn list_agent_projects() -> Vec<String> {
    projects::recorded(&env::home_dir(), &crate::platform::config::load_config())
}

#[tauri::command(async)]
pub fn get_agent_context(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    project: Option<String>,
) -> Result<AgentContext, String> {
    inspect(&registry, &tool_id, opened(project)?.as_ref())
}

/// Names one listed item. One file may hold servers of the user and of a project with equal names.
#[derive(Deserialize)]
pub struct ItemRef {
    kind: Section,
    path: String,
    name: String,
    origin: Origin,
    plugin: Option<String>,
}

impl ItemRef {
    fn find<'a>(&self, context: &'a AgentContext) -> Result<&'a ContextItem, String> {
        let items = match self.kind {
            Section::Rules => &context.rules,
            Section::Mcp => &context.mcp,
            _ => return Err(editing::READ_ONLY.into()),
        };
        items
            .iter()
            .find(|item| {
                (item.path == self.path && item.name == self.name)
                    && (item.origin == self.origin && item.plugin == self.plugin)
            })
            .ok_or_else(|| "item_gone".into())
    }
}

/// The text of a rule or an MCP server the Rules and MCP pages do not manage.
#[tauri::command(async)]
pub fn read_agent_item(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    project: Option<String>,
    item: ItemRef,
) -> Result<OpenedItem, String> {
    let project = opened(project)?;
    let context = inspect(&registry, &tool_id, project.as_ref())?;
    editing::open(project.as_ref(), item.find(&context)?)
}

#[tauri::command(async)]
pub fn save_agent_item(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    project: String,
    item: ItemRef,
    content: String,
    revision: String,
) -> Result<OpenedItem, String> {
    let _turn = crate::platform::lock::files()?;
    let config = crate::platform::config::load_config();
    let id = {
        let registry = registry.lock().unwrap();
        crate::domains::tools::canonical_active_tool_id(&registry, &config, split_member(&tool_id).0)?
    };
    let project = projects::Project::open(Path::new(&project))?;
    let context = inspect(&registry, &tool_id, Some(&project))?;
    let backups = env::backups_dir().join("projects").join(&id);
    let item = item.find(&context)?;
    editing::save(&project, item, &content, &revision, &backups)
}

/// One hook as written, keys included.
#[tauri::command(async)]
pub fn read_agent_hook(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    project: Option<String>,
    id: String,
) -> Result<String, String> {
    hook_text(&registry, &tool_id, project, &id)
}

pub(crate) fn hook_text(
    registry: &Mutex<ToolRegistry>,
    tool: &str,
    project: Option<String>,
    id: &str,
) -> Result<String, String> {
    let hooks = look(registry, tool, project)?.hooks;
    hooks
        .iter()
        .flatten()
        .find(|hook| hook.id == id)
        .and_then(Hook::definition_text)
        .ok_or_else(|| "hook_gone".into())
}

/// Deletes one hook of the user. Returns where the file was backed up, or nothing for a folder,
/// which goes to the Trash.
#[tauri::command(async)]
pub fn remove_agent_hook(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    project: Option<String>,
    id: String,
) -> Result<Option<PathBuf>, String> {
    let _turn = crate::platform::lock::files()?;
    delete_hook(&registry, &tool_id, project, &id)
}

fn enabled(registry: &Mutex<ToolRegistry>, address: &str) -> Result<String, String> {
    let config = crate::platform::config::load_config();
    let registry = registry.lock().unwrap();
    registry.settings_of(address)?;
    crate::domains::tools::canonical_active_tool_id(&registry, &config, split_member(address).0)
}

/// The caller holds the lock on the files.
pub(crate) fn delete_hook(
    registry: &Mutex<ToolRegistry>,
    tool: &str,
    project: Option<String>,
    id: &str,
) -> Result<Option<PathBuf>, String> {
    let owner = enabled_for_hooks(registry, tool)?;
    let project = opened(project)?;
    let read = || deletable_hook(registry, tool, project.as_ref(), id);
    let trash = |path: &Path| crate::domains::skills::repositories::trash_entry(path).map(|_| ());
    let backups = env::backups_dir().join("hooks").join(&owner);
    // Codex keeps what the user approved under the position of each command.
    removal::remove(read, owner == "codex", &backups, trash)
}

/// OpenClaw members share their hooks, except the ones in the folder of each.
fn own_folder(registry: &Mutex<ToolRegistry>, address: &str) -> Result<Option<PathBuf>, String> {
    let registry = registry.lock().unwrap();
    let seen = registry.of(address)?;
    Ok(seen.member().filter(|member| !member.own_settings).map(|member| member.root.clone()))
}

fn enabled_for_hooks(registry: &Mutex<ToolRegistry>, address: &str) -> Result<String, String> {
    let agent = own_folder(registry, address)?.map(|_| split_member(address).0);
    enabled(registry, agent.unwrap_or(address))
}

fn deletable_hook(
    registry: &Mutex<ToolRegistry>,
    address: &str,
    project: Option<&projects::Project>,
    id: &str,
) -> Result<Hook, String> {
    let mut hooks = inspect(registry, address, project)?.hooks.into_iter().flatten();
    let hook = hooks.find(|hook| hook.id == id).ok_or("hook_gone")?;
    if let Some(folder) = own_folder(registry, address)? {
        // The workspace can be the very folder of OpenClaw, where the shared hooks are.
        let common = registry.lock().unwrap().get_adapter(split_member(address).0).map(|agent| agent.config_dir().join("hooks"));
        let file = Path::new(&hook.path).canonicalize().map_err(|_| "hook_gone")?;
        let inside = |folder: &Path| folder.canonicalize().is_ok_and(|folder| file.starts_with(folder));
        if !inside(&folder) || common.is_some_and(|common| inside(&common)) {
            return Err("members_share".into());
        }
    }
    Ok(hook)
}

/// The hook `delete_hook` would delete, to show it first.
pub(crate) fn hook_to_delete(
    registry: &Mutex<ToolRegistry>,
    tool: &str,
    project: Option<String>,
    id: &str,
) -> Result<Hook, String> {
    enabled_for_hooks(registry, tool)?;
    deletable_hook(registry, tool, opened(project)?.as_ref(), id)
}

fn opened(project: Option<String>) -> Result<Option<projects::Project>, String> {
    project
        .map(|path| projects::Project::open(Path::new(&path)))
        .transpose()
}

fn inspect(
    registry: &Mutex<ToolRegistry>,
    id: &str,
    project: Option<&projects::Project>,
) -> Result<AgentContext, String> {
    // Only the registry needs the lock, so reading a large project does not hold up other pages.
    let (id, personal, places, fixed) = {
        let registry = registry.lock().unwrap();
        let seen = registry.of(id)?;
        let id = seen.agent().to_string();
        let tool = seen
            .detect_all()
            .into_iter()
            .find(|tool| tool.id == id && tool.detected);
        let (personal, places) = tool.map(|tool| (personal(&registry, &seen, &tool), places(&seen, &tool))).unwrap_or_default();
        let fixed = seen.member().is_some_and(|member| member.settings_linked);
        (id, personal, places, fixed)
    };
    let mut found =
        context(&id, project, personal, &places).ok_or_else(|| "unsupported_agent".to_string())?;
    let removable = crate::domains::discover::removable_plugins(&id);
    for plugin in found.plugins.iter_mut().flatten() {
        plugin.id = plugin.id.take().filter(|id| removable(id) && !fixed);
        plugin.own &= !fixed;
    }
    for hook in found.hooks.iter_mut().flatten().filter(|_| fixed) {
        hook.removable = None;
    }
    Ok(found)
}

fn places(seen: &Seen, tool: &DetectedTool) -> Places {
    let mut places = Places::of(&env::home_dir(), tool);
    places.workspace = seen.member().filter(|member| !member.own_settings).map(|member| member.root.clone());
    places
}

/// The plugins an agent has for all projects, by the names its own command uses. `member` is the
/// built-in folder of the agent, and the one that a member has instead.
pub(crate) fn installed_plugins(id: &str, member: Option<(&Path, &Path)>) -> Result<Vec<String>, String> {
    let home = env::home_dir();
    let mut places = Places::saved(&home, id);
    if let Some((default, folder)) = member {
        places = places.in_folder(&home, default, folder);
    }
    let scene = Scene::new(&home, profiles::profile(id).ok_or("not_found")?, None, &places);
    let mut context = AgentContext::default();
    let found = plugins::installed(&scene, &mut context).unwrap_or_default();
    // A record that cannot be read must not look like an empty one.
    if !context.unknown.is_empty() {
        return Err("unknown_state".into());
    }
    Ok(found.into_iter().filter_map(|plugin| plugin.summary.id).collect())
}

/// Moves a plugin the user put there by hand to the Trash.
#[tauri::command(async)]
pub fn trash_agent_plugin(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    path: String,
) -> Result<(), String> {
    let _turn = crate::platform::lock::files()?;
    delete_own_plugin(&registry, &tool_id, &path)
}

/// The caller holds the lock on the files.
pub(crate) fn delete_own_plugin(
    registry: &Mutex<ToolRegistry>,
    tool: &str,
    path: &str,
) -> Result<(), String> {
    enabled(registry, tool)?;
    let plugins = inspect(registry, tool, None)?.plugins;
    let own = plugins.iter().flatten().any(|plugin| plugin.own && plugin.path == path);
    if !own {
        return Err("item_gone".into());
    }
    crate::domains::skills::repositories::trash_entry(Path::new(path)).map(|_| ())
}

/// What an agent loads on its own, or inside a project.
pub(crate) fn look(
    registry: &Mutex<ToolRegistry>,
    tool: &str,
    project: Option<String>,
) -> Result<AgentContext, String> {
    inspect(registry, tool, opened(project)?.as_ref())
}

fn context(
    id: &str,
    project: Option<&projects::Project>,
    personal: Personal,
    places: &Places,
) -> Option<AgentContext> {
    let home = env::home_dir();
    let shared = env::generic_skills_dir();
    Some(match id {
        "claude-code" => claude_code::inspect(&home, &shared, project, places),
        "codex" => codex::inspect(&home, &shared, project, places),
        id => {
            let scene = Scene::new(&home, profiles::profile(id)?, project, places);
            general::inspect(&scene, &shared, personal)
        }
    })
}

/// The same sources the Rules, Skills and MCP pages list. Claude Code and Codex find their own,
/// starting from `Places`.
fn personal(all: &ToolRegistry, registry: &Seen, tool: &DetectedTool) -> Personal {
    let id = tool.id.as_str();
    if matches!(id, "claude-code" | "codex") {
        return Personal::default();
    }
    let shared = &env::generic_skills_dir();
    let mut found = Personal {
        rules: tool
            .rule_sources
            .iter()
            .filter(|source| !matches!(source.format, RuleFormat::Directory))
            .map(|source| PathBuf::from(&source.path))
            .collect(),
        skills: skills(tool, shared),
        reads_shared: detected_tool_can_read_shared_skills(tool),
        only_skills: registry.member().and_then(|member| member.only_skills.clone()),
        ..Personal::default()
    };
    // What all members of the agent read comes last, as it does for OpenClaw.
    let common = registry.member().filter(|member| !member.own_settings);
    let common = common.and_then(|_| all.get_adapter(id)?.skills_dir());
    found.only_first = registry.member().is_some_and(|member| !member.own_settings);
    found.skills.extend(common.iter().flat_map(|dir| general::skill_folders(dir)).map(|dir| (dir, Origin::Personal)));
    for source in list_mcp_config_sources_domain(registry, id.to_string()) {
        let path = PathBuf::from(source.path.unwrap_or_default());
        let servers = source.servers.into_iter();
        found
            .servers
            .extend(servers.map(|server| (server.name, path.clone(), server.enabled)));
    }
    found.unreadable = crate::domains::mcp::unreadable_mcp_files(
        registry,
        id,
        &crate::platform::config::load_config(),
    )
    .into_iter()
    .map(PathBuf::from)
    .collect();
    found
}

fn skills(tool: &DetectedTool, shared: &Path) -> Vec<(PathBuf, Origin)> {
    list_detected_tool_skills(tool, shared)
        .into_iter()
        .map(|skill| {
            let origin = if skill.tool_id == "generic" {
                Origin::Shared
            } else {
                Origin::Personal
            };
            (PathBuf::from(skill.path), origin)
        })
        .collect()
}

/// What the home page says about an agent, without a project. It counts what the agent can use.
#[derive(Default)]
pub(crate) struct Overview {
    pub rules: usize,
    pub skills: usize,
    pub mcp: usize,
    pub hooks: usize,
    pub plugins: usize,
    pub hook_problems: Vec<Hook>,
    pub lost_plugins: Vec<PluginSummary>,
}

/// `None` for agents whose loading rules Modus does not know.
pub(crate) fn overview(all: &ToolRegistry, seen: &Seen, tool: &DetectedTool) -> Option<Overview> {
    context(&tool.id, None, personal(all, seen, tool), &places(seen, tool)).map(summary)
}

/// Only the hooks and plugins that need the user, without reading what the member loads otherwise.
pub(crate) fn troubles(seen: &Seen, tool: &DetectedTool) -> Overview {
    let nothing = Personal { reads_shared: true, ..Personal::default() };
    context(&tool.id, None, nothing, &places(seen, tool)).map(summary).unwrap_or_default()
}

pub(super) fn summary(context: AgentContext) -> Overview {
    let usable = |items: &[ContextItem]| {
        let usable = items.iter().filter(|item| item.state != LoadState::Blocked);
        usable.count()
    };
    let hooks = context.hooks.unwrap_or_default();
    Overview {
        rules: usable(&context.rules),
        skills: usable(&context.skills),
        mcp: usable(&context.mcp),
        hooks: hooks
            .iter()
            .filter(|hook| hook.state != LoadState::Blocked)
            .count(),
        plugins: context
            .plugins
            .iter()
            .flatten()
            .filter(|plugin| plugin.enabled != Some(false) && plugin.missing.is_none())
            .count(),
        lost_plugins: context.plugins.into_iter().flatten().filter(|plugin| plugin.missing.is_some()).collect(),
        hook_problems: hooks.into_iter().filter(Hook::is_problem).collect(),
    }
}
