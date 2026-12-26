// Purpose: Tauri command adapters for the read-only agent view.

use super::general::{self, Personal, Scene};
use super::{
    claude_code, codex, profiles, projects, AgentContext, ContextItem, Hook, LoadState, Origin,
};
use crate::adapters::{DetectedTool, RuleFormat, ToolRegistry};
use crate::domains::mcp::list_mcp_config_sources_domain;
use crate::domains::skills::{detected_tool_can_read_shared_skills, list_detected_tool_skills};
use crate::platform::env;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

/// Lists recorded paths without opening them, so projects the user has not picked never raise
/// a macOS permission prompt.
#[tauri::command(async)]
pub fn list_agent_projects() -> Vec<String> {
    projects::recorded(&env::home_dir())
}

#[tauri::command(async)]
pub fn get_agent_context(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    project: Option<String>,
) -> Result<AgentContext, String> {
    inspect(&registry, &tool_id, project)
}

/// How one MCP server is set up, for the servers the MCP page does not manage.
#[tauri::command(async)]
pub fn read_agent_server(
    registry: State<'_, Mutex<ToolRegistry>>,
    tool_id: String,
    project: Option<String>,
    path: String,
    name: String,
    origin: Origin,
    plugin: Option<String>,
) -> Result<String, String> {
    inspect(&registry, &tool_id, project)?
        .mcp
        .iter()
        // One file may hold the user's servers and a project's, under the same name.
        .find(|item| {
            (item.path == path && item.name == name)
                && (item.origin == origin && item.plugin == plugin)
        })
        .and_then(ContextItem::definition_text)
        .ok_or_else(|| "server_gone".into())
}

fn inspect(
    registry: &Mutex<ToolRegistry>,
    id: &str,
    project: Option<String>,
) -> Result<AgentContext, String> {
    let project = project
        .map(|path| projects::Project::open(Path::new(&path)))
        .transpose()?;
    // Only the registry needs the lock, so reading a large project does not hold up other pages.
    let personal = {
        let registry = registry.lock().unwrap();
        let tool = registry
            .detect_all()
            .into_iter()
            .find(|tool| tool.id == id && tool.detected);
        tool.map(|tool| personal(&registry, &tool))
            .unwrap_or_default()
    };
    context(id, project.as_ref(), personal).ok_or_else(|| "unsupported_agent".into())
}

fn context(
    id: &str,
    project: Option<&projects::Project>,
    personal: Personal,
) -> Option<AgentContext> {
    let home = env::home_dir();
    let shared = env::generic_skills_dir();
    Some(match id {
        "claude-code" => claude_code::inspect(&home, &shared, project),
        "codex" => codex::inspect(&home, &shared, project),
        id => {
            let scene = Scene::new(&home, profiles::profile(id)?, project);
            general::inspect(&scene, &shared, personal)
        }
    })
}

/// The same sources the Rules, Skills and MCP pages list. Claude Code and Codex find their own.
fn personal(registry: &ToolRegistry, tool: &DetectedTool) -> Personal {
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
        ..Personal::default()
    };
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
}

/// `None` for agents whose loading rules Modus does not know.
pub(crate) fn overview(registry: &ToolRegistry, tool: &DetectedTool) -> Option<Overview> {
    context(&tool.id, None, personal(registry, tool)).map(summary)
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
        plugins: context.plugins.map_or(0, |plugins| plugins.len()),
        hook_problems: hooks.into_iter().filter(Hook::is_problem).collect(),
    }
}
