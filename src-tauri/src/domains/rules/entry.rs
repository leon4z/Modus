//! Rename and deletion use the exact tree that passed the preview. Never remove a
//! freshly enumerated set of files. Deletion moves the whole entry into a backup.
use super::{files, preview, RuleFileChangePreview};
use crate::{adapters::ToolRegistry, platform::config_writeback::{move_exclusive, STALE_EDIT}};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) struct EntryChange {
    pub listing: RuleFileChangePreview,
    pub destination: Option<PathBuf>,
    pub digest: [u8; 32],
    source: PathBuf,
}

impl EntryChange {
    pub fn prepare(
        registry: &ToolRegistry,
        tool: &str,
        path: &str,
        rename: Option<&str>,
    ) -> Result<Self, String> {
        let source = PathBuf::from(shellexpand::tilde(path).to_string());
        let destination = rename
            .map(|name| files::plan_rule_rename(registry, tool.into(), path.into(), name.into()))
            .transpose()?;
        if let Some(dest) = &destination {
            if preview::identity(dest)? != "missing" {
                return Err(STALE_EDIT.into());
            }
        }
        preview::identity(&source)?;
        let listing = files::plan_rule_delete(registry, tool.into(), path.into())?;
        let mut result = Self {
            listing,
            destination,
            source,
            digest: [0; 32],
        };
        result.digest = result.fingerprint(&result.source)?;
        Ok(result)
    }

    fn fingerprint(&self, root: &Path) -> Result<[u8; 32], String> {
        let mut hash = Sha256::new();
        for entry in &self.listing.deletes {
            let suffix = Path::new(entry)
                .strip_prefix(&self.source)
                .map_err(|_| STALE_EDIT)?;
            let path = if suffix.as_os_str().is_empty() {
                root.to_path_buf()
            } else {
                root.join(suffix)
            };
            let id = preview::identity(&path)?;
            if id == "missing" {
                return Err(STALE_EDIT.into());
            }
            hash.update(Sha256::digest(suffix.as_os_str().as_encoded_bytes()));
            hash.update(Sha256::digest(id));
            if path.is_file() {
                let mut file = fs::File::open(&path).map_err(|_| STALE_EDIT)?;
                let mut digest = Sha256::new();
                std::io::copy(&mut file, &mut digest).map_err(|_| STALE_EDIT)?;
                hash.update(digest.finalize());
            }
        }
        Ok(hash.finalize().into())
    }

    pub fn apply(&self, tool: &str) -> Result<PathBuf, String> {
        let dest = match &self.destination {
            Some(path) => path.clone(),
            None => {
                let dir = preview::backup_dir(tool);
                if dir.starts_with(&self.source)
                    || !crate::platform::config_writeback::Snapshot::is_direct(&dir)
                {
                    return Err("unsafe_rule_path".into());
                }
                fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let name = self.source.file_name().ok_or(STALE_EDIT)?;
                let container = tempfile::Builder::new()
                    .prefix("deleted-")
                    .tempdir_in(&dir)
                    .map_err(|e| e.to_string())?;
                container.keep().join(name)
            }
        };
        if preview::identity(&dest)? != "missing" || self.fingerprint(&self.source)? != self.digest
        {
            return Err(STALE_EDIT.into());
        }
        move_exclusive(&self.source, &dest)?;
        // A non-cooperating writer may have raced the last check. Restore without
        // replacing a new entry, or report exactly where the retained data lives.
        if self.fingerprint(&dest).ok() != Some(self.digest) {
            move_exclusive(&dest, &self.source)
                .map_err(|_| format!("Rule entry changed. Retained at {}", dest.display()))?;
            return Err(STALE_EDIT.into());
        }
        Ok(dest)
    }
}
