// Purpose: Add a new MCP server to the files of several tools, or remove one entry.

use super::dialects::{self, NewServer, Transport};
use super::*;
use crate::adapters::skills::McpServerInfo;
use crate::adapters::{ToolCapability, ToolRegistry};
use crate::platform::config::AppConfig;
use crate::platform::config_writeback::{create_private, Snapshot, STALE_EDIT};
use crate::platform::tool_capabilities::mcp_sources::{self, entries};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const LONGEST_VALUE: usize = 8 * 1024;
const MASK: &str = "••••••";

#[derive(Clone, Deserialize)]
pub struct AddTarget {
    pub tool_id: String,
    pub source_id: String,
}

/// One file the server can go into.
#[derive(Debug, Serialize)]
pub struct AddPlace {
    pub tool_id: String,
    pub source_id: String,
    pub label: String,
    pub path: String,
    /// Why it cannot go here, if so.
    pub problem: Option<&'static str>,
    /// The name the same online service has here.
    pub twin: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AddOutcome {
    pub tool_id: String,
    pub source_id: String,
    pub path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AddPreview {
    pub tool_id: String,
    pub source_id: String,
    pub path: String,
    /// The entry as it will read in the file, with secrets covered.
    pub content: String,
    pub creates: bool,
}

fn active_tools(registry: &ToolRegistry, config: &AppConfig) -> Vec<String> {
    let active = crate::domains::tools::active_managed_tool_ids_for_config(registry, config);
    let mut tools: Vec<String> = active.into_iter().collect();
    tools.sort();
    tools
}

struct Source {
    capability: ToolCapability,
    path: PathBuf,
}

/// Names every tool accepts. DeepSeek Harness allows 32 characters, Codex and Pi only these.
fn check(server: &NewServer) -> Result<(), String> {
    let name = &server.name;
    let named = (1..=32).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    if !named {
        return Err("mcp_name".into());
    }
    let text = |value: &str| value.len() <= LONGEST_VALUE && !value.chars().any(char::is_control);
    let pairs = server.headers.iter().chain(&server.env);
    let plain = pairs
        .flat_map(|(key, value)| [key, value])
        .chain(&server.args)
        .chain([&server.command, &server.url])
        .all(|value| text(value));
    let complete = match server.transport {
        Transport::Stdio => !server.command.trim().is_empty(),
        _ => reqwest::Url::parse(&server.url).is_ok_and(|url| url.scheme() == "https"),
    };
    if plain && complete {
        Ok(())
    } else {
        Err("mcp_invalid".into())
    }
}

/// The files of one tool that can take a new entry.
fn sources(registry: &ToolRegistry, tool: &str, config: &AppConfig) -> Vec<Source> {
    let found: Vec<Source> = writable_mcp_sources(registry, tool, config)
        .into_iter()
        .filter(|(capability, _)| {
            dialects::known(tool, &capability.id)
                // TRAE's manager reads the other section. The one of the launcher is a leftover.
                && capability.id != "launcher-mcp"
                // Only the user patch reaches every profile of DeepSeek Harness.
                && capability.id != "dsh-mcp-desktop"
        })
        .map(|(capability, path)| Source { capability, path })
        .collect();
    if tool == "opencode" {
        // Later files win, so a new entry goes into the last one that exists.
        let last = found.iter().rposition(|source| source.path.exists());
        let at = last.or_else(|| {
            found
                .iter()
                .position(|source| source.capability.id == "json-mcp")
        });
        return found
            .into_iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) == at)
            .map(|(_, source)| source)
            .collect();
    }
    // A folder that is missing says this client of the tool was never used.
    let used = |source: &Source| source.path.parent().is_some_and(Path::is_dir);
    if found.iter().any(used) {
        return found.into_iter().filter(used).collect();
    }
    found.into_iter().take(1).collect()
}

fn open(tool: &str, source: &Source) -> Result<Option<Snapshot>, String> {
    if source.path.symlink_metadata().is_err() {
        return if may_create(tool, &source.capability, &source.path) {
            Ok(None)
        } else {
            Err("mcp_unreadable".into())
        };
    }
    entry_snapshot(tool, &source.capability, &source.path)
        .map(Some)
        .map_err(|_| "mcp_unreadable".into())
}

fn read(snapshot: Option<&Snapshot>) -> &str {
    snapshot.map_or("", |snapshot| snapshot.content.as_str())
}

/// The servers that work together with this source. DeepSeek Harness and OpenCode merge their
/// files, so a name in one of them hides the same name in another. A file that cannot be read
/// may hold any name.
fn neighbours(
    registry: &ToolRegistry,
    tool: &str,
    source: &Source,
    config: &AppConfig,
) -> Result<Vec<McpServerInfo>, String> {
    let files = if matches!(tool, "deepseek-harness" | "opencode") {
        writable_mcp_sources(registry, tool, config)
    } else {
        vec![(source.capability.clone(), source.path.clone())]
    };
    let mut found = Vec::new();
    for (capability, path) in files {
        if path.symlink_metadata().is_ok() {
            let parsed = mcp_sources::parse_mcp_source_for_capability(&capability)
                .map_err(|_| "mcp_unreadable")?;
            found.extend(parsed.servers);
        }
    }
    Ok(found)
}

/// CodeBuddy Code reads one user file only, and `~/.codebuddy.json` comes last. Creating
/// `mcp.json` next to it would make the servers in there disappear.
fn hides_older_file(tool: &str, path: &Path) -> bool {
    let Some(folder) = path.parent().filter(|_| tool == "codebuddy") else {
        return false;
    };
    !folder.join(".mcp.json").exists()
        && std::fs::read_to_string(folder.with_extension("json"))
            .is_ok_and(|content| content.contains("\"mcpServers\""))
}

fn plan(
    registry: &ToolRegistry,
    tool: &str,
    source: &Source,
    server: &NewServer,
    config: &AppConfig,
) -> Result<(Option<Snapshot>, String), String> {
    if !dialects::accepts(tool, &source.capability.id, server.transport) {
        return Err(dialects::NO_SSE.into());
    }
    let snapshot = open(tool, source)?;
    if neighbours(registry, tool, source, config)?
        .iter()
        .any(|other| other.name == server.name)
    {
        return Err(entries::EXISTS.into());
    }
    if snapshot.is_none() && hides_older_file(tool, &source.path) {
        return Err(entries::NOT_PRESERVED.into());
    }
    let entry = dialects::entry(tool, &source.capability.id, server)?;
    let saved = entries::insert(
        &source.capability,
        read(snapshot.as_ref()),
        &server.name,
        &entry,
    )
    .map_err(short)?;
    // The tool's own reader in Modus has to find it as well.
    let parsed = mcp_sources::parse_mcp_source_content(&source.capability, &saved)
        .map_err(|_| entries::NOT_PRESERVED)?;
    if !parsed.servers.iter().any(|found| found.name == server.name) {
        return Err(entries::NOT_PRESERVED.into());
    }
    Ok((snapshot, saved))
}

/// Messages of parsers can quote the file. Only known codes leave this module.
fn short(error: String) -> String {
    const KNOWN: [&str; 3] = [entries::EXISTS, entries::NOT_PRESERVED, STALE_EDIT];
    if KNOWN.contains(&error.as_str()) || error.starts_with("mcp_") {
        error
    } else {
        "mcp_unreadable".into()
    }
}

pub(crate) fn places(
    registry: &ToolRegistry,
    server: &NewServer,
    config: &AppConfig,
) -> Result<Vec<AddPlace>, String> {
    check(server)?;
    let address = mcp_sources::address_key(&serde_json::json!({ "url": server.url }));
    let mut found = Vec::new();
    for tool in active_tools(registry, config) {
        for source in sources(registry, &tool, config) {
            let problem = match plan(registry, &tool, &source, server, config) {
                Ok(_) => None,
                Err(error) if error == entries::EXISTS => Some("exists"),
                Err(error) if error == dialects::NO_SSE => Some("no_sse"),
                Err(error) if error == entries::NOT_PRESERVED => Some("not_preserved"),
                Err(_) => Some("unreadable"),
            };
            let twin = neighbours(registry, &tool, &source, config)
                .unwrap_or_default()
                .into_iter()
                .filter(|_| address.is_some())
                .find(|other| other.address_key == address && other.name != server.name);
            found.push(AddPlace {
                tool_id: tool.clone(),
                source_id: source.capability.id.clone(),
                label: source.capability.label.clone(),
                path: source.path.to_string_lossy().to_string(),
                problem,
                twin: twin.map(|server| server.name),
            });
        }
    }
    Ok(found)
}

fn find(
    registry: &ToolRegistry,
    target: &AddTarget,
    config: &AppConfig,
) -> Result<(String, Source), String> {
    let tool = crate::domains::tools::canonical_active_tool_id(registry, config, &target.tool_id)
        .map_err(|_| "mcp_unsupported")?;
    let source = sources(registry, &tool, config)
        .into_iter()
        .find(|source| source.capability.id == target.source_id)
        .ok_or("mcp_unsupported")?;
    Ok((tool, source))
}

/// What will be written, with every header and environment value covered.
pub(crate) fn preview(
    registry: &ToolRegistry,
    server: &NewServer,
    targets: &[AddTarget],
    config: &AppConfig,
) -> Result<Vec<AddPreview>, String> {
    check(server)?;
    let mut covered = server.clone();
    for value in covered.headers.values_mut().chain(covered.env.values_mut()) {
        *value = MASK.into();
    }
    targets
        .iter()
        .map(|target| {
            let (tool, source) = find(registry, target, config)?;
            let server = for_tool(&tool, &covered);
            let (snapshot, saved) = plan(registry, &tool, &source, &server, config)?;
            let content =
                mcp_sources::extract_capability_fragment(&source.capability, &saved, &server.name)
                    .map_err(|_| entries::NOT_PRESERVED)?;
            Ok(AddPreview {
                tool_id: tool,
                source_id: source.capability.id,
                path: source.path.to_string_lossy().to_string(),
                content: outdented(&content),
                creates: snapshot.is_none(),
            })
        })
        .collect()
}

/// The entry on its own, without the indentation it has inside the file.
fn outdented(entry: &str) -> String {
    let entry = entry.trim_matches(['\n', '\r']).trim_end();
    let depth = |line: &str| line.len() - line.trim_start().len();
    let rest = entry.lines().skip(1).filter(|line| !line.trim().is_empty());
    let extra = rest.map(depth).min().unwrap_or(0);
    let lines = entry.lines().enumerate().map(|(i, line)| {
        let cut = if i == 0 { 0 } else { extra.min(depth(line)) };
        &line[cut..]
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Antigravity starts servers without the PATH of the shell, so `npx` alone is not found.
fn for_tool(tool: &str, server: &NewServer) -> NewServer {
    let mut server = server.clone();
    if tool == "antigravity-2" && server.transport == Transport::Stdio {
        if let Some(program) = crate::platform::programs::stable(&server.command) {
            if let Some(folder) = program.parent() {
                let path = format!("{}:/usr/local/bin:/usr/bin:/bin", folder.display());
                server.env.entry("PATH".into()).or_insert(path);
            }
            server.command = program.to_string_lossy().to_string();
        }
    }
    server
}

fn add_one(
    registry: &ToolRegistry,
    server: &NewServer,
    target: &AddTarget,
    config: &AppConfig,
) -> Result<PathBuf, String> {
    let (tool, source) = find(registry, target, config)?;
    let server = for_tool(&tool, server);
    let (snapshot, saved) = plan(registry, &tool, &source, &server, config)?;
    match snapshot {
        Some(snapshot) => {
            let backups = mcp_backup_dir(&tool, &source.capability.id);
            snapshot.commit(&source.path, &backups, &saved)?;
        }
        None => create_private(&source.path, &saved)?,
    }
    Ok(source.path)
}

/// Each file on its own, so one that fails does not undo the others.
pub(crate) fn add(
    registry: &ToolRegistry,
    server: &NewServer,
    targets: &[AddTarget],
    config: &AppConfig,
) -> Result<Vec<AddOutcome>, String> {
    check(server)?;
    Ok(targets
        .iter()
        .map(|target| {
            let (path, error) = match add_one(registry, server, target, config) {
                Ok(path) => (Some(path.to_string_lossy().to_string()), None),
                Err(error) => (None, Some(error)),
            };
            AddOutcome {
                tool_id: target.tool_id.clone(),
                source_id: target.source_id.clone(),
                path,
                error,
            }
        })
        .collect())
}

/// Removes the entry as it was when it was opened. Returns the backup of the file.
pub(crate) fn remove(
    registry: &ToolRegistry,
    target: &AddTarget,
    name: &str,
    revision: &str,
    config: &AppConfig,
) -> Result<String, String> {
    let tool = crate::domains::tools::canonical_active_tool_id(registry, config, &target.tool_id)
        .map_err(|_| "mcp_unsupported")?;
    let (capability, path) = writable_mcp_sources(registry, &tool, config)
        .into_iter()
        .find(|(capability, _)| capability.id == target.source_id)
        .ok_or("mcp_unsupported")?;
    let snapshot =
        entry_snapshot(&tool, &capability, &path).map_err(|_| "mcp_unreadable".to_string())?;
    let fragment = mcp_sources::extract_capability_fragment(&capability, &snapshot.content, name)
        .map_err(|_| STALE_EDIT)?;
    if entry_revision(&snapshot, &capability, name, &snapshot.content, &fragment) != revision {
        return Err(STALE_EDIT.into());
    }
    let saved = entries::remove(&capability, &snapshot.content, name).map_err(|error| {
        // Whatever stops the edit of one entry can still be done in the whole file.
        match short(error) {
            error if error == STALE_EDIT => error,
            _ => entries::NOT_PRESERVED.into(),
        }
    })?;
    let backup = snapshot.commit(&path, &mcp_backup_dir(&tool, &target.source_id), &saved)?;
    Ok(backup.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests;
