// Purpose: Tauri command adapters for the read-only agent view.

use super::general::{self, Personal, Scene};
use super::{claude_code, codex, profiles, projects, AgentContext, Hook, LoadState, Origin};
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
    let home = env::home_dir();
    let shared = env::generic_skills_dir();
    let project = project
        .map(|path| projects::Project::open(Path::new(&path)))
        .transpose()?;
    match tool_id.as_str() {
        "claude-code" => Ok(claude_code::inspect(&home, &shared, project.as_ref())),
        "codex" => Ok(codex::inspect(&home, &shared, project.as_ref())),
        id => {
            let profile = profiles::profile(id).ok_or("unsupported_agent")?;
            let personal = {
                let registry = registry.lock().unwrap();
                personal(&registry, id, &shared)
            };
            let scene = Scene::new(&home, profile, project.as_ref());
            Ok(general::inspect(&scene, &shared, personal))
        }
    }
}

/// The same sources the Rules, Skills and MCP pages list.
fn personal(registry: &ToolRegistry, id: &str, shared: &Path) -> Personal {
    let Some(tool) = registry
        .detect_all()
        .into_iter()
        .find(|tool| tool.id == id && tool.detected)
    else {
        return Personal::default();
    };
    let mut found = Personal {
        rules: tool
            .rule_sources
            .iter()
            .filter(|source| !matches!(source.format, RuleFormat::Directory))
            .map(|source| PathBuf::from(&source.path))
            .collect(),
        skills: skills(&tool, shared),
        reads_shared: detected_tool_can_read_shared_skills(&tool),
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

/// What the home page says about an agent's hooks and plugins, without a project.
#[derive(Default)]
pub(crate) struct Extras {
    /// Hooks that run.
    pub hooks: usize,
    pub plugins: usize,
    pub hook_problems: Vec<Hook>,
}

pub(crate) fn hooks_and_plugins(tool_id: &str) -> Extras {
    let home = env::home_dir();
    let context = match tool_id {
        "claude-code" => claude_code::extras(&home),
        "codex" => codex::extras(&home),
        id => match profiles::profile(id) {
            Some(profile) => general::extras(&Scene::new(&home, profile, None)),
            None => return Extras::default(),
        },
    };
    summary(context)
}

pub(super) fn summary(context: AgentContext) -> Extras {
    let hooks = context.hooks.unwrap_or_default();
    Extras {
        hooks: hooks
            .iter()
            .filter(|hook| hook.state != LoadState::Blocked)
            .count(),
        plugins: context.plugins.map_or(0, |plugins| plugins.len()),
        hook_problems: hooks.into_iter().filter(Hook::is_problem).collect(),
    }
}
