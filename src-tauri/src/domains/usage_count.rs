// Purpose: Tell the Modus website once a day that a copy is in use. Only the version is sent.
//
// This stays apart from update checks, so a problem with the website cannot affect updates.

use crate::platform::config::{self, StoredConfig};
use crate::platform::env::{self, RuntimeUpdateChannel};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const COUNT_URL: &str = "https://modus.byleon.app/api/count";
const TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);
/// The day of the last count. Not in config.json: rule actions save a whole config they read earlier.
const DAY_FILE: &str = "usage-count-day";

static LAST_TRY: Mutex<Option<Instant>> = Mutex::new(None);

#[tauri::command]
pub async fn send_usage_count(app: tauri::AppHandle) {
    if env::runtime_shape().update_channel() == RuntimeUpdateChannel::Disabled
        || !allowed(&config::stored_config())
    {
        return;
    }
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let day_file = env::data_dir().join(DAY_FILE);
    if sent_on(&day_file, &today) || !start_try(&LAST_TRY, Instant::now()) {
        return;
    }
    send(
        COUNT_URL,
        &app.package_info().version.to_string(),
        &day_file,
        &today,
    )
    .await;
}

/// A config that cannot be read may be one where the user turned this off.
fn allowed(stored: &StoredConfig) -> bool {
    matches!(stored, StoredConfig::Valid(config) if config.initialized && config.usage_count_enabled)
}

fn sent_on(day_file: &Path, today: &str) -> bool {
    std::fs::read_to_string(day_file).is_ok_and(|day| day.trim() == today)
}

/// Opening and focusing the window can ask at the same moment, and a failed count waits before the next.
fn start_try(last: &Mutex<Option<Instant>>, now: Instant) -> bool {
    let Ok(mut last) = last.lock() else {
        return false;
    };
    if last.is_some_and(|at| now.saturating_duration_since(at) < RETRY_AFTER) {
        return false;
    }
    *last = Some(now);
    true
}

async fn send(url: &str, version: &str, day_file: &Path, today: &str) {
    let Ok(client) = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return;
    };
    // If the day cannot be saved, every later try would count this copy again.
    if std::fs::write(day_file, "").is_err() {
        return;
    }
    let answer = client
        .post(url)
        .json(&serde_json::json!({ "version": version }))
        .send()
        .await;
    if answer.is_ok_and(|answer| answer.status().is_success()) {
        let _ = std::fs::write(day_file, today);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn serve(status: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/count", server.local_addr().unwrap());
        let request = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut request = String::new();
            let mut part = [0; 1024];
            while !request.ends_with('}') {
                let read = stream.read(&mut part).unwrap();
                assert!(read > 0, "request ended early: {request}");
                request.push_str(std::str::from_utf8(&part[..read]).unwrap());
            }
            write!(stream, "HTTP/1.1 {status}\r\ncontent-length: 0\r\n\r\n").unwrap();
            request
        });
        (url, request)
    }

    #[test]
    fn sends_only_the_version_and_remembers_the_day() {
        let dir = tempfile::tempdir().unwrap();
        let day_file = dir.path().join(DAY_FILE);
        let (url, request) = serve("204 No Content");
        tauri::async_runtime::block_on(send(&url, "1.0.21", &day_file, "2026-12-29"));
        let request = request.join().unwrap().to_lowercase();
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        assert_eq!(body, r#"{"version":"1.0.21"}"#);
        let mut names: Vec<_> = head
            .lines()
            .skip(1)
            .filter_map(|line| line.split(':').next())
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["accept", "content-length", "content-type", "host"]);
        assert!(sent_on(&day_file, "2026-12-29"));
        assert!(!sent_on(&day_file, "2026-12-30"));
    }

    #[test]
    fn a_failed_count_is_not_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let day_file = dir.path().join(DAY_FILE);
        let (url, request) = serve("503 Service Unavailable");
        tauri::async_runtime::block_on(send(&url, "1.0.21", &day_file, "2026-12-29"));
        request.join().unwrap();
        assert!(!sent_on(&day_file, "2026-12-29"));
    }

    #[test]
    fn sends_nothing_when_the_day_cannot_be_saved() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let url = format!("http://{}/api/count", server.local_addr().unwrap());
        let missing = Path::new("/nonexistent/usage-count-day");
        tauri::async_runtime::block_on(send(&url, "1.0.21", missing, "2026-12-29"));
        assert!(server.accept().is_err());
    }

    #[test]
    fn tries_at_most_once_an_hour() {
        let last = Mutex::new(None);
        let now = Instant::now();
        assert!(start_try(&last, now));
        assert!(!start_try(
            &last,
            now + RETRY_AFTER - Duration::from_secs(1)
        ));
        assert!(start_try(&last, now + RETRY_AFTER));
    }

    #[test]
    fn needs_a_readable_config_that_allows_it() {
        let config = |initialized, usage_count_enabled| {
            StoredConfig::Valid(Box::new(config::AppConfig {
                initialized,
                usage_count_enabled,
                ..config::default_config()
            }))
        };
        assert!(allowed(&config(true, true)));
        for stored in [
            config(true, false),
            config(false, true),
            StoredConfig::Missing,
            StoredConfig::Damaged(vec![]),
            StoredConfig::Unreadable(String::new()),
        ] {
            assert!(!allowed(&stored));
        }
    }
}
