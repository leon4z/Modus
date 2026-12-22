// Purpose: Bind WorkBuddy AI to its independent desktop and account storage.

use crate::adapters::ToolAdapter;
use std::path::Path;

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    super::workbuddy::desktop(home, "workbuddy-ai", "com.workbuddy.workbuddy-ai")
}
