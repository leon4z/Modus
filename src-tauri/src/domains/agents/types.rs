// Purpose: Response shapes for the read-only view of what an agent loads.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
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
    /// A better placed rule file in the same folder is used instead.
    OtherFileFirst,
    /// Whether the user already agreed is not recorded where Modus can read it.
    AsksFirst,
    ScriptMissing,
    ScriptNotExecutable,
    SameHook,
    PluginOff,
    /// The settings of the agent name the Skills this member may use, and this is none of them.
    NotAllowed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextItem {
    pub name: String,
    pub description: String,
    /// The file that defines the item.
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
    /// How an MCP server is set up, keys included. It leaves only when the user opens the server.
    #[serde(skip)]
    pub(super) definition: Option<serde_json::Value>,
    /// Where the file lists the server, as keys from the outside in.
    #[serde(skip)]
    pub(super) section: Vec<String>,
    /// Another rule names this file, which may be anywhere.
    #[serde(skip)]
    pub(super) imported: bool,
}

/// A command the agent runs by itself. Lists never carry its keys or full addresses.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Hook {
    /// Names this entry with its current content, to open it later.
    pub id: String,
    pub events: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub matcher: String,
    pub command: String,
    /// The app or script behind it, when the command makes that clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The file that lists the hook.
    pub path: String,
    pub origin: Origin,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub state: LoadState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    /// The script behind `ScriptMissing` or `ScriptNotExecutable`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// Stands for the matcher and command before masking, to tell hooks apart.
    #[serde(skip)]
    pub(super) exact: u64,
    /// The same for all hooks of one app or script.
    #[serde(skip)]
    pub(super) family: Option<String>,
    /// The entry as written, keys included. It leaves only when the user opens the hook.
    #[serde(skip)]
    pub(super) written: Vec<super::written::Entry>,
    /// `None` when Modus cannot delete it here, or it is not only the user's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removable: Option<Removable>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Removable {
    /// Out of the file that lists it.
    Entry,
    /// The folder it is kept in, to the Trash.
    Folder,
}

impl Hook {
    /// The same as long as the same thing is wrong with the same hook.
    pub(crate) fn problem_key(&self) -> String {
        let reason = serde_json::to_value(self.reason).unwrap_or_default();
        [
            reason.as_str().unwrap_or_default(),
            &self.path,
            &self.events.join(","),
            &self.matcher,
            &self.command,
        ]
        .join("|")
    }

    /// Something the user can fix, unlike a hook that is only switched off.
    pub(super) fn is_problem(&self) -> bool {
        matches!(
            self.reason,
            Some(Reason::ScriptMissing | Reason::ScriptNotExecutable | Reason::SameHook)
        )
    }
}

/// An installed plugin. `name` matches `ContextItem::plugin` on everything it brings.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PluginSummary {
    /// What the agent's own command calls it. `None` when Modus cannot remove it.
    pub id: Option<String>,
    pub name: String,
    pub path: String,
    /// `None` when the agent keeps the switch where Modus cannot read it.
    pub enabled: Option<bool>,
    /// App connections, which live in the user's account rather than in files.
    pub apps: usize,
    /// The user put it there and no command knows it, so it can go to the Trash.
    pub own: bool,
    /// The folder it comes from, when that is gone and the agent cannot load the plugin without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
}

impl ContextItem {
    /// How a server is set up, keys included.
    pub(crate) fn server(&self) -> Option<&serde_json::Value> {
        self.definition.as_ref()
    }
}

impl PluginSummary {
    pub(super) fn needs(mut self, folder: &Path) -> Self {
        self.missing = Some(folder.to_string_lossy().into_owned());
        self
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Rules,
    Skills,
    Mcp,
    Hooks,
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
    /// `None` when the agent has no such feature.
    pub hooks: Option<Vec<Hook>>,
    pub plugins: Option<Vec<PluginSummary>>,
    pub unknown: Vec<UnknownSource>,
    /// The skill list is long enough for the agent to start shortening it.
    pub skill_list_full: bool,
}

impl AgentContext {
    /// Adds what plugins that are off would bring, so it can be read before switching them on.
    pub(super) fn add_unused(&mut self, found: AgentContext) {
        let off = |item: ContextItem| {
            if item.reason == Some(Reason::BrokenLink) {
                item
            } else {
                item.blocked(Reason::PluginOff)
            }
        };
        let brought = |item: &ContextItem| item.origin == Origin::Plugin;
        self.skills
            .extend(found.skills.into_iter().filter(brought).map(off));
        self.mcp
            .extend(found.mcp.into_iter().filter(brought).map(off));
    }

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
