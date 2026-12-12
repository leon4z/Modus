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
            let Ok(plist::Value::Dictionary(info)) =
                plist::Value::from_file(path.join("Contents/Info.plist"))
            else {
                continue;
            };
            let Some(id) = info
                .get("CFBundleIdentifier")
                .and_then(plist::Value::as_string)
            else {
                continue;
            };
            let major = info
                .get("CFBundleShortVersionString")
                .and_then(plist::Value::as_string)
                .and_then(release_major);
            inventory
                .bundle_versions
                .entry(id.to_owned())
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
