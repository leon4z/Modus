// Purpose: Notice an app from before the command line that is still open after an update.
// It does not take the turns in `lock.rs`, so it could overwrite what the command line changes.

use super::env;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One file for each open app that takes turns, for both editions, like the lock itself.
fn folder() -> PathBuf {
    env::home_dir().join("Library/Caches/com.leon4z.modus.open")
}

/// The app calls this when it starts.
pub(crate) fn announce() {
    if env::is_development_sandbox() {
        return;
    }
    let folder = folder();
    let _ = std::fs::create_dir_all(&folder);
    let _ = std::fs::write(folder.join(std::process::id().to_string()), "");
    std::thread::spawn(move || {
        let Some(open) = open_apps() else { return };
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let id = entry.file_name().to_str().and_then(|name| name.parse().ok());
            if id.is_some_and(|id: u32| !open.contains(&id) && id != std::process::id()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    });
}

pub(crate) fn older_app() -> bool {
    if env::is_development_sandbox() {
        return false;
    }
    let folder = folder();
    open_apps().is_some_and(|open| open.iter().any(|id| !folder.join(id.to_string()).exists()))
}

fn open_apps() -> Option<HashSet<u32>> {
    let list = Command::new("/bin/ps").args(["-xo", "pid=,command="]).output().ok()?;
    Some(apps_in(&String::from_utf8_lossy(&list.stdout), Path::is_file))
}

/// Commands run the same program, but through a link or with `cli` behind it. A shell can name the
/// program too, but what it was started with is no file.
fn apps_in(list: &str, is_file: impl Fn(&Path) -> bool) -> HashSet<u32> {
    const PROGRAMS: [&str; 2] = ["/Modus.app/Contents/MacOS/Modus", "/Modus Preview.app/Contents/MacOS/Modus"];
    let app = |line: &str| {
        let (id, command) = line.trim_start().split_once(' ')?;
        let end = PROGRAMS.iter().find_map(|program| Some(command.find(program)? + program.len()))?;
        let (program, rest) = command.split_at(end);
        let app = (rest.is_empty() || rest.starts_with(' ')) && rest.split_whitespace().next() != Some("cli");
        (app && is_file(Path::new(program))).then(|| id.parse().ok())?
    };
    list.lines().filter_map(app).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_open_windows_count_as_the_app() {
        let list = "  12 /Applications/Modus.app/Contents/MacOS/Modus\n\
             340 /Volumes/a b/Modus Preview.app/Contents/MacOS/Modus -psn_0_1\n\
              13 modus skill list\n\
              14 /Applications/Modus.app/Contents/MacOS/Modus cli status\n\
              15 /bin/zsh -c open /Applications/Modus.app/Contents/MacOS/Modus\n\
              16 /Applications/Other.app/Contents/MacOS/Other\n";
        let found = apps_in(list, |path| !path.starts_with("/bin/zsh -c open "));
        assert_eq!(found, HashSet::from([12, 340]));
    }
}
