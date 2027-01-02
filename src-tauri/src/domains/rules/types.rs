// Purpose: Shared response types for Rules domain command adapters.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct DiffLine {
    pub tag: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffResult {
    pub left_label: String,
    pub right_label: String,
    pub changes: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ManagedRuleTargetClassification {
    InSync,
    RequiresSync,
    Drifted,
    Unresolved,
    Unmanaged,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ManagedRuleTargetReason {
    InSync,
    PendingSource,
    MissingManagedBlock,
    ManagedBlockDrift,
    StaleManagedBlock,
    MalformedMarkers,
    UnreadableTarget,
    UnconfiguredTarget,
    FileMissing,
    ReadOnlyTarget,
    UnknownSupport,
    UnsupportedTarget,
    NoManagedRelation,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagedRuleSetState {
    pub rule_id: String,
    pub rule_name: String,
    pub managed_tool_ids: Vec<String>,
    pub source_pending: bool,
}

/// What a target needs from the user. Home, the Rules page and the command line all go by this.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleIssue {
    Change,
    Create,
    /// Modus cannot write or place it on its own.
    Exception,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagedRuleTargetState {
    pub tool_id: String,
    pub tool_name: String,
    pub target_path: Option<String>,
    pub rule_set_ids: Vec<String>,
    pub rule_set_names: Vec<String>,
    pub classification: ManagedRuleTargetClassification,
    pub reason: ManagedRuleTargetReason,
    pub can_read: bool,
    pub can_write: bool,
    pub source_pending: bool,
    pub has_managed_block: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_block: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_block: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issue: Option<RuleIssue>,
}

impl ManagedRuleTargetState {
    /// The scan compares the managed section for each tool, including shared files. A different
    /// source fingerprint alone cannot tell which files need a write.
    pub(super) fn needs(&self) -> Option<RuleIssue> {
        use ManagedRuleTargetClassification::*;
        match self.classification {
            InSync | Unmanaged => None,
            Unresolved => Some(RuleIssue::Exception),
            _ if !self.can_write => Some(RuleIssue::Exception),
            _ if self.reason == ManagedRuleTargetReason::FileMissing => Some(RuleIssue::Create),
            _ => Some(RuleIssue::Change),
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ManagedRulesSummary {
    pub managed_rule_sets: usize,
    pub managed_targets: usize,
    pub in_sync_targets: usize,
    pub requires_sync_targets: usize,
    pub drifted_targets: usize,
    pub unresolved_targets: usize,
    pub pending_source_rule_sets: usize,
    pub affected_tool_ids: Vec<String>,
}

/// A member that can get the global rule besides its agent.
#[derive(Debug, Clone, Serialize)]
pub struct MemberRuleState {
    pub tool_id: String,
    pub agent: String,
    pub name: String,
    pub target_path: String,
    pub chosen: bool,
    /// Its file is the one the agent writes to, so there is nothing to choose.
    pub with_agent: bool,
    /// Why Modus cannot write its file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obstacle: Option<&'static str>,
    pub has_managed_block: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagedRulesState {
    pub rule_sets: Vec<ManagedRuleSetState>,
    pub targets: Vec<ManagedRuleTargetState>,
    pub members: Vec<MemberRuleState>,
    pub summary: ManagedRulesSummary,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagedRulesActionFailure {
    pub tool_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagedRulesActionResult {
    pub requested_tool_ids: Vec<String>,
    pub succeeded_tool_ids: Vec<String>,
    pub failed: Vec<ManagedRulesActionFailure>,
    pub state: ManagedRulesState,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_modus_cannot_write_is_an_exception() {
        use ManagedRuleTargetClassification::*;
        use ManagedRuleTargetReason::{FileMissing, ManagedBlockDrift};
        let needs = |classification, reason, can_write| {
            ManagedRuleTargetState {
                tool_id: String::new(),
                tool_name: String::new(),
                target_path: None,
                rule_set_ids: vec![],
                rule_set_names: vec![],
                classification,
                reason,
                can_read: true,
                can_write,
                source_pending: false,
                has_managed_block: false,
                expected_block: None,
                current_block: None,
                message: None,
                issue: None,
            }
            .needs()
        };
        assert_eq!(needs(Drifted, ManagedBlockDrift, true), Some(RuleIssue::Change));
        assert_eq!(needs(RequiresSync, FileMissing, true), Some(RuleIssue::Create));
        assert_eq!(needs(Drifted, ManagedBlockDrift, false), Some(RuleIssue::Exception));
        assert_eq!(needs(Unresolved, FileMissing, true), Some(RuleIssue::Exception));
        assert_eq!(needs(InSync, ManagedBlockDrift, false), None);
        assert_eq!(needs(Unmanaged, ManagedBlockDrift, true), None);
    }
}
