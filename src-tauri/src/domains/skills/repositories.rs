// Purpose: Low-level filesystem primitives reused across Skill directory workflows.
//
// Repository helpers own the actual mutation against directories, files, and symlinks.
// They contain no policy decisions and no plan/preview construction.

use super::types::SkillFileEntry;
use crate::platform::tool_catalog::availability::{self, ProtectedSources};
use std::path::{Path, PathBuf};

/// Delete `path` whether it is a regular directory, file, or symlink. Returns a
/// human-readable error string on failure.
pub(crate) fn remove_skill_path(path: &Path) -> Result<(), String> {
    availability::require_path(path, true)?;
    if path.is_dir() && !path.is_symlink() {
        std::fs::remove_dir_all(path)
            .map_err(|e| format!("Failed to delete {}: {}", path.display(), e))
    } else {
        std::fs::remove_file(path)
            .map_err(|e| format!("Failed to delete {}: {}", path.display(), e))
    }
}

/// How a deleted Skill leaves its directory. Tests and scenarios pass their own function so they
/// never add files to the real Trash.
pub(crate) type SkillTrash<'a> = &'a dyn Fn(&Path) -> Result<(), String>;

/// Move a real Skill to the macOS Trash. On failure the original stays in place. There is no
/// fallback to permanent deletion.
pub(crate) fn trash_skill_path(path: &Path) -> Result<(), String> {
    availability::require_path(path, true)?;
    if path.is_symlink() {
        return Err("unsafe_path".into());
    }
    trash_entry(path).map(|_| ())
}

#[cfg(target_os = "macos")]
pub(crate) fn trash_entry(path: &Path) -> Result<Option<PathBuf>, String> {
    use objc2_foundation::{NSFileManager, NSURL};
    let url = NSURL::from_file_path(path).ok_or("unsafe_path")?;
    let mut result = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut result))
        .map_err(|error| format!("trash_failed: {error}"))?;
    Ok(result.and_then(|url| url.to_file_path()))
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn trash_entry(_: &Path) -> Result<Option<PathBuf>, String> {
    Err("trash_failed: unsupported platform".into())
}

/// Remove `path` only when the directory entry is still a symlink. The final
/// mutation always uses `remove_file`, so a concurrently recreated directory
/// is never removed recursively by an uninstall operation.
pub(crate) fn remove_skill_symlink(path: &Path) -> Result<(), String> {
    availability::require_path(path, false)?;
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|e| format!("Failed to inspect Skill link {}: {}", path.display(), e))?;
    if !metadata.file_type().is_symlink() {
        return Err(format!(
            "Refusing to uninstall non-symlink Skill path: {}",
            path.display()
        ));
    }
    std::fs::remove_file(path)
        .map_err(|e| format!("Failed to delete Skill link {}: {}", path.display(), e))
}

/// Heuristic check for a usable Skill directory: must exist as a directory and
/// contain a `SKILL.md` file at its root.
pub(crate) fn is_valid_skill_dir(path: &Path) -> bool {
    let protected = ProtectedSources::current();
    !protected.blocks(path, false) && !protected.blocks(&path.join("SKILL.md"), false)
        && path.exists() && path.is_dir() && path.join("SKILL.md").exists()
}

/// Walk the directory tree rooted at `root` and append a `SkillFileEntry` for
/// each entry encountered. Paths in the result are relative to `root`.
pub(crate) fn collect_files_recursive(root: &Path, dir: &Path, entries: &mut Vec<SkillFileEntry>) {
    collect_files_with_policy(root, dir, entries, &ProtectedSources::current());
}

fn collect_files_with_policy(root: &Path, dir: &Path, entries: &mut Vec<SkillFileEntry>, protected: &ProtectedSources) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_symlink() || protected.blocks(&path, false) {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string();
        let is_dir = path.is_dir();
        entries.push(SkillFileEntry {
            relative_path: rel.clone(),
            is_dir,
        });
        if is_dir {
            collect_files_with_policy(root, &path, entries, protected);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_skill_symlink_refuses_regular_file_and_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("skill-file");
        let directory = tmp.path().join("skill-directory");
        std::fs::write(&file, "guard").unwrap();
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("SKILL.md"), "# guard").unwrap();

        assert!(remove_skill_symlink(&file).is_err());
        assert!(remove_skill_symlink(&directory).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "guard");
        assert_eq!(
            std::fs::read_to_string(directory.join("SKILL.md")).unwrap(),
            "# guard"
        );
    }

    #[cfg(unix)]
    #[test]
    fn remove_skill_symlink_removes_only_the_link() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        let link = tmp.path().join("link");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("SKILL.md"), "# source").unwrap();
        std::os::unix::fs::symlink(&source, &link).unwrap();

        remove_skill_symlink(&link).unwrap();

        assert!(!link.exists());
        assert!(!link.is_symlink());
        assert_eq!(
            std::fs::read_to_string(source.join("SKILL.md")).unwrap(),
            "# source"
        );
    }
}
