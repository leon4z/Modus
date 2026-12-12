// Purpose: Back up the native Antigravity JSON snapshot and commit one guarded replacement.

use sha2::{Digest, Sha256};
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::{Builder, NamedTempFile};

const READ_FAILED: &str = "Antigravity MCP configuration cannot be read";
const BACKUP_FAILED: &str = "Antigravity MCP backup could not be created";
const WRITE_FAILED: &str = "Antigravity MCP configuration could not be saved";
pub(super) const STALE_EDIT: &str =
    "Antigravity MCP configuration changed. Refresh the entry before saving again.";

pub(super) struct Snapshot {
    destination: PathBuf,
    metadata: Metadata,
    pub content: String,
}

impl Snapshot {
    pub fn open(source: &Path, home: &Path) -> Result<Self, String> {
        let home = home.canonicalize().map_err(|_| READ_FAILED)?;
        let destination = source.canonicalize().map_err(|_| READ_FAILED)?;
        if !destination.starts_with(home) || !destination.is_file() {
            return Err(
                "Antigravity MCP configuration must resolve to a file in the user home".to_string(),
            );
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

    pub fn revision(&self, fragment: &str) -> String {
        let mut hash = Sha256::new();
        hash.update(self.destination.as_os_str().as_encoded_bytes());
        hash.update([0]);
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
        // Keep a private copy of the exact bytes used for the merge.
        fs::create_dir_all(backup_dir).map_err(|_| BACKUP_FAILED)?;
        let prefix = chrono::Utc::now().format("mcp_%Y%m%d_%H%M%S_").to_string();
        let mut backup = Builder::new()
            .prefix(&prefix)
            .suffix(".json")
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
            .prefix(".modus-mcp-")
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

        self.ensure_current(source)?;
        replace(staged, &self.destination).map_err(|_| WRITE_FAILED)?;
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
        Ok(backup_path)
    }

    fn ensure_current(&self, source: &Path) -> Result<(), String> {
        let current = source.canonicalize().map_err(|_| STALE_EDIT)?;
        if current != self.destination {
            return Err(STALE_EDIT.to_string());
        }
        let mut file = File::open(&current).map_err(|_| STALE_EDIT)?;
        let metadata = file.metadata().map_err(|_| STALE_EDIT)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|_| STALE_EDIT)?;
        let live_path = source.canonicalize().map_err(|_| STALE_EDIT)?;
        let live_metadata = fs::metadata(&live_path).map_err(|_| STALE_EDIT)?;
        // An external editor can replace the path while this read still holds the old file open.
        if !same_file(&metadata, &self.metadata)
            || metadata.modified().ok() != self.metadata.modified().ok()
            || bytes != self.content.as_bytes()
            || live_path != self.destination
            || !same_file(&live_metadata, &metadata)
            || live_metadata.modified().ok() != metadata.modified().ok()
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
        let redirected = tempfile::NamedTempFile::new().unwrap();
        fs::remove_file(&link).unwrap();
        symlink(redirected.path(), &link).unwrap();
        assert!(Snapshot::open(&link, home_path).is_err());
        assert_eq!(
            snapshot.commit(&link, &backups, "{}").unwrap_err(),
            STALE_EDIT
        );
    }
}
