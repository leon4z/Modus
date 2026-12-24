// Purpose: Tauri command adapters for the read-only agent view.

use super::{claude_code, codex, projects, AgentContext};
use crate::platform::env;
use std::path::Path;

/// Lists recorded paths only. Touching the folders here could raise macOS permission prompts
/// for projects the user has not picked.
#[tauri::command(async)]
pub fn list_agent_projects() -> Vec<String> {
    projects::recorded(&env::home_dir())
}

#[tauri::command(async)]
pub fn get_agent_context(tool_id: String, project: Option<String>) -> Result<AgentContext, String> {
    let home = env::home_dir();
    let project = project
        .map(|path| projects::Project::open(Path::new(&path)))
        .transpose()?;
    match tool_id.as_str() {
        "claude-code" => Ok(claude_code::inspect(
            &home,
            &env::generic_skills_dir(),
            project.as_ref(),
        )),
        "codex" => Ok(codex::inspect(
            &home,
            &env::generic_skills_dir(),
            project.as_ref(),
        )),
        _ => Err("unsupported_agent".into()),
    }
}
