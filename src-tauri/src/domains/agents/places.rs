// Purpose: Say where the files of an agent are when the user moved its folder.
//! Taken from the tool registry, so this page and the Rules, Skills and MCP pages agree.

use crate::adapters::DetectedTool;
use crate::domains::skills::detected_tool_can_read_shared_skills;
use crate::platform::tool_adapters::Folders;
use crate::platform::tool_capabilities::effective_capabilities::CUSTOM_GLOBAL_RULE_FILE;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Places {
    folders: Folders,
    /// The global rule file, read next to the built-in one.
    pub rule_file: Option<PathBuf>,
    pub reads_shared: Option<bool>,
    /// The folder of one member, where hooks can be as well.
    pub workspace: Option<PathBuf>,
}

impl Places {
    pub fn of(home: &Path, tool: &DetectedTool) -> Self {
        let rule_file = tool.capabilities.iter()
            .find(|capability| capability.id == CUSTOM_GLOBAL_RULE_FILE)
            .map(|capability| PathBuf::from(shellexpand::tilde(&capability.source_path).as_ref()));
        let folders = tool.folders.iter().filter(|folder| folder.path != folder.default_path);
        let folders = folders.map(|folder| (folder.default_path.as_str(), folder.path.as_str()));
        Self {
            folders: Folders::new(home, folders),
            rule_file,
            reads_shared: Some(detected_tool_can_read_shared_skills(tool)),
            workspace: None,
        }
    }

    /// The same for a member that has a whole copy of this folder of the agent.
    pub fn in_folder(mut self, home: &Path, default: &Path, folder: &Path) -> Self {
        if let (Some(default), Some(folder)) = (default.to_str(), folder.to_str()) {
            self.folders = Folders::new(home, [(default, folder)]);
        }
        self
    }

    /// Only what Settings says about the folders.
    pub fn saved(home: &Path, id: &str) -> Self {
        let folders = Folders::saved(home, &crate::platform::config::load_config(), id);
        Self { folders, ..Self::default() }
    }

    /// Where a file or folder is now, given its built-in location.
    pub fn at(&self, default: PathBuf) -> PathBuf {
        self.folders.path(&default)
    }
}
