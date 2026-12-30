// Purpose: Tell an open app that the command line changed something, so it reads its pages again.
// It only triggers a refresh. What may be saved is decided by the checks of each write.

use super::env;
use std::path::PathBuf;

fn path() -> PathBuf {
    env::data_dir().join("changed-outside")
}

/// Called before and after a change, so one that was interrupted is noticed too.
pub(crate) fn mark() {
    let now = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let _ = std::fs::create_dir_all(env::data_dir());
    let _ = std::fs::write(path(), now.to_string());
}

#[tauri::command(async)]
pub fn last_outside_change() -> String {
    std::fs::read_to_string(path()).unwrap_or_default()
}
