// Purpose: Shared response types for Tools domain command adapters.

use serde::Serialize;

use crate::domains::agents::Hook;

#[derive(Serialize)]
pub struct ToolStats {
    pub tool_id: String,
    pub tool_name: String,
    pub icon: String,
    pub detected: bool,
    pub rule_count: usize,
    pub skill_count: usize,
    pub config_count: usize,
    pub mcp_count: usize,
    pub hook_count: usize,
    pub plugin_count: usize,
    pub problems: Vec<ToolProblem>,
}

/// Something wrong with an agent itself that the user can fix.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ToolProblem {
    /// `config_unreadable`, `config_missing`, `unreadable_file`, `hooks` or `plugin_missing`.
    pub kind: &'static str,
    /// Holds what was wrong, so another problem is reported again after the user ignored this one.
    pub key: String,
    pub tool_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The page that can open the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<Hook>,
}

/// A file the agent keeps settings in that cannot be read or parsed.
#[derive(Debug, PartialEq, Eq)]
pub struct UnreadableFile {
    pub path: String,
    /// The page that can open it: `config` or `mcp`.
    pub view: &'static str,
}

#[derive(Serialize)]
pub struct DashboardData {
    pub tools: Vec<ToolStats>,
    pub total_rules: usize,
    pub total_skills: usize,
    pub total_configs: usize,
    pub total_mcp: usize,
    pub detected_count: usize,
}
