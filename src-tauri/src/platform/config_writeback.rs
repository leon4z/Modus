// Purpose: Back up the native configuration snapshot and commit one guarded replacement.

use sha2::{Digest, Sha256};
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::{Builder, NamedTempFile};

const READ_FAILED: &str = "Configuration cannot be read";
const BACKUP_FAILED: &str = "Configuration backup could not be created";
const WRITE_FAILED: &str = "Configuration could not be saved";
pub(crate) const STALE_EDIT: &str = "configuration_changed";

#[cfg(target_os = "macos")]
pub(crate) fn move_exclusive(src: &Path, dst: &Path) -> Result<(), String> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let src = CString::new(src.as_os_str().as_bytes()).map_err(|_| STALE_EDIT)?;
    let dst = CString::new(dst.as_os_str().as_bytes()).map_err(|_| STALE_EDIT)?;
    // SAFETY: both paths are live NUL-terminated strings. RENAME_EXCL is atomic.
    if unsafe { libc::renamex_np(src.as_ptr(), dst.as_ptr(), libc::RENAME_EXCL) } == 0 {
        return Ok(());
    }
    let err = std::io::Error::last_os_error();
    if err.kind() == std::io::ErrorKind::AlreadyExists {
        Err(STALE_EDIT.into())
    } else {
        Err(err.to_string())
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn move_exclusive(src: &Path, dst: &Path) -> Result<(), String> {
    if dst.try_exists().map_err(|_| STALE_EDIT)? {
        return Err(STALE_EDIT.into());
    }
    fs::rename(src, dst).map_err(|e| e.to_string())
}

/// Writes a file that is not there yet, readable by this user only. Never replaces one.
pub(crate) fn create_private(path: &Path, content: &str) -> Result<(), String> {
    let parent = path.parent().ok_or(WRITE_FAILED)?;
    fs::create_dir_all(parent).map_err(|_| WRITE_FAILED)?;
    let mut staged = Builder::new()
        .prefix(".modus-config-")
        .tempfile_in(parent)
        .map_err(|_| WRITE_FAILED)?;
    staged
        .write_all(content.as_bytes())
        .map_err(|_| WRITE_FAILED)?;
    staged.as_file().sync_all().map_err(|_| WRITE_FAILED)?;
    staged
        .persist_noclobber(path)
        .map_err(|error| match error.error.kind() {
            io::ErrorKind::AlreadyExists => STALE_EDIT,
            _ => WRITE_FAILED,
        })?;
    Ok(())
}

pub(crate) struct Snapshot {
    destination: PathBuf,
    metadata: Metadata,
    pub content: String,
}

impl Snapshot {
    pub fn open(source: &Path, home: &Path) -> Result<Self, String> {
        let home = home.canonicalize().map_err(|_| READ_FAILED)?;
        Self::read(source, Some(&home))
    }

    /// Whether a file that is not there yet would be created in the user home.
    pub fn stays_in(source: &Path, home: &Path) -> bool {
        let existing = source
            .ancestors()
            .skip(1)
            .find(|path| path.symlink_metadata().is_ok());
        let folder = existing.and_then(|path| path.canonicalize().ok());
        let home = home.canonicalize();
        folder.is_some_and(|folder| home.is_ok_and(|home| folder.starts_with(home)))
    }

    pub fn is_direct(source: &Path) -> bool {
        source.ancestors().all(|path| {
            // macOS provides these top-level aliases on the system volume.
            #[cfg(target_os = "macos")]
            if matches!(path.to_str(), Some("/tmp" | "/var" | "/etc")) {
                return true;
            }
            !path.is_symlink()
        })
    }

    pub fn open_direct(source: &Path) -> Result<Self, String> {
        if !Self::is_direct(source) {
            return Err(READ_FAILED.into());
        }
        Self::open_registered(source)
    }

    pub fn open_registered(source: &Path) -> Result<Self, String> {
        Self::read(source, None)
    }

    fn read(source: &Path, home: Option<&Path>) -> Result<Self, String> {
        let destination = source.canonicalize().map_err(|_| READ_FAILED)?;
        if home.is_some_and(|root| !destination.starts_with(root)) {
            return Err("Configuration must resolve to a file in the user home".to_string());
        }
        if !destination.is_file() {
            return Err(READ_FAILED.into());
        }
        let mut file = File::open(&destination).map_err(|_| READ_FAILED)?;
        let metadata = file.metadata().map_err(|_| READ_FAILED)?;
        let mut content = String::new();
        file.read_to_string(&mut content).map_err(|_| READ_FAILED)?;
        Ok(Self {
            destination,
            metadata,
            content,
        })
    }

    pub fn revision(&self, entry: Option<(&str, &str)>, fragment: &str) -> String {
        let mut hash = Sha256::new();
        hash.update(self.destination.as_os_str().as_encoded_bytes());
        hash.update([0, u8::from(entry.is_some())]);
        if let Some((source_path, name)) = entry {
            hash.update(source_path.len().to_le_bytes());
            hash.update(source_path.as_bytes());
            hash.update(name.len().to_le_bytes());
            hash.update(name.as_bytes());
        }
        hash.update(fragment.as_bytes());
        format!("{:x}", hash.finalize())
    }

    pub fn commit(
        &self,
        source: &Path,
        backup_dir: &Path,
        replacement: &str,
    ) -> Result<PathBuf, String> {
        self.commit_with(source, backup_dir, replacement, |staged, path| {
            staged
                .persist(path)
                .map(|_| ())
                .map_err(|error| error.error)
        })
    }

    fn commit_with(
        &self,
        source: &Path,
        backup_dir: &Path,
        replacement: &str,
        replace: impl FnOnce(NamedTempFile, &Path) -> io::Result<()>,
    ) -> Result<PathBuf, String> {
        // A rename only requires directory access. Check file write access as well.
        if self.metadata.permissions().readonly() {
            return Err(WRITE_FAILED.into());
        }
        let target = File::options()
            .read(true)
            .write(true)
            .open(&self.destination)
            .map_err(|_| WRITE_FAILED)?;
        // Serialize cooperating writers through the final comparison and rename.
        target.try_lock().map_err(|error| match error {
            fs::TryLockError::WouldBlock => STALE_EDIT,
            fs::TryLockError::Error(_) => WRITE_FAILED,
        })?;
        // Keep a private copy of the exact bytes used for the merge.
        fs::create_dir_all(backup_dir).map_err(|_| BACKUP_FAILED)?;
        let prefix = chrono::Utc::now()
            .format("config_%Y%m%d_%H%M%S_")
            .to_string();
        let mut backup = Builder::new()
            .prefix(&prefix)
            .suffix(
                &source
                    .extension()
                    .map(|ext| format!(".{}", ext.to_string_lossy()))
                    .unwrap_or_default(),
            )
            .tempfile_in(backup_dir)
            .map_err(|_| BACKUP_FAILED)?;
        backup
            .write_all(self.content.as_bytes())
            .map_err(|_| BACKUP_FAILED)?;
        backup.as_file().sync_all().map_err(|_| BACKUP_FAILED)?;
        let (_, backup_path) = backup.keep().map_err(|_| BACKUP_FAILED)?;

        // Replace the resolved destination so that an allowed symlink stays in place.
        let parent = self.destination.parent().ok_or(WRITE_FAILED)?;
        let mut staged = Builder::new()
            .prefix(".modus-config-")
            .tempfile_in(parent)
            .map_err(|_| WRITE_FAILED)?;
        staged
            .write_all(replacement.as_bytes())
            .map_err(|_| WRITE_FAILED)?;
        staged
            .as_file()
            .set_permissions(self.metadata.permissions())
            .map_err(|_| WRITE_FAILED)?;
        staged.as_file().sync_all().map_err(|_| WRITE_FAILED)?;

        self.ensure_current(source, &target)?;
        replace(staged, &self.destination).map_err(|_| WRITE_FAILED)?;
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(backup_path)
    }

    fn ensure_current(&self, source: &Path, mut file: &File) -> Result<(), String> {
        let current = source.canonicalize().map_err(|_| STALE_EDIT)?;
        if current != self.destination {
            return Err(STALE_EDIT.to_string());
        }
        let metadata = file.metadata().map_err(|_| STALE_EDIT)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|_| STALE_EDIT)?;
        let live_path = source.canonicalize().map_err(|_| STALE_EDIT)?;
        let live_metadata = fs::metadata(&live_path).map_err(|_| STALE_EDIT)?;
        // An external editor can replace the path while this read still holds the old file open.
        if !same_file(&metadata, &self.metadata)
            || metadata.permissions() != self.metadata.permissions()
            || metadata.modified().ok() != self.metadata.modified().ok()
            || bytes != self.content.as_bytes()
            || live_path != self.destination
            || !same_file(&live_metadata, &metadata)
            || live_metadata.modified().ok() != metadata.modified().ok()
            || live_metadata.permissions() != metadata.permissions()
            || live_metadata.len() != metadata.len()
        {
            return Err(STALE_EDIT.to_string());
        }
        Ok(())
    }
}

#[cfg(unix)]
fn same_file(left: &Metadata, right: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    left.dev() == right.dev() && left.ino() == right.ino()
}

#[cfg(not(unix))]
fn same_file(left: &Metadata, right: &Metadata) -> bool {
    left.created().ok() == right.created().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn direct_sources_allow_system_aliases_but_not_user_directory_links() {
        #[cfg(target_os = "macos")]
        for path in ["/var/folders", "/tmp"] {
            assert!(Snapshot::is_direct(Path::new(path)));
        }
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("directory");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("x.yml"), "[]").unwrap();
        std::os::unix::fs::symlink(&dir, home.path().join("link")).unwrap();
        assert!(Snapshot::open_direct(&dir.join("x.yml")).is_ok());
        assert!(Snapshot::open_direct(&home.path().join("link/x.yml")).is_err());
    }

    #[test]
    fn writes_from_a_private_byte_exact_backup_and_restores_original() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("mcp.json");
        let original = "{\n  \"mcpServers\": {}\n}\n";
        fs::write(&path, original).unwrap();
        let snapshot = Snapshot::open(&path, home.path()).unwrap();
        let backup = snapshot
            .commit(&path, &home.path().join("backup"), "{}")
            .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        assert_eq!(fs::read(&backup).unwrap(), original.as_bytes());
        fs::copy(backup, &path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
    }

    #[test]
    fn rejects_backup_failure_commit_failure_and_late_external_changes() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("mcp.json");
        fs::write(&path, "original").unwrap();
        let snapshot = Snapshot::open(&path, home.path()).unwrap();
        assert_eq!(
            snapshot.commit(&path, &path, "new").unwrap_err(),
            BACKUP_FAILED
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        let backups = home.path().join("backup");
        let error = snapshot
            .commit_with(&path, &backups, "new", |_, _| {
                Err(io::Error::other("injected failure"))
            })
            .unwrap_err();
        assert_eq!(error, WRITE_FAILED);
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 2);
        fs::write(&path, "external adjustment").unwrap();
        assert_eq!(
            snapshot.commit(&path, &backups, "new").unwrap_err(),
            STALE_EDIT
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "external adjustment");
    }

    #[test]
    fn rejects_competing_writer_and_read_only_file() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("opencode.jsonc");
        let backups = home.path().join("backups");
        fs::write(&path, "original").unwrap();
        let snapshot = Snapshot::open_registered(&path).unwrap();
        let writer = File::options().write(true).open(&path).unwrap();
        writer.try_lock().unwrap();
        assert_eq!(
            snapshot.commit(&path, &backups, "new").unwrap_err(),
            STALE_EDIT
        );
        drop(writer);
        let mut perms = snapshot.metadata.permissions();
        perms.set_readonly(true);
        fs::set_permissions(&path, perms).unwrap();
        assert_eq!(
            Snapshot::open_registered(&path)
                .unwrap()
                .commit(&path, &backups, "new")
                .unwrap_err(),
            WRITE_FAILED
        );
        fs::set_permissions(&path, snapshot.metadata.permissions()).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "original");
        assert!(!backups.exists());
    }

    #[cfg(unix)]
    #[test]
    fn preserves_a_native_link_and_rejects_a_redirected_destination() {
        use std::os::unix::fs::symlink;
        let home = tempfile::tempdir().unwrap();
        let home_path = home.path();
        let target = home_path.join("target.json");
        let link = home_path.join("mcp.json");
        fs::write(&target, "{}").unwrap();
        symlink(&target, &link).unwrap();
        let snapshot = Snapshot::open(&link, home_path).unwrap();
        let backups = home_path.join("backup");
        snapshot
            .commit(&link, &backups, "{ \"other\": true }")
            .unwrap();
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&target).unwrap(), "{ \"other\": true }");
        let current = Snapshot::open_registered(&link).unwrap();
        let redirected = tempfile::NamedTempFile::new().unwrap();
        fs::write(redirected.path(), &current.content).unwrap();
        fs::remove_file(&link).unwrap();
        symlink(redirected.path(), &link).unwrap();
        assert!(Snapshot::open(&link, home_path).is_err());
        let changed = Snapshot::open_registered(&link).unwrap();
        assert_ne!(
            current.revision(None, &current.content),
            changed.revision(None, &changed.content)
        );
        assert_eq!(
            snapshot.commit(&link, &backups, "{}").unwrap_err(),
            STALE_EDIT
        );
    }
}
