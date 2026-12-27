//! Opens what a plugin contains, wherever its list keeps it, without adding anything.
use super::markets::{self, Market, CLAUDE_REPO};
use super::{source, text};
use crate::domains::discover::commands::{readable, LONGEST_TEXT};
use crate::domains::discover::link::{self, Link};
use crate::domains::discover::{archive, cache::Cache, fetch};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MOST_FILES: usize = 20_000;
const LARGEST_JSON: u64 = 1024 * 1024;
const LARGEST_TEXT: u64 = LONGEST_TEXT as u64;

/// Every file of a plugin. Only JSON files come with their content.
pub type Files = BTreeMap<String, Vec<u8>>;

fn on_disk(root: &Path) -> Result<Files, String> {
    let mut files = Files::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(|_| "unreadable")?.flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            let kind = entry.file_type().map_err(|_| "unreadable")?;
            if kind.is_dir() {
                if name != ".git" && name != "node_modules" {
                    folders.push(path);
                }
                continue;
            }
            let Some(name) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
                continue;
            };
            let small = entry
                .metadata()
                .is_ok_and(|meta| meta.len() <= LARGEST_JSON);
            let data = if kind.is_file() && small && name.ends_with(".json") {
                fs::read(&path).unwrap_or_default()
            } else {
                Vec::new()
            };
            files.insert(name.into(), data);
            if files.len() > MOST_FILES {
                return Err("too_large".into());
            }
        }
    }
    Ok(files)
}

/// The folder of a plugin that comes with the list.
pub fn beside(market: &Market, row: &Value) -> Option<PathBuf> {
    let (kind, detail) = source(row);
    let path = match kind {
        "local" => text(detail, "path"),
        path if detail.is_string() => path,
        _ => return None,
    };
    let path = Path::new(path.strip_prefix("./").unwrap_or(path));
    let inside = path
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)));
    // A link in the list's folder could lead anywhere.
    let root = market.root.as_ref()?.canonicalize().ok()?;
    let folder = root.join(path).canonicalize().ok()?;
    (inside && folder.is_dir() && folder.starts_with(&root)).then_some(folder)
}

/// Where on GitHub a plugin is, at the version the list names, and its folder in there.
pub fn on_github(row: &Value) -> Option<(Link, String)> {
    let (kind, detail) = source(row);
    let address = match kind {
        "url" | "git-subdir" => text(detail, "url"),
        "github" => text(detail, "repo"),
        // Plugins next to the list, when only the list was downloaded.
        path if detail.is_string() => {
            let mut link = link::parse(CLAUDE_REPO)?;
            link.rest = vec!["HEAD".into()];
            return Some((link, path.trim_start_matches("./").into()));
        }
        _ => return None,
    };
    let mut link = link::parse(address)?;
    let version = [text(detail, "sha"), text(detail, "ref"), "HEAD"]
        .into_iter()
        .find(|version| !version.is_empty())?;
    link.rest = vec![version.into()];
    Some((link, text(detail, "path").trim_matches(['.', '/']).into()))
}

/// The same plugin at one commit, so that what the user reads is what the command gets.
pub async fn pinned(row: &Value) -> Result<Value, String> {
    let (link, folder) = on_github(row).ok_or("unknown_source")?;
    let name = &link.rest[0];
    let commit = if super::is_commit(name) {
        name.clone()
    } else {
        let key = format!("{}/{}@{name}", link.owner, link.repo);
        match markets::kept(&key) {
            Some(commit) => commit.as_str().unwrap_or_default().to_string(),
            None => {
                let commit = fetch::commit(&link, name).await?;
                markets::keep(&key, &commit.as_str().into());
                commit
            }
        }
    };
    let mut row = row.clone();
    row["source"] = json!({
        "source": "git-subdir", "url": format!("https://github.com/{}/{}", link.owner, link.repo),
        "path": folder, "sha": commit,
    });
    Ok(row)
}

/// A plugin that is ready to be read.
pub enum Content {
    Folder(PathBuf),
    Archive { bytes: Vec<u8>, folder: String },
    Package { bytes: Vec<u8>, folder: String },
    /// Files in a repository that is too large to download for one plugin.
    Listed { link: Link, folder: String, files: Files },
}

/// Files in the list that say what a plugin brings. Others are only read when they are opened.
fn describes(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(name, "plugin.json" | "hooks.json" | ".mcp.json" | "mcp.json" | ".lsp.json")
}

impl Content {
    pub async fn open(market: &Market, row: &Value) -> Result<Self, String> {
        if let Some(folder) = beside(market, row) {
            return Ok(Self::Folder(folder));
        }
        let (kind, detail) = source(row);
        let folder = || text(detail, "path").trim_matches(['.', '/']).to_string();
        match kind {
            "zip" => {
                let bytes = fetch::package(text(detail, "url"), text(detail, "sha256")).await?;
                return Ok(Self::Package { bytes, folder: folder() });
            }
            "tree" => return Self::list(detail, folder()).await,
            "none" => return Err("not_public".into()),
            _ => {}
        }
        let (link, folder) = on_github(row).ok_or("unknown_source")?;
        let version = link.rest[0].clone();
        let cache = || Cache::new(crate::platform::env::data_dir().join("discover-cache"));
        // A commit never changes. A branch does, so its copy is not used here.
        let fixed = version.len() == 40;
        let kept = fixed.then(|| cache().read(&link, &version)).flatten();
        let bytes = match kept {
            Some(kept) => kept.bytes,
            None => {
                let download = fetch::repository(&link).await?;
                if fixed {
                    cache().write(&link, &version, &download.bytes, &download.etag);
                }
                download.bytes
            }
        };
        Ok(Self::Archive { bytes, folder })
    }

    async fn list(detail: &Value, folder: String) -> Result<Self, String> {
        let mut link = link::parse(text(detail, "repo")).ok_or("unknown_source")?;
        // The commit keeps what is read later the same as what is listed now.
        let (commit, listed) = fetch::tree(&link, text(detail, "ref"), &folder).await?;
        link.rest = vec![commit];
        let mut files = Files::new();
        for (path, size) in listed.into_iter().take(MOST_FILES) {
            let data = if describes(&path) && size <= LARGEST_JSON {
                fetch::file(&link, &format!("{folder}/{path}"), LARGEST_JSON).await?
            } else {
                Vec::new()
            };
            files.insert(path, data);
        }
        if files.is_empty() {
            return Err("not_found".into());
        }
        Ok(Self::Listed { link, folder, files })
    }

    pub fn files(&self) -> Result<Files, String> {
        match self {
            Self::Folder(root) => on_disk(root),
            Self::Archive { bytes, folder } => archive::files(bytes, folder, LARGEST_JSON),
            Self::Package { bytes, folder } => archive::package(bytes, folder, LARGEST_JSON),
            Self::Listed { files, .. } => Ok(files.clone()),
        }
    }

    pub async fn read(self: Arc<Self>, file: String) -> Result<String, String> {
        if let Self::Listed { link, folder, files } = &*self {
            if !files.contains_key(&file) {
                return Err("not_found".into());
            }
            let path = format!("{folder}/{file}");
            return readable(&fetch::file(link, &path, LARGEST_TEXT).await?);
        }
        super::blocking(move || self.read_here(&file)).await
    }

    fn read_here(&self, file: &str) -> Result<String, String> {
        let below = |folder: &str| match folder {
            "" => file.to_string(),
            folder => format!("{folder}/{file}"),
        };
        let data = match self {
            Self::Folder(root) => {
                // A link in the plugin could lead anywhere.
                let root = root.canonicalize().map_err(|_| "not_found")?;
                let path = root.join(file).canonicalize().map_err(|_| "not_found")?;
                if !path.starts_with(&root) || !path.is_file() {
                    return Err("not_found".into());
                }
                if fs::metadata(&path).map_err(|_| "unreadable")?.len() > LARGEST_TEXT {
                    return Err("too_large".into());
                }
                fs::read(&path).map_err(|_| "unreadable")?
            }
            Self::Archive { bytes, folder } => archive::file(bytes, &below(folder), LARGEST_TEXT)?,
            Self::Package { bytes, folder } => {
                archive::packaged(bytes, &below(folder), LARGEST_TEXT)?
            }
            Self::Listed { .. } => return Err("not_found".into()),
        };
        readable(&data)
    }
}
