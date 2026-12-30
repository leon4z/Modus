// Purpose: Find the projects agents already know, and the folders each one searches for a project.

use super::sources::{json, toml_file};
use super::Origin;
use crate::platform::config::AppConfig;
use crate::platform::tool_adapters::Folders;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Every project recorded by an agent, in path order.
pub(super) fn recorded(home: &Path, config: &AppConfig) -> Vec<String> {
    let place = |id: &str, file: &str| Folders::saved(home, config, id).path(&home.join(file));
    let mut found = BTreeSet::new();
    if let Ok(Some(config)) = json(&place("claude-code", ".claude.json")) {
        if let Some(projects) = config.get("projects").and_then(|value| value.as_object()) {
            found.extend(projects.keys().cloned());
        }
    }
    if let Ok(Some(config)) = toml_file(&place("codex", ".codex/config.toml")) {
        if let Some(projects) = config.get("projects").and_then(|value| value.as_table()) {
            found.extend(projects.keys().cloned());
        }
    }
    found
        .into_iter()
        .filter(|path| {
            let path = Path::new(path);
            path.is_absolute()
                && path != home
                && path.parent().is_some()
                && !known_missing(home, path)
        })
        .collect()
}

fn known_missing(home: &Path, path: &Path) -> bool {
    !guarded(home, path) && matches!(path.try_exists(), Ok(false))
}

/// Resolves `..` without touching the disk.
pub(super) fn tidy(path: &Path) -> PathBuf {
    let mut tidy = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                tidy.pop();
            }
            part => tidy.push(part),
        }
    }
    tidy
}

/// Folders macOS guards, and other volumes, are never touched before the user picks one.
pub(super) fn guarded(home: &Path, path: &Path) -> bool {
    let path = tidy(path);
    path.starts_with("/Volumes")
        || ["Desktop", "Documents", "Downloads", "Library"]
            .iter()
            .any(|name| path.starts_with(home.join(name)))
}

/// Certain that nothing is there. Folders macOS guards and other disks are not looked at.
pub(super) fn gone(home: &Path, path: &Path) -> bool {
    let missing = |error: std::io::Error| error.kind() == std::io::ErrorKind::NotFound;
    path.is_absolute() && !guarded(home, path) && std::fs::metadata(path).is_err_and(missing)
}

/// A path a plugin names in its own folder. Agents ignore one that leads out of it. A link may,
/// but not into a folder macOS guards.
pub(super) fn inside(root: &Path, path: &str) -> Option<PathBuf> {
    let path = tidy(&root.join(path));
    let home = crate::platform::env::home_dir();
    let leads_to_guarded = || {
        let real = super::sources::real(&path);
        real != path && guarded(&home, &real) && !guarded(&home, root)
    };
    (path.starts_with(tidy(root)) && !leads_to_guarded()).then_some(path)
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
