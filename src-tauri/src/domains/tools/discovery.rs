// Purpose: Own tool discovery and refresh behavior for the Tools domain.

use crate::adapters::{AgentMember, DetectedTool, ToolRegistry};
use serde::Serialize;

/// An agent as the pages list it, with the members inside it.
#[derive(Serialize)]
pub struct ListedTool {
    #[serde(flatten)]
    tool: DetectedTool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    members: Vec<ListedMember>,
}

#[derive(Serialize)]
struct ListedMember {
    #[serde(flatten)]
    member: AgentMember,
    /// In the shape of an agent of its own. Missing when the member is the agent itself.
    tool: Option<DetectedTool>,
}

pub(crate) fn list_tools_domain(registry: &ToolRegistry) -> Vec<ListedTool> {
    let config = crate::platform::config::load_config();
    let tools = registry.detect_all_for_config(&config);
    let mut stand_ins = registry.detect_members(&tools, &config);
    let mut members = registry.members();
    tools
        .into_iter()
        .map(|tool| {
            let (own, others) = members.drain(..).partition(|member| tool.detected && member.agent == tool.id);
            members = others;
            let own: Vec<AgentMember> = own;
            let members = own
                .into_iter()
                .filter_map(|member| {
                    let tool = stand_ins.iter().position(|tool| tool.id == member.address).map(|at| stand_ins.swap_remove(at));
                    (member.is_agent || tool.is_some()).then_some(ListedMember { member, tool })
                })
                .collect();
            ListedTool { tool, members }
        })
        .collect()
}

pub(crate) fn refresh_tool_domain(
    registry: &ToolRegistry,
    tool_id: String,
) -> Option<DetectedTool> {
    crate::platform::tool_catalog::availability::require_tool(&tool_id).ok()?;
    let tools = registry.detect_all();
    tools.into_iter().find(|tool| tool.id == tool_id)
}
