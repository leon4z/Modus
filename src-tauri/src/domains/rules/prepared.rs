// Purpose: One change to a rule file as it was checked. The command line writes exactly this.

use super::preview::{self, Operation, Preview};
use super::*;
use crate::adapters::ToolRegistry;
use crate::platform::config_writeback::STALE_EDIT;

pub(crate) struct Prepared {
    pub tool: String,
    pub path: String,
    pub operation: Operation,
    /// The new text, or the new name.
    content: String,
    checked: Preview,
}

pub(crate) fn prepare(
    registry: &ToolRegistry,
    tool: &str,
    path: &str,
    operation: Operation,
    content: &str,
) -> Result<Prepared, String> {
    let checked = preview::inspect(registry, tool, path, operation, content)?;
    if let Some(reason) = checked.blocked {
        return Err(format!("rule_{reason}"));
    }
    Ok(Prepared {
        tool: tool.into(),
        path: checked.path.to_string_lossy().into_owned(),
        operation,
        content: content.into(),
        checked,
    })
}

impl Prepared {
    /// Changes with anything that matters to this change.
    pub fn revision(&self) -> &str {
        &self.checked.revision
    }

    pub fn warnings(&self) -> &[&'static str] {
        &self.checked.warnings
    }

    /// Every agent that uses the file.
    pub fn tools(&self) -> &[String] {
        &self.checked.tools
    }

    pub fn creates(&self) -> bool {
        self.checked.missing
    }

    /// The text before and after. `None` for a rename or a deletion.
    pub fn texts(&self) -> Option<(String, String)> {
        let before = || self.checked.snapshot.as_ref().map(|old| old.content.clone()).unwrap_or_default();
        let after = match self.operation {
            Operation::Save | Operation::Create | Operation::Copy => self.content.clone(),
            Operation::Append => format!("{}\n\n{}", before().trim_end(), self.content),
            Operation::Inject => self.checked.injection_content.clone()?,
            Operation::Remove => remove_block(&before()),
            Operation::Delete | Operation::Rename => return None,
        };
        Some((before(), after))
    }

    /// Returns where something went, for a rename or a deletion.
    pub fn write(self, registry: &ToolRegistry) -> Result<Option<String>, String> {
        let Self { tool, path, operation, content, checked } = self;
        match operation {
            Operation::Save => {
                let snapshot = checked.snapshot.ok_or(STALE_EDIT)?;
                let expected = snapshot.content.clone();
                files::save_snapshot(registry, &tool, &path, &content, &expected, Some(snapshot))?;
            }
            Operation::Create => create_rule_file_domain(registry, tool, path, content)?,
            Operation::Copy | Operation::Append => {
                let append = operation == Operation::Append;
                files::copy_snapshot(registry, &tool, &path, &content, append, checked.snapshot)?;
            }
            Operation::Delete | Operation::Rename => {
                let entry = checked.entry.ok_or(STALE_EDIT)?;
                return entry.apply(&tool).map(|to| Some(to.to_string_lossy().into_owned()));
            }
            Operation::Inject => {
                let tools = checked.tools.clone();
                preview::apply_injection(checked, &tool)?;
                management::update_baselines_after_successful_sync(&tools)?;
            }
            Operation::Remove => {
                let result = leave_rule_management_targets_domain(
                    registry, "common_rule".into(), vec![tool], true, false, Some(checked),
                )?;
                if let Some(failure) = result.failed.into_iter().next() {
                    return Err(failure.message);
                }
            }
        }
        Ok(None)
    }
}

/// The file the global rule of an agent goes to.
pub(crate) fn global_rule_file(registry: &ToolRegistry, tool: &str) -> Option<String> {
    let config = app_config::load_config();
    resolve_effective_global_rule_target(registry, &config, tool).map(|target| target.expanded_key())
}
