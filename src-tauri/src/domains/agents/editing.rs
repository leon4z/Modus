// Purpose: Change a rule file or one MCP server that a project brings, without touching the rest.
//! Only items the page lists get here. The user's own files go through the Rules and MCP domains.

use super::projects::Project;
use super::sources::real;
use super::{ContextItem, Origin};
use crate::platform::config_writeback::{Snapshot, STALE_EDIT};
use crate::platform::tool_capabilities::{mcp_sources, ToolCapabilityFormat};
use serde::Serialize;
use std::path::Path;

pub(super) const READ_ONLY: &str = "read_only";

#[derive(Debug, Serialize)]
pub struct OpenedItem {
    pub content: String,
    /// Needed to save. `None` when the item is only for reading.
    pub revision: Option<String>,
}

pub(super) fn open(project: Option<&Project>, item: &ContextItem) -> Result<OpenedItem, String> {
    if let Some((snapshot, content)) = project.and_then(|project| editable(project, item)) {
        return Ok(OpenedItem {
            revision: Some(revision(&snapshot, item, &content)),
            content: shown(item, &snapshot.content, &content),
        });
    }
    let content = match item.definition {
        Some(_) => item.definition_text(),
        None => super::sources::text(Path::new(&item.path)),
    };
    let content = content.ok_or("item_gone")?;
    Ok(OpenedItem {
        content,
        revision: None,
    })
}

/// Backs the file up first. A file that changed since `expected` was given out stays as it is.
pub(super) fn save(
    project: &Project,
    item: &ContextItem,
    content: &str,
    expected: &str,
    backups: &Path,
) -> Result<OpenedItem, String> {
    let (snapshot, before) = editable(project, item).ok_or(READ_ONLY)?;
    if revision(&snapshot, item, &before) != expected {
        return Err(STALE_EDIT.into());
    }
    // The editor works with plain line breaks. A file from Windows gets its own back as a whole,
    // so nothing but the edit differs.
    let original = &snapshot.content;
    let windows = original.contains("\r\n") && !original.replace("\r\n", "").contains('\n');
    let plain = |text: &str| {
        if windows {
            text.replace("\r\n", "\n")
        } else {
            text.to_string()
        }
    };
    let path = Path::new(&item.path);
    let content = plain(content);
    let mut whole = match item.definition {
        Some(_) => {
            let format = format(path, original).ok_or(READ_ONLY)?;
            let text = plain(original);
            let content = mcp_sources::indent::as_deep_as(&format, &plain(&before), &content);
            mcp_sources::replace_entry_at(&format, &item.section, &text, &item.name, &content)?
        }
        None => content,
    };
    if windows {
        whole = whole.replace('\n', "\r\n");
    }
    snapshot.commit(path, backups, &whole)?;
    let saved = part(item, &whole).ok_or("item_gone")?;
    Ok(OpenedItem {
        revision: Some(revision(&snapshot, item, &saved)),
        content: shown(item, &whole, &saved),
    })
}

/// The editor works with plain line breaks, and with a server that starts at the left edge.
fn shown(item: &ContextItem, whole: &str, content: &str) -> String {
    let content = content.replace("\r\n", "\n");
    match item
        .definition
        .as_ref()
        .and_then(|_| format(Path::new(&item.path), whole))
    {
        Some(format) => mcp_sources::indent::flush_left(&format, &content),
        None => content,
    }
}

fn editable(project: &Project, item: &ContextItem) -> Option<(Snapshot, String)> {
    let path = Path::new(&item.path);
    if !matches!(item.origin, Origin::Project | Origin::Parent) || !belongs(project, item) {
        return None;
    }
    let snapshot = Snapshot::open_registered(path).ok()?;
    let content = part(item, &snapshot.content)?;
    Some((snapshot, content))
}

/// A repository may link or import a file from anywhere. Those are changed where they live.
fn belongs(project: &Project, item: &ContextItem) -> bool {
    let path = Path::new(&item.path);
    let target = real(path);
    if !only_name(&target) {
        return false;
    }
    // Claude Code keeps servers for one project in the user's own file.
    if item.section.first().is_some_and(|key| key == "projects") {
        return true;
    }
    let root = real(project.git_root.as_deref().unwrap_or(&project.cwd));
    if target.starts_with(root) {
        return true;
    }
    // Above the project only a file that lies right where it was looked for.
    let folder = path.parent();
    item.origin == Origin::Parent
        && !item.imported
        && target.parent() == folder
        && folder.is_some_and(|folder| real(folder) == folder)
}

/// Saving replaces the file, which would cut a hard link to another one.
pub(super) fn only_name(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    path.metadata()
        .is_ok_and(|file| file.is_file() && file.nlink() == 1)
}

fn part(item: &ContextItem, whole: &str) -> Option<String> {
    if item.definition.is_none() {
        return Some(whole.to_string());
    }
    let format = format(Path::new(&item.path), whole)?;
    mcp_sources::entry_at(&format, &item.section, whole, &item.name).ok()
}

/// Comments are kept where the file already has them, but not offered to a strict JSON file.
pub(super) fn format(path: &Path, content: &str) -> Option<ToolCapabilityFormat> {
    match path.extension()?.to_str()? {
        "toml" => Some(ToolCapabilityFormat::Toml),
        "json" if serde_json::from_str::<serde::de::IgnoredAny>(content).is_ok() => {
            Some(ToolCapabilityFormat::Json)
        }
        "json" | "jsonc" => Some(ToolCapabilityFormat::Jsonc),
        _ => None,
    }
}

fn revision(snapshot: &Snapshot, item: &ContextItem, content: &str) -> String {
    let place = item.section.join("\0");
    let entry = item
        .definition
        .as_ref()
        .map(|_| (place.as_str(), item.name.as_str()));
    snapshot.revision(entry, content)
}
