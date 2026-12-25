// Purpose: Find command-line programs the way the user's terminal does.
// Apps opened from the Dock get a PATH without Homebrew, Node.js version managers and the like.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SHELL_LIMIT: Duration = Duration::from_secs(6);
const MARK: &str = "__MODUS_PATH__";

/// Folders whose contents stay in place when a program is updated.
fn stable_folders() -> Vec<PathBuf> {
    let home = super::env::home_dir();
    [".local/bin", ".volta/bin", ".bun/bin", ".cargo/bin"]
        .iter()
        .map(|folder| home.join(folder))
        .chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from))
        .collect()
}

fn runs(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// A plain name only. Anything with a folder in it is not looked up.
fn named(name: &str) -> bool {
    !name.is_empty() && !name.contains('/')
}

pub fn stable(name: &str) -> Option<PathBuf> {
    let mut folders = stable_folders().into_iter();
    folders.find_map(|folder| Some(folder.join(name)).filter(|path| named(name) && runs(path)))
}

/// What the user's shell uses, asked once. Start-up files can hang, so there is a limit.
pub fn search_path() -> OsString {
    static KNOWN: Mutex<Option<OsString>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap();
    if let Some(path) = &*known {
        return path.clone();
    }
    let shell = shell_path();
    let own = std::env::var_os("PATH").unwrap_or_default();
    let folders = shell
        .iter()
        .flat_map(|path| std::env::split_paths(path))
        .chain(stable_folders())
        .chain(std::env::split_paths(&own))
        .chain(["/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(PathBuf::from));
    let mut seen = std::collections::HashSet::new();
    let folders: Vec<PathBuf> = folders
        .filter(|folder| folder.is_absolute() && seen.insert(folder.clone()))
        .collect();
    let path = std::env::join_paths(folders).unwrap_or(own);
    // Asked again next time when the shell did not answer.
    if shell.is_some() {
        *known = Some(path.clone());
    }
    path
}

fn shell_path() -> Option<OsString> {
    let shell = std::env::var("SHELL").ok();
    let shell = shell.filter(|shell| ["zsh", "bash"].iter().any(|name| shell.ends_with(name)));
    let mut child = Command::new(shell.as_deref().unwrap_or("/bin/zsh"))
        .args(["-ilc", &format!("printf '{MARK}%s{MARK}' \"$PATH\"")])
        .current_dir(super::env::home_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut output = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        // Programs started in the background can keep the pipe open, so stop at the mark.
        let mut part = [0; 4096];
        while let Ok(read @ 1..) = output.read(&mut part) {
            text.extend_from_slice(&part[..read]);
            if String::from_utf8_lossy(&text).matches(MARK).count() >= 2 {
                break;
            }
        }
        String::from_utf8_lossy(&text).to_string()
    });
    let started = Instant::now();
    while !reader.is_finished() && started.elapsed() < SHELL_LIMIT {
        std::thread::sleep(Duration::from_millis(20));
    }
    let finished = reader.is_finished();
    let _ = child.kill();
    let _ = child.wait();
    let text = finished.then(|| reader.join().ok())??;
    let path = text.split(MARK).nth(1)?;
    (!path.is_empty()).then(|| path.into())
}

pub fn find(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&search_path())
        .map(|folder| folder.join(name))
        .find(|path| named(name) && runs(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_plain_names_and_never_a_path() {
        assert_eq!(find("sh"), Some(PathBuf::from("/bin/sh")));
        assert_eq!(find("../bin/sh"), None);
        assert_eq!(find("modus-no-such-program"), None);
        assert_eq!(stable("/bin/sh"), None);
    }
}
