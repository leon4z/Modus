// Purpose: Response shapes for the read-only view of what an agent loads.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Personal,
    Shared,
    Project,
    /// A folder above the project, or above its Git repository.
    Parent,
    Plugin,
    Builtin,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoadState {
    Active,
    /// Left out of the list the model sees. The user can still call it by name.
    Manual,
    /// Loads after the agent touches a matching file.
    Conditional,
    Blocked,
}

/// Why an item is blocked, or what to know about one that loads.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    SharedNotRead,
    BrokenLink,
    Nested,
    MissingHeader,
    Overridden,
    TurnedOff,
    ClaudeMdPresent,
    AgentsMdOff,
    OverridePresent,
    AboveRepository,
    Excluded,
    SizeLimit,
    Truncated,
    NeedsApproval,
    Rejected,
    Untrusted,
    SameServer,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextItem {
    pub name: String,
    pub description: String,
    /// The file that defines the item. MCP entries never carry commands, addresses or keys.
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_target: Option<String>,
    pub origin: Origin,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub state: LoadState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<usize>,
}

/// An installed plugin. `name` matches `ContextItem::plugin` on everything it brings.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PluginSummary {
    pub name: String,
    pub path: String,
    pub enabled: bool,
    /// App connections, which live in the user's account rather than in files.
    pub apps: usize,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Rules,
    Skills,
    Mcp,
    Plugins,
}

/// Something the files on this Mac cannot settle.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnknownReason {
    AccountSkills,
    AccountPlugins,
    AccountMcp,
    AccountApps,
    ManagedSettings,
    ConfigUnreadable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnknownSource {
    pub section: Section,
    pub reason: UnknownReason,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentContext {
    pub rules: Vec<ContextItem>,
    pub skills: Vec<ContextItem>,
    pub mcp: Vec<ContextItem>,
    pub plugins: Vec<PluginSummary>,
    pub unknown: Vec<UnknownSource>,
    /// The skill list is long enough for the agent to start shortening it.
    pub skill_list_full: bool,
}

impl AgentContext {
    pub(super) fn unsure(&mut self, section: Section, reason: UnknownReason) {
        self.unknown.push(UnknownSource {
            section,
            reason,
            count: None,
            names: Vec::new(),
            path: None,
        });
    }
}
