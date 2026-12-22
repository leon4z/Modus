// Purpose: Bind Trae CN to its own macOS application and user settings.

use crate::adapters::ToolAdapter;
use std::path::Path;

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    Box::new(super::trae::desktop(home, "trae-cn", "Trae CN"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool_capabilities::capability_projections::{
        project_capabilities, ToolCapabilityAction as ProjectedAction, ToolCapabilityModule,
        ToolCapabilitySourceRole,
    };
    use crate::platform::tool_capabilities::ToolCapabilityAccess;

    #[test]
    fn runtime_capabilities_are_adapter_owned_and_snapshot_free() {
        let adapter = create(Path::new("/Users/example"));
        let capabilities = adapter.capabilities();

        assert!(capabilities
            .iter()
            .filter(|capability| !capability.action_evidence.is_empty())
            .all(|capability| capability
                .action_evidence
                .iter()
                .all(|evidence| evidence.version.is_none() && evidence.verified_at.is_none())));

        let rule_projections =
            project_capabilities("trae-cn", ToolCapabilityModule::Rules, &capabilities);
        assert!(rule_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::RuleNativeFileSource
                && projection.allows(&ProjectedAction::Create)
                && projection.allows(&ProjectedAction::Save)
                && projection.allows(&ProjectedAction::Delete)
                && !projection.allows(&ProjectedAction::Inject)
                && projection.evidence.source_path == "/Users/example/.trae-cn/user_rules"
        }));

        let skill_projections =
            project_capabilities("trae-cn", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
                && projection.evidence.source_path == "/Users/example/.trae-cn/skills"
        }));
        let shared_skill_capability = capabilities
            .iter()
            .find(|capability| capability.id == "shared-skills")
            .expect("expected shared Skill evidence");
        assert_eq!(
            shared_skill_capability.access,
            ToolCapabilityAccess::ReadOnly
        );
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
                && projection.allows(&ProjectedAction::Read)
                && !projection.allows(&ProjectedAction::Delete)
        }));

        let mcp_projections =
            project_capabilities("trae-cn", ToolCapabilityModule::Mcp, &capabilities);
        assert!(mcp_projections.iter().any(|projection| {
            projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/Library/Application Support/Trae CN/User/mcp.json#mcpServers"
        }));

        let ordinary_projections = project_capabilities(
            "trae-cn",
            ToolCapabilityModule::OrdinaryConfig,
            &capabilities,
        );
        assert!(ordinary_projections.iter().any(|projection| {
            projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/Library/Application Support/Trae CN/User/settings.json"
        }));
    }
}
