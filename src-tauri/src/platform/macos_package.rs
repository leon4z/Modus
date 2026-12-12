//! Inspect the signed bytes that will be installed, and reuse the same checks when staging a release.
use super::env::RuntimeShape;
use flate2::read::GzDecoder;
use std::collections::HashSet;
use std::ffi::CString;
use std::io::{Cursor, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy)]
pub struct Package<'a> {
    pub edition: RuntimeShape,
    pub version: &'a str,
    pub arch: &'a str,
}

impl Package<'_> {
    fn bundle(self) -> String {
        format!("{}.app", self.edition.macos_name())
    }

    fn check_info(self, bytes: &[u8]) -> Result<String, String> {
        let info =
            plist::Value::from_reader(Cursor::new(bytes)).map_err(|_| "Invalid Info.plist")?;
        let info = info.as_dictionary().ok_or("Missing app metadata")?;
        let field = |name| info.get(name).and_then(plist::Value::as_string);
        if self.edition == RuntimeShape::DevelopmentSandbox
            || field("CFBundleIdentifier") != Some(self.edition.internal_identifier())
            || field("CFBundleName") != Some(self.edition.macos_name())
            || field("CFBundleDisplayName") != Some(self.edition.macos_name())
            || field("CFBundleShortVersionString") != Some(self.version)
            || field("CFBundleExecutable") != Some("Modus")
        {
            return Err("Application identity or version mismatch".into());
        }
        let icon = field("CFBundleIconFile").ok_or("Missing application icon")?;
        let expected_icon = match self.edition {
            RuntimeShape::Release => "icon.icns",
            RuntimeShape::PreRelease => "preview.icns",
            RuntimeShape::DevelopmentSandbox => {
                return Err("Development builds cannot be installed".into())
            }
        };
        if icon != expected_icon {
            return Err("Invalid application icon".into());
        }
        Ok(icon.to_owned())
    }

    pub fn check_destination(self, executable: &Path) -> Result<(), String> {
        let root = executable
            .ancestors()
            .nth(3)
            .ok_or("Invalid installation directory")?;
        if root.file_name() != Some(self.bundle().as_ref())
            || root.join("Contents/MacOS/Modus") != executable
            || !executable.is_file()
            || [
                root,
                &root.join("Contents"),
                &root.join("Contents/MacOS"),
                executable,
                &root.join("Contents/Info.plist"),
            ]
            .iter()
            .any(|part| part.is_symlink())
        {
            return Err("Open the installed edition from its own application bundle".into());
        }
        let info = std::fs::read(root.join("Contents/Info.plist"))
            .map_err(|_| "Cannot verify current application")?;
        self.check_info(&info)?;
        Ok(())
    }

    /// Prepare a complete sibling on the destination volume. There is no interval
    /// where a failed or interrupted move leaves the user without an application.
    pub fn install(self, bytes: &[u8], executable: &Path, previous: &str) -> Result<(), String> {
        let current = Package {
            version: previous,
            ..self
        };
        current
            .check_destination(executable)
            .map_err(|_| "destination")?;
        self.inspect(bytes, None).map_err(|_| "package")?;
        let root = executable.ancestors().nth(3).ok_or("destination")?;
        let work = tempfile::Builder::new()
            .prefix(".modus-update-")
            .tempdir_in(root.parent().ok_or("destination")?)
            .map_err(|_| "install")?;
        let mut archive = tar::Archive::new(GzDecoder::new(bytes));
        archive.unpack(work.path()).map_err(|_| "install")?;
        let next = work.path().join(self.bundle());
        self.check_destination(&next.join("Contents/MacOS/Modus"))
            .map_err(|_| "package")?;
        if !std::process::Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&next)
            .output()
            .is_ok_and(|result| result.status.success())
        {
            return Err("package".into());
        }
        current
            .check_destination(executable)
            .map_err(|_| "destination")?;
        exchange_bundles(&next, root).map_err(|_| "install".to_string())
    }

    pub fn inspect(self, bytes: &[u8], installer: Option<(&Path, &[u8])>) -> Result<(), String> {
        let mut tar = tar::Archive::new(GzDecoder::new(bytes));
        let root = self.bundle();
        let mut seen = HashSet::new();
        let mut icon_name = None;
        let mut icons = HashSet::new();
        let mut binary = false;
        for entry in tar.entries().map_err(|_| "Invalid update archive")? {
            let mut entry = entry.map_err(|_| "Unreadable update archive")?;
            let path = entry
                .path()
                .map_err(|_| "Invalid archive path")?
                .into_owned();
            if path
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
                || !seen.insert(path.clone())
            {
                return Err("Invalid or repeated application entry".into());
            }
            let relative = path
                .strip_prefix(&root)
                .map_err(|_| "Wrong application directory")?;
            let kind = entry.header().entry_type();
            if kind.is_dir() {
                continue;
            }
            if !kind.is_file() || !relative.starts_with("Contents") {
                return Err("Unexpected application entry".into());
            }
            let mut file = Vec::new();
            entry
                .read_to_end(&mut file)
                .map_err(|_| "Incomplete update entry")?;
            if let Some((app, _)) = installer {
                if std::fs::read(app.join(relative)).map_err(|_| "Missing installer file")? != file
                {
                    return Err("Installer differs from signed archive".into());
                }
            }
            if relative == Path::new("Contents/Info.plist") {
                icon_name = Some(self.check_info(&file)?);
            } else if relative == Path::new("Contents/MacOS/Modus") {
                if entry.header().mode().unwrap_or_default() & 0o111 == 0
                    || !matches_arch(&file, self.arch)
                {
                    return Err("Wrong application executable or architecture".into());
                }
                binary = true;
            } else if file.starts_with(b"icns") {
                icons.insert(relative.to_owned());
            }
        }
        // Reading the gzip trailer also catches truncation after the last tar entry.
        let mut decoder = tar.into_inner();
        std::io::copy(&mut decoder, &mut std::io::sink()).map_err(|_| "Corrupt update archive")?;
        let icon = PathBuf::from("Contents/Resources").join(icon_name.ok_or("Missing Info.plist")?);
        if !binary || !icons.contains(&icon) {
            return Err("Missing executable or icon".into());
        }
        if let Some((app, original)) = installer {
            if original != std::fs::read(app.join(icon)).map_err(|_| "Missing installer icon")? {
                return Err("Wrong edition icon".into());
            }
        }
        Ok(())
    }
}

fn exchange_bundles(staged: &Path, installed: &Path) -> std::io::Result<()> {
    let staged = CString::new(staged.as_os_str().as_bytes())?;
    let installed = CString::new(installed.as_os_str().as_bytes())?;
    // SAFETY: both paths are NUL-terminated and remain alive for this synchronous syscall.
    if unsafe { libc::renamex_np(staged.as_ptr(), installed.as_ptr(), libc::RENAME_SWAP) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

// Both macOS manifests target a single 64-bit Mach-O architecture.
fn matches_arch(bytes: &[u8], arch: &str) -> bool {
    let cpu: u32 = match arch {
        "aarch64" => 0x0100_000c,
        "x86_64" => 0x0100_0007,
        _ => return false,
    };
    bytes.len() >= 32
        && bytes.starts_with(&0xfeed_facfu32.to_le_bytes())
        && bytes[4..8] == cpu.to_le_bytes()
        && bytes[12..16] == 2u32.to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swap_is_all_or_nothing_and_never_replaces_the_peer() {
        let dir = tempfile::tempdir().unwrap();
        let (next, installed, peer) = (
            dir.path().join("next"),
            dir.path().join("Modus Preview.app"),
            dir.path().join("Modus.app"),
        );
        for file in [&installed, &peer] {
            std::fs::create_dir(file).unwrap();
        }
        std::fs::write(installed.join("old"), "available").unwrap();
        assert!(exchange_bundles(&next, &installed).is_err());
        assert!(installed.join("old").exists());
        std::fs::create_dir(&next).unwrap();
        std::fs::write(next.join("new"), "available").unwrap();
        exchange_bundles(&next, &installed).unwrap();
        assert!(installed.join("new").exists() && next.join("old").exists());
        assert!(peer.read_dir().unwrap().next().is_none());
    }

    #[test]
    fn only_expected_macho_executables_match() {
        let mut header = [0u8; 32];
        header[0..4].copy_from_slice(&0xfeed_facfu32.to_le_bytes());
        header[4..8].copy_from_slice(&0x0100_000cu32.to_le_bytes());
        header[12] = 2;
        assert!(matches_arch(&header, "aarch64"));
        assert!(!matches_arch(&header, "x86_64"));
        assert!(!matches_arch(&header[..16], "aarch64"));
        header[12] = 6;
        assert!(!matches_arch(&header, "aarch64"));
    }

    #[test]
    fn a_valid_preview_identity_cannot_replace_release() {
        let preview = Package {
            edition: RuntimeShape::PreRelease,
            version: "1.2.0-test.1",
            arch: "aarch64",
        };
        let mut info = plist::Dictionary::new();
        for (k, v) in [
            ("CFBundleIdentifier", preview.edition.internal_identifier()),
            ("CFBundleName", "Modus Preview"),
            ("CFBundleDisplayName", "Modus Preview"),
            ("CFBundleExecutable", "Modus"),
            ("CFBundleShortVersionString", preview.version),
            ("CFBundleIconFile", "preview.icns"),
        ] {
            info.insert(k.into(), v.into());
        }
        let mut data = Vec::new();
        plist::Value::Dictionary(info)
            .to_writer_binary(&mut data)
            .unwrap();
        assert!(preview.check_info(&data).is_ok());
        assert!(Package {
            edition: RuntimeShape::Release,
            ..preview
        }
        .check_info(&data)
        .is_err());
        assert!(Package {
            version: "1.3.0-test.1",
            ..preview
        }
        .check_info(&data)
        .is_err());
        assert!(preview.inspect(b"not an archive", None).is_err());
        assert!(preview
            .check_destination(Path::new("/tmp/Modus.app/Contents/MacOS/Modus"))
            .is_err());
    }
}
