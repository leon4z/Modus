// Purpose: Find the projects agents already know, and the folders each one searches for a project.

use super::sources::{json, toml_file};
use super::{Origin, RecordedProject};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Every project recorded by an agent, in path order, with the agents that recorded it.
pub(super) fn recorded(home: &Path) -> Vec<RecordedProject> {
    let mut found: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
    if let Ok(Some(config)) = json(&home.join(".claude.json")) {
        if let Some(projects) = config.get("projects").and_then(|value| value.as_object()) {
            for path in projects.keys() {
                found.entry(path.clone()).or_default().push("claude-code");
            }
        }
    }
    if let Ok(Some(config)) = toml_file(&home.join(".codex/config.toml")) {
        if let Some(projects) = config.get("projects").and_then(|value| value.as_table()) {
            for path in projects.keys() {
                found.entry(path.clone()).or_default().push("codex");
            }
        }
    }
    found
        .into_iter()
        .filter(|(path, _)| {
            let path = Path::new(path);
            path.is_absolute()
                && path != home
                && path.parent().is_some()
                && !known_missing(home, path)
        })
        .map(|(path, agents)| RecordedProject { path, agents })
        .collect()
}

/// Folders macOS guards, and other volumes, are never touched before the user picks one.
fn known_missing(home: &Path, path: &Path) -> bool {
    let guarded = ["Desktop", "Documents", "Downloads", "Library"]
        .iter()
        .any(|name| path.starts_with(home.join(name)));
    !guarded && !path.starts_with("/Volumes") && matches!(path.try_exists(), Ok(false))
}

pub(super) struct Project {
    /// The folder the agent starts in, with links resolved as the agent sees it.
    pub cwd: PathBuf,
    pub git_root: Option<PathBuf>,
}

impl Project {
    pub fn open(path: &Path) -> Result<Self, String> {
        let cwd = fs::canonicalize(path).map_err(|_| "project_unavailable")?;
        // Reading the folder tells a refused permission apart from an empty project.
        fs::read_dir(&cwd).map_err(|_| "project_unavailable")?;
        let git_root = cwd
            .ancestors()
            .find(|dir| dir.join(".git").exists())
            .map(Path::to_path_buf);
        Ok(Self { cwd, git_root })
    }

    /// From the start folder up to the repository root, nearest first.
    pub fn in_repository(&self) -> Vec<&Path> {
        match &self.git_root {
            Some(root) => self
                .cwd
                .ancestors()
                .take_while(|dir| dir.starts_with(root))
                .collect(),
            None => vec![&self.cwd],
        }
    }

    /// Every folder above and including the start folder, nearest first, without the disk root.
    pub fn upward(&self) -> Vec<&Path> {
        self.cwd
            .ancestors()
            .filter(|dir| dir.parent().is_some())
            .collect()
    }

    pub fn origin(&self, dir: &Path) -> Origin {
        let inside = self.git_root.as_deref().unwrap_or(&self.cwd);
        if dir.starts_with(inside) {
            Origin::Project
        } else {
            Origin::Parent
        }
    }

    /// Agents record a project under its repository root, or its own folder without one.
    pub fn keys(&self) -> Vec<String> {
        self.git_root
            .iter()
            .chain([&self.cwd])
            .map(|path| path.to_string_lossy().to_string())
            .collect()
    }
}
