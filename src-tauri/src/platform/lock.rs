// Purpose: Let the app, the command line and Modus Preview take turns when they change the same things.

use super::env;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const LONGEST_WAIT: Duration = Duration::from_secs(5);
/// Someone else is changing the same things and did not finish in time.
pub(crate) const BUSY: &str = "busy";

/// Held until dropped. The system releases it when a program ends, so nothing stays locked after a crash.
#[must_use]
pub(crate) struct Turn(#[allow(dead_code)] File);

fn wait_for(path: &Path, longest: Duration) -> Result<Turn, String> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Turn(file)),
            Err(TryLockError::WouldBlock) if start.elapsed() < longest => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(TryLockError::WouldBlock) => return Err(BUSY.into()),
            Err(TryLockError::Error(error)) => return Err(error.to_string()),
        }
    }
}

/// For the settings of one edition. Take it last, and only around reading and saving them.
pub(super) fn settings(config: &Path) -> Result<Turn, String> {
    wait_for(&config.with_extension("lock"), LONGEST_WAIT)
}

fn files_path() -> PathBuf {
    if env::is_development_sandbox() {
        return env::data_dir().join("files.lock");
    }
    // Both editions change the same tool files, so the lock cannot be in the data folder of either.
    env::home_dir().join("Library/Caches/com.leon4z.modus.files.lock")
}

/// For moving, deleting or replacing files of tools. Take it before looking at them, so what was
/// checked is still true when it changes. Never hold it while downloading or running a command.
pub(crate) fn files() -> Result<Turn, String> {
    wait_for(&files_path(), LONGEST_WAIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/files.lock");
        let first = wait_for(&path, Duration::ZERO).unwrap();
        assert_eq!(wait_for(&path, Duration::from_millis(30)).err().unwrap(), BUSY);
        drop(first);
        assert!(wait_for(&path, Duration::ZERO).is_ok());
    }
}
