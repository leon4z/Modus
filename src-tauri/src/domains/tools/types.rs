// Purpose: Shared response types for Tools domain command adapters.

use serde::Serialize;

use crate::adapters::PrimaryConfigHealth;
use crate::domains::agents::Hook;

#[derive(Serialize)]
pub struct ToolStats {
    pub tool_id: String,
    pub tool_name: String,
    pub icon: String,
    pub detected: bool,
    pub primary_config_health: PrimaryConfigHealth,
    /// A folder or file the user chose in Settings does not exist.
    pub custom_path_missing: bool,
    pub rule_count: usize,
    pub skill_count: usize,
    pub config_count: usize,
    pub mcp_count: usize,
    pub hook_count: usize,
    pub plugin_count: usize,
    pub hook_problems: Vec<Hook>,
    pub unreadable_files: Vec<UnreadableFile>,
}

/// A file the agent keeps settings in that cannot be read or parsed.
#[derive(Debug, Serialize, PartialEq, Eq)]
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
