// Purpose: What a command answers, as text or JSON, with an exit code scripts can rely on.

use crate::domains::{agents::masked, command_line::name};
use serde_json::{json, Value};

pub(super) const FAILED: u8 = 1;
pub(super) const USAGE: u8 = 2;
pub(super) const NEEDS_CONFIRMATION: u8 = 3;
/// Something is different from the preview. Nothing was changed.
pub(super) const CHANGED_SINCE: u8 = 4;
/// Some of it was done.
pub(super) const PARTIAL: u8 = 5;

pub(super) struct Reply {
    pub json: Value,
    pub text: String,
    pub exit: u8,
}

impl Reply {
    pub fn new(json: Value, text: impl Into<String>) -> Self {
        Self { json, text: text.into(), exit: 0 }
    }
}

#[derive(Debug)]
pub(super) struct Failure {
    pub code: String,
    pub message: String,
    pub exit: u8,
}

impl Failure {
    pub fn usage(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into(), exit: USAGE }
    }

    pub fn json(&self) -> Value {
        json!({ "status": "error", "code": self.code, "message": self.message })
    }
}

/// The domains answer with short codes, or with a sentence that may quote a file.
impl From<String> for Failure {
    fn from(error: String) -> Self {
        let code = code_of(&error);
        let exit = if is_stale(code) { CHANGED_SINCE } else { FAILED };
        Self { code: code.into(), message: explain(&error), exit }
    }
}

impl From<&str> for Failure {
    fn from(error: &str) -> Self {
        error.to_string().into()
    }
}

pub(super) fn code_of(error: &str) -> &str {
    let word = error.split(':').next().unwrap_or_default();
    let plain = |text: &str| {
        !text.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    if plain(word) { word } else { "failed" }
}

pub(super) fn is_stale(code: &str) -> bool {
    matches!(code, "configuration_changed" | "stale_skill" | "command_changed" | "changed_since_preview")
}

/// A sentence that says what to do next.
pub(super) fn explain(error: &str) -> String {
    let known = match code_of(error) {
        "changed_since_preview" => "Something changed since the preview, so nothing was done. Run the command without --confirm to see what it would do now.",
        "configuration_changed" | "stale_skill" => "The file changed in the meantime and was left alone. Run the command again.",
        "command_changed" => "The command to run is no longer the one that was shown. Run the command again.",
        "busy" => "Modus or another command is changing the same files. Try again in a moment.",
        "wrong_edition" => "This program is not inside its Modus app. Install Modus again.",
        "no_input" => "Nothing was passed on standard input.",
        "too_large" => "This is too large to handle.",
        "not_text" => "This file is not text.",
        "unsafe_path" | "unsafe_rule_path" => "Modus does not change this path. It is outside the known folders, or a link is on the way.",
        "trash_failed" => "The item could not be moved to the Trash, so it was left in place.",
        "item_gone" => "This item is not there any more. List again to see what is.",
        "hook_gone" => "This hook is not there any more, or it changed. Run `modus hook list` for current ids.",
        "member_gone" => "This member of the agent is not there any more.",
        "member_linked" => "The Skills folder of this member is a link to that of another one. Change them there.",
        "members_share" => "All members of this agent share this. Use the id of the agent alone.",
        "member_settings_linked" => "The settings of this member are a link to those of another one. Change them there.",
        "read_only" => "Modus can only show this, not change it.",
        "config_unreadable" => "This file has a syntax error, so its keys cannot be covered. `modus config read --raw` shows it as it is.",
        "project_unavailable" => "The project folder does not exist or cannot be read.",
        "unsupported_agent" => "Modus does not know what this agent loads.",
        "folder_missing" => "The folder does not exist.",
        "folder_in_use" => "Another agent already uses this folder.",
        "folder_nothing_found" => "Nothing in this folder looks like it belongs to the agent.",
        // Skills
        "skill_exists" => "A Skill with this name is already there. Modus never replaces one.",
        "invalid_name" => "Skill names use lowercase letters, digits and single hyphens, up to 64 characters.",
        "invalid_skill" => "SKILL.md needs a header with `name`, equal to the name of the Skill, and `description`, followed by instructions.",
        "shared_source_missing" => "The shared folder has no Skill with this name. Use `modus skill share` first.",
        "secondary_skill_root_conflict" => "The agent already has this Skill in another of its folders.",
        "direct_shared_reader_without_tool_link" => "The agent reads the shared folder, so the Skill cannot be removed for this agent alone. `modus skill delete` removes it for all.",
        // Rules
        "rule_shared_block" => "Other agents or rules use the same section of this file. Change them together.",
        "rule_no_relation" => "The global rule is not set to go to this agent. Use `modus rule join` first.",
        "rule_member_is_default" => "The global rule of this member is the one of the agent. Use the id of the agent alone.",
        "rule_member_with_agent" => "The agent already writes the global rule to the file of this member.",
        "rule_of_other_member" => "This file belongs to another member. Name that one with --agent.",
        "rule_member_file_missing" => "This member has no AGENTS.md. Modus does not create one, because its folder can be any project.",
        "rule_malformed" => "The markers around the Modus section of this file are damaged. Repair them by hand.",
        "rule_changed_block" | "changed_block" => "The Modus section of this file was edited by hand, so it is not removed automatically.",
        "rule_unresolved_target" | "rule_qoder_target" => "Modus cannot tell which file this agent reads. Choose one with `modus rule target`.",
        "shared_block" => "Another agent uses the same file.",
        // MCP
        "mcp_name" => "Server names use letters, digits, `-` and `_`, up to 32 characters.",
        "mcp_invalid" => "The server needs an https address or a program, and values without line breaks.",
        "mcp_exists" => "A server with this name is already there.",
        "mcp_no_sse" => "This agent does not support servers with the older SSE transport.",
        "mcp_not_preserved" => "The file is written in a way that Modus cannot edit without touching other parts. Edit it in the app.",
        "mcp_unreadable" => "The MCP file of this agent cannot be read. It may have a syntax error.",
        "mcp_unsupported" => "Modus cannot change MCP servers in this file, or the agent is not enabled.",
        "mcp_gone" => "There is no server with this name in this file.",
        "mcp_not_portable" => "The server is set up in a way other agents cannot take over.",
        "mcp_other_kind" => "An online server takes --url and --header, a local one --command, --arg and --env.",
        "mcp_no_such_value" => "A header or variable to remove is not there.",
        // Discover
        "not_a_link" => "This is not a GitHub or skills.sh address, or it holds something private.",
        "not_found" => "Nothing was found under this name or address.",
        "offline" => "The site cannot be reached. Check the connection.",
        "rate_limited" => "The site asks to wait before the next request. Try again later.",
        "unreadable" => "The answer or the file could not be read.",
        "no_program" => "The command line of this agent is not installed.",
        "not_installed" => "This plugin is not installed.",
        "agent_disabled" => "This agent was turned off in Modus in the meantime, so nothing was done for it.",
        "name_taken" => "Another plugin with this name is already installed.",
        "unknown_state" => "Modus cannot read which plugins this agent has.",
        _ => "",
    };
    if !known.is_empty() {
        return known.into();
    }
    let error = error.lines().next().unwrap_or_default();
    if code_of(error) == error {
        return format!("Modus could not do this ({error}).");
    }
    masked(error)
}

/// Hints are written for `modus`. In the Preview edition that would be another program, or none.
pub(super) fn hint(text: &str) -> String {
    text.replace("`modus ", &format!("`{} ", name())).replace("    modus ", &format!("    {} ", name()))
}

/// Rows with aligned columns. The last column is not padded.
pub(super) fn table<const N: usize>(rows: &[[String; N]]) -> String {
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max().unwrap_or(0);
    let widths: Vec<usize> = (0..N).map(width).collect();
    let line = |row: &[String; N]| {
        let cells = row.iter().zip(&widths).map(|(cell, width)| {
            format!("{cell}{}", " ".repeat(width - cell.chars().count()))
        });
        cells.collect::<Vec<_>>().join("  ").trim_end().to_string()
    };
    rows.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// `None` as an empty string, for tables.
pub(super) fn or_empty(text: Option<&str>) -> String {
    text.unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_have_a_code_and_never_quote_keys() {
        let failure = Failure::from("trash_failed: no permission");
        assert_eq!((failure.code.as_str(), failure.exit), ("trash_failed", FAILED));
        assert_eq!(Failure::from("configuration_changed").exit, CHANGED_SINCE);
        let odd = Failure::from("Invalid YAML: api_key: sk-abcdefghijklmnop at line 2");
        assert_eq!(odd.code, "failed");
        assert!(!odd.message.contains("sk-abc"), "{}", odd.message);
        assert!(explain("something_new").contains("something_new"));
    }

    #[test]
    fn columns_line_up() {
        let rows = [["a".into(), "bb".into()], ["ccc".into(), String::new()]];
        assert_eq!(table(&rows), "a    bb\nccc");
    }
}
