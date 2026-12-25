//! Keeps downloaded repositories on disk, so opening one again does not wait for the network.
use super::link::Link;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const LARGEST_TOTAL: u64 = 200 * 1024 * 1024;

pub struct Cache {
    dir: PathBuf,
    most: u64,
}

/// What GitHub needs to say whether a copy is still current.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    etag: String,
    /// Two archives must never be mixed up, so the mark names the bytes it belongs to.
    digest: String,
}

pub struct Kept {
    pub bytes: Vec<u8>,
    pub etag: String,
}

fn hex(data: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(data)
        .iter()
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            most: LARGEST_TOTAL,
        }
    }

    /// Names on GitHub ignore case, branches do not.
    fn path(&self, link: &Link, branch: &str) -> PathBuf {
        let name = format!("{}/{}", link.owner, link.repo).to_lowercase();
        self.dir.join(hex(format!("{name}\0{branch}").as_bytes()))
    }

    pub fn read(&self, link: &Link, branch: &str) -> Option<Kept> {
        let path = self.path(link, branch);
        let mark: Mark =
            serde_json::from_slice(&fs::read(path.with_extension("json")).ok()?).ok()?;
        let archive = path.with_extension("tar.gz");
        let bytes = fs::read(&archive).ok()?;
        if hex(&bytes) != mark.digest {
            return None;
        }
        // The least recently opened copies go first when space runs out.
        if let Ok(file) = File::options().append(true).open(&archive) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(Kept {
            bytes,
            etag: mark.etag,
        })
    }

    /// Without a copy the repository is downloaded again next time, which is fine.
    /// `false` means an older copy is still there and would pass for this one.
    pub fn write(&self, link: &Link, branch: &str, bytes: &[u8], etag: &str) -> bool {
        let path = self.path(link, branch);
        let mark = Mark {
            etag: etag.into(),
            digest: hex(bytes),
        };
        let Ok(mark) = serde_json::to_vec(&mark) else {
            return false;
        };
        let written = fs::create_dir_all(&self.dir)
            .and_then(|()| replace(&self.dir, &path.with_extension("tar.gz"), bytes))
            .and_then(|()| replace(&self.dir, &path.with_extension("json"), &mark));
        if written.is_err() {
            self.remove(link, branch);
        }
        self.trim();
        written.is_ok() || self.read(link, branch).is_none()
    }

    pub fn remove(&self, link: &Link, branch: &str) {
        let path = self.path(link, branch);
        let _ = fs::remove_file(path.with_extension("json"));
        let _ = fs::remove_file(path.with_extension("tar.gz"));
    }

    fn trim(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut archives: Vec<_> = entries
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|end| end == "gz"))
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some((meta.modified().ok()?, meta.len(), entry.path()))
            })
            .collect();
        archives.sort_by(|a, b| b.0.cmp(&a.0));
        let mut total = 0;
        for (_, size, path) in archives {
            total += size;
            if total > self.most {
                let _ = fs::remove_file(path.with_extension("").with_extension("json"));
                let _ = fs::remove_file(path);
            }
        }
    }
}

/// Readers see the old file or the new one, never half of one.
fn replace(dir: &Path, path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(data)?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::link::parse;
    use super::*;

    #[test]
    fn a_copy_is_found_by_repository_and_branch() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let link = parse("Me/Skills").unwrap();
        assert!(cache.read(&link, "HEAD").is_none());
        cache.write(&link, "HEAD", b"one", "\"1\"");
        cache.write(&link, "dev", b"two", "\"2\"");
        let same = cache.read(&parse("me/skills").unwrap(), "HEAD").unwrap();
        assert_eq!(
            (same.bytes.as_slice(), same.etag.as_str()),
            (&b"one"[..], "\"1\"")
        );
        assert_eq!(cache.read(&link, "dev").unwrap().bytes, b"two");
        assert!(cache.read(&link, "Dev").is_none());
        cache.remove(&link, "HEAD");
        assert!(cache.read(&link, "HEAD").is_none());
    }

    #[test]
    fn an_older_copy_that_cannot_be_replaced_is_reported() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().into());
        let link = parse("a/b").unwrap();
        assert!(cache.write(&link, "HEAD", b"one", "1"));
        let lock = |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode));
        lock(0o500).unwrap();
        let (old, new) = (
            cache.write(&link, "HEAD", b"two", "2"),
            cache.write(&link, "dev", b"two", "2"),
        );
        lock(0o700).unwrap();
        assert_eq!((old, new), (false, true));
    }

    #[test]
    fn a_damaged_copy_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().into());
        let link = parse("a/b").unwrap();
        cache.write(&link, "HEAD", b"one", "x");
        fs::write(cache.path(&link, "HEAD").with_extension("tar.gz"), b"on").unwrap();
        assert!(cache.read(&link, "HEAD").is_none());
    }

    #[test]
    fn the_least_recently_opened_copy_goes_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut cache = Cache::new(dir.path().into());
        cache.most = 8;
        let links = ["a/1", "a/2", "a/3"].map(|text| parse(text).unwrap());
        for (age, link) in [(30, &links[0]), (60, &links[1])] {
            cache.write(link, "HEAD", b"1234", "x");
            let archive = cache.path(link, "HEAD").with_extension("tar.gz");
            let file = File::options().append(true).open(archive).unwrap();
            file.set_modified(SystemTime::now() - std::time::Duration::from_secs(age))
                .unwrap();
        }
        cache.write(&links[2], "HEAD", b"1234", "x");
        let kept = links.map(|link| cache.read(&link, "HEAD").is_some());
        assert_eq!(kept, [true, false, true]);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
    }
}
