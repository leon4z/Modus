// Purpose: Say where the user moved an agent's files to, for when the built-in location is wrong.
//! Taken from the tool registry, so this page and the Rules, Skills and MCP pages agree.

use crate::adapters::{
    DetectedTool, ToolCapability, ToolCapabilityFormat, ToolCapabilityKind,
    ToolCapabilitySourceConfidence,
};
use crate::platform::tool_capabilities::effective_capabilities::CUSTOM_GLOBAL_RULE_FILE;
use crate::platform::tool_catalog::registry::moves_as_one_folder;
use crate::domains::skills::detected_tool_can_read_shared_skills;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Places {
    pub rule_folder: Option<PathBuf>,
    /// The global rule file, read next to the built-in one.
    pub rule_file: Option<PathBuf>,
    pub skills: Option<PathBuf>,
    /// The folder of an agent whose files move together.
    pub folder: Option<PathBuf>,
    /// Built-in files and the ones to read instead.
    files: Vec<(PathBuf, PathBuf)>,
    pub reads_shared: Option<bool>,
}

impl Places {
    pub fn of(tool: &DetectedTool) -> Self {
        let path = |capability: &ToolCapability| {
            let file = capability.source_path.split('#').next().unwrap_or_default();
            PathBuf::from(shellexpand::tilde(file).as_ref())
        };
        let rules = || {
            tool.capabilities.iter().filter(|capability| {
                capability.kind == ToolCapabilityKind::Rule
                    && capability.source_confidence
                        == ToolCapabilitySourceConfidence::UserConfigured
            })
        };
        Self {
            rule_folder: rules()
                .find(|capability| capability.format == ToolCapabilityFormat::Directory)
                .map(path),
            rule_file: rules()
                .find(|capability| capability.id == CUSTOM_GLOBAL_RULE_FILE)
                .map(path),
            skills: (tool.skills_dir != tool.default_skills_dir && !tool.skills_dir.is_empty())
                .then(|| PathBuf::from(&tool.skills_dir)),
            folder: (moves_as_one_folder(&tool.id) && tool.config_dir != tool.default_config_dir)
                .then(|| PathBuf::from(shellexpand::tilde(&tool.config_dir).as_ref())),
            files: tool.moved_files.iter()
                .map(|file| {
                    let chosen = shellexpand::tilde(&file.path);
                    (PathBuf::from(&file.default_path), PathBuf::from(chosen.as_ref()))
                })
                .collect(),
            reads_shared: Some(detected_tool_can_read_shared_skills(tool)),
        }
    }

    /// The file to read in place of `default`, which is `default` itself unless the user moved it.
    pub fn file(&self, default: PathBuf) -> PathBuf {
        let moved = self.files.iter().find(|(from, _)| *from == default);
        moved.map_or(default, |(_, to)| to.clone())
    }

    pub fn skills(&self, default: &Path) -> PathBuf {
        self.skills.clone().unwrap_or_else(|| default.to_path_buf())
    }
}
