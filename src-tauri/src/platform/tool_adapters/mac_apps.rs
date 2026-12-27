// Purpose: Read a fresh snapshot of top-level macOS app identities.

use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct MacAppInventory {
    bundle_versions: HashMap<String, Vec<Option<u64>>>,
}

impl MacAppInventory {
    pub(crate) fn standard_directories(home: &Path) -> [PathBuf; 2] {
        [PathBuf::from("/Applications"), home.join("Applications")]
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn scan(directories: &[PathBuf]) -> Self {
        let mut inventory = Self::default();
        let entries = directories
            .iter()
            .filter_map(|directory| fs::read_dir(directory).ok())
            .flat_map(|entries| entries.flatten());
        for entry in entries {
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
            {
                continue;
            }
            let Some((id, major)) = app_identity(&path.join("Contents/Info.plist")) else {
                continue;
            };
            inventory
                .bundle_versions
                .entry(id)
                .or_default()
                .push(major);
        }
        inventory
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn scan(_: &[PathBuf]) -> Self {
        Self::default()
    }

    pub(crate) fn matches(&self, bundle_id: &str, major: Option<u64>) -> bool {
        self.bundle_versions
            .get(bundle_id)
            .is_some_and(|versions| major.is_none_or(|expected| versions.contains(&Some(expected))))
    }
}

#[cfg(target_os = "macos")]
type AppIdentity = Option<(String, Option<u64>)>;

/// One action may ask for the installed apps dozens of times, and parsing every Info.plist again
/// took most of that time. The file is still checked on each call, so changes show up at once.
#[cfg(target_os = "macos")]
fn app_identity(plist: &Path) -> AppIdentity {
    use std::os::unix::fs::MetadataExt;
    use std::sync::{LazyLock, Mutex, PoisonError};
    type Stamp = (u64, u64, u64, i64, i64);
    static PARSED: LazyLock<Mutex<HashMap<PathBuf, (Stamp, AppIdentity)>>> =
        LazyLock::new(Mutex::default);

    let meta = fs::metadata(plist).ok()?;
    let stamp = (meta.dev(), meta.ino(), meta.size(), meta.ctime(), meta.ctime_nsec());
    let parsed = || PARSED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, identity)) = parsed().get(plist).filter(|(seen, _)| *seen == stamp) {
        return identity.clone();
    }
    let identity = read_identity(plist);
    parsed().insert(plist.to_path_buf(), (stamp, identity.clone()));
    identity
}

#[cfg(target_os = "macos")]
fn read_identity(plist: &Path) -> AppIdentity {
    #[cfg(test)]
    PLIST_READS.with(|reads| reads.set(reads.get() + 1));
    let info = plist::Value::from_file(plist).ok()?.into_dictionary()?;
    let text = |key| info.get(key).and_then(plist::Value::as_string);
    let major = text("CFBundleShortVersionString").and_then(release_major);
    Some((text("CFBundleIdentifier")?.to_owned(), major))
}

#[cfg(test)]
thread_local! {
    static PLIST_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(target_os = "macos")]
fn release_major(version: &str) -> Option<u64> {
    let mut parts = version.split('.');
    let [major, minor, patch] = [parts.next()?, parts.next()?, parts.next()?];
    if parts.next().is_some()
        || [major, minor, patch]
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    major.parse().ok()
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn unchanged_apps_are_parsed_once_and_changes_show_at_once() {
        let tmp = tempfile::tempdir().unwrap();
        let install = |name: &str, id: &str, version: &str| {
            let dir = tmp.path().join(name).join("Contents");
            fs::create_dir_all(&dir).unwrap();
            let info = plist::Dictionary::from_iter([
                ("CFBundleIdentifier", id),
                ("CFBundleShortVersionString", version),
            ]);
            // Updates replace the bundle, so write a new file instead of changing the old one.
            plist::Value::Dictionary(info).to_file_xml(dir.join("new")).unwrap();
            fs::rename(dir.join("new"), dir.join("Info.plist")).unwrap();
        };
        let scan = || {
            let before = PLIST_READS.with(|reads| reads.get());
            let apps = MacAppInventory::scan(&[tmp.path().to_path_buf()]);
            (apps, PLIST_READS.with(|reads| reads.get()) - before)
        };
        install("One.app", "test.one", "1.0.0");
        install("Two.app", "test.two", "1.0.0");
        assert_eq!(scan().1, 2);
        let (apps, reads) = scan();
        assert!(reads == 0 && apps.matches("test.one", Some(1)) && apps.matches("test.two", None));

        install("One.app", "test.one", "2.0.0");
        install("Three.app", "test.three", "1.0.0");
        fs::remove_dir_all(tmp.path().join("Two.app")).unwrap();
        let (apps, reads) = scan();
        assert_eq!(reads, 2);
        assert!(apps.matches("test.one", Some(2)) && !apps.matches("test.one", Some(1)));
        assert!(apps.matches("test.three", None) && !apps.matches("test.two", None));
    }
}
