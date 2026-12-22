// Purpose: Hand a file shown in the app to the user's default text editor.

use crate::platform::tool_catalog::availability;
use std::path::Path;
use std::process::Command;

fn check(path: &Path) -> Result<(), String> {
    availability::require_path(path, false)?;
    if !path.is_absolute() || !path.is_file() {
        return Err("file_unavailable".into());
    }
    Ok(())
}

/// `open -t` always picks a text editor. A plain open would run scripts and hand config files to
/// whatever app claims their extension.
#[tauri::command]
pub async fn open_in_text_editor(path: String) -> Result<(), String> {
    check(Path::new(&path))?;
    let status = Command::new("/usr/bin/open")
        .arg("-t")
        .arg(&path)
        .status()
        .map_err(|err| err.to_string())?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| "open_failed".into())
}

#[cfg(test)]
mod tests {
    use super::check;
    use std::path::Path;

    #[test]
    fn only_existing_absolute_files_can_be_opened() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("AGENTS.md");
        std::fs::write(&file, "x").unwrap();
        assert!(check(&file).is_ok());
        assert!(check(dir.path()).is_err());
        assert!(check(&dir.path().join("missing.md")).is_err());
        assert!(check(Path::new("-a")).is_err());
    }
}
