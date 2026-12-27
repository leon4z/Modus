// Purpose: Say where the folders of an agent are, for when the built-in location is wrong.

use super::declared::declared_home;
use crate::platform::config::AppConfig;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// A folder an agent keeps its own files in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentFolder {
    /// The built-in location.
    pub default: PathBuf,
    /// Where it is now, whether or not it exists.
    pub path: PathBuf,
    /// The clients that use it. Empty when every client shares one folder.
    pub clients: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Move {
    from: PathBuf,
    to: PathBuf,
    /// The chosen folder. Files next to a folder can move into it, so this is not always `to`.
    folder: PathBuf,
}

/// The folders the user chose in Settings, by built-in location. Everything below a folder moves
/// with it, and paths outside stay the same.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folders {
    home: PathBuf,
    moves: Vec<Move>,
}

impl Folders {
    pub fn new<'a>(home: &Path, chosen: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut moves = Vec::new();
        for (from, to) in chosen {
            let from = PathBuf::from(from);
            let Some(to) = declared_home(home, Some(OsStr::new(to)), "") else {
                continue;
            };
            // Claude Code keeps this file next to its default folder, but inside any other one.
            if from == home.join(".claude") {
                moves.push(Move {
                    from: home.join(".claude.json"),
                    to: to.join(".claude.json"),
                    folder: to.clone(),
                });
            }
            moves.push(Move { from, folder: to.clone(), to });
        }
        Self { home: home.to_path_buf(), moves }
    }

    /// What Settings says about one built-in agent.
    pub fn saved(home: &Path, config: &AppConfig, tool_id: &str) -> Self {
        let chosen = config.tool_folders.get(tool_id).into_iter().flatten();
        Self::new(home, chosen.map(|(from, to)| (from.as_str(), to.as_str())))
    }

    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }

    fn moved(&self, path: &Path) -> Option<(PathBuf, &Move)> {
        self.moves
            .iter()
            .filter_map(|change| Some((path.strip_prefix(&change.from).ok()?, change)))
            .min_by_key(|(rest, _)| rest.components().count())
            .map(|(rest, change)| {
                let whole = rest.as_os_str().is_empty();
                let path = if whole { change.to.clone() } else { change.to.join(rest) };
                (path, change)
            })
    }

    /// Where a file or folder is now, whether or not it exists.
    pub fn path(&self, default: &Path) -> PathBuf {
        self.moved(default).map_or_else(|| default.to_path_buf(), |(path, _)| path)
    }

    /// The same, but nothing while the chosen folder is gone. Listing the default again would
    /// show files the agent does not use, and writing would create the missing folder.
    pub fn usable(&self, default: &Path) -> Option<PathBuf> {
        match self.moved(default) {
            Some((path, change)) => change.folder.is_dir().then_some(path),
            None => Some(default.to_path_buf()),
        }
    }

    /// `usable` for a source that may name a section after `#`.
    pub fn usable_source(&self, source: &str) -> Option<String> {
        let (file, section) = source.split_at(source.find('#').unwrap_or(source.len()));
        if self.moved(Path::new(file)).is_none() {
            return Some(source.to_string());
        }
        Some(format!("{}{section}", self.usable(Path::new(file))?.to_string_lossy()))
    }

    /// Some labels show the built-in location.
    pub fn label(&self, label: &str) -> String {
        let Some((client, path)) = label.find("~/").map(|start| label.split_at(start)) else {
            return label.to_string();
        };
        let Some((path, _)) = self.moved(&self.home.join(&path[2..])) else {
            return label.to_string();
        };
        let path = match path.strip_prefix(&self.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.to_string_lossy().into_owned(),
        };
        format!("{client}{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_below_a_folder_moves_and_nothing_else_does() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let new = home.join("new");
        std::fs::create_dir(&new).unwrap();
        let from = home.join(".gemini").to_string_lossy().into_owned();
        let folders = Folders::new(home, [(from.as_str(), "~/new")]);
        assert_eq!(folders.path(&home.join(".gemini")), new);
        assert_eq!(folders.path(&home.join(".gemini/config/a")), new.join("config/a"));
        for other in [".gemini-cli/a", ".agents/skills"] {
            assert_eq!(folders.path(&home.join(other)), home.join(other));
        }
        let source = format!("{from}/config/mcp_config.json#mcpServers");
        let moved = format!("{}/config/mcp_config.json#mcpServers", new.display());
        assert_eq!(folders.usable_source(&source), Some(moved));
        assert_eq!(folders.label("CLI · ~/.gemini/skills"), "CLI · ~/new/skills");
        assert_eq!(folders.label("CLI · settings.json"), "CLI · settings.json");

        std::fs::remove_dir(&new).unwrap();
        assert_eq!(folders.usable_source(&source), None);
        assert_eq!(folders.path(&home.join(".gemini/a")), new.join("a"));
    }

    #[test]
    fn the_state_file_of_claude_code_moves_into_the_chosen_folder() {
        let home = Path::new("/Users/visual");
        let folders = Folders::new(home, [("/Users/visual/.claude", "/Users/visual/work")]);
        for (from, to) in [
            (".claude.json", "work/.claude.json"),
            (".claude/skills", "work/skills"),
            (".claude.json.backup", ".claude.json.backup"),
        ] {
            assert_eq!(folders.path(&home.join(from)), home.join(to));
        }
    }

    #[test]
    fn unsafe_folders_are_ignored() {
        let home = Path::new("/Users/visual");
        for folder in ["", "relative", "/a/../b", "/a#b", "/a*"] {
            assert!(Folders::new(home, [("/Users/visual/.codex", folder)]).is_empty(), "{folder}");
        }
    }
}
