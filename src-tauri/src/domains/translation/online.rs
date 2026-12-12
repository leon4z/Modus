// Purpose: Coordinate anonymous translations, preserving document order through retries.
mod routing;
mod services;

use crate::platform::config::{FreeService, OnlineStrategy, OnlineTranslation};
use futures_util::{stream::FuturesUnordered, StreamExt};
use reqwest::Client;
pub(super) use routing::ServiceStatus;
use routing::{Failure, Router};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const UNAVAILABLE: &str = "online_unavailable";
const MAX_PARALLEL: usize = 6;
static HEALTH: LazyLock<Mutex<Router>> = LazyLock::new(Mutex::default);
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(MAX_PARALLEL);

pub(super) fn validate(prefs: &OnlineTranslation) -> Result<(), String> {
    if prefs.services.is_empty()
        || prefs.strategy == OnlineStrategy::Unknown
        || prefs.services.len() > FreeService::ALL.len()
        || prefs
            .services
            .iter()
            .enumerate()
            .any(|(i, s)| *s == FreeService::Unknown || prefs.services[..i].contains(s))
    {
        return Err("online_invalid".into());
    }
    Ok(())
}

pub(super) fn statuses(prefs: &OnlineTranslation) -> Result<Vec<ServiceStatus>, String> {
    validate(prefs)?;
    Ok(HEALTH
        .lock()
        .map_err(|_| UNAVAILABLE)?
        .statuses(prefs, Instant::now()))
}

fn client() -> Result<Client, String> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Modus/1.0 (document translation)")
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| UNAVAILABLE.into())
}

pub(super) async fn check(
    prefs: &OnlineTranslation,
    only: Option<FreeService>,
) -> Result<Vec<ServiceStatus>, String> {
    validate(prefs)?;
    if only.is_some_and(|id| !prefs.services.contains(&id)) {
        return Err("online_invalid".into());
    }
    let client = client()?;
    let mut checks = FuturesUnordered::new();
    for row in statuses(prefs)? {
        if !prefs.services.contains(&row.service)
            || only.is_some_and(|id| row.service != id)
            || row.retry_seconds > 0
        {
            continue;
        }
        checks.push(send(
            &client,
            &HEALTH,
            row.service,
            &["Read the guide before you start."],
            "zh-CN",
            true,
            #[cfg(test)]
            None,
        ));
        if checks.len() == 3 {
            checks.next().await;
        }
    }
    while checks.next().await.is_some() {}
    statuses(prefs)
}

async fn send(
    client: &Client,
    health: &Mutex<Router>,
    id: FreeService,
    parts: &[&str],
    target: &str,
    probe: bool,
    #[cfg(test)] test_server: Option<&str>,
) -> Result<Vec<String>, Failure> {
    let _slot = SLOTS.acquire().await.map_err(|_| Failure::Unavailable)?;
    let start = Instant::now();
    // Another document may have hit a limit while this batch waited for a slot.
    if health
        .lock()
        .map_err(|_| Failure::Unavailable)?
        .cooling(id, start)
    {
        return Err(Failure::Unavailable);
    }
    let result = services::send(
        client,
        id,
        parts,
        target,
        #[cfg(test)]
        test_server,
    )
    .await
    .and_then(|rows| {
        if probe && !rows[0].chars().any(|ch| ('一'..='鿿').contains(&ch)) {
            Err(Failure::InvalidResponse)
        } else {
            Ok(rows)
        }
    });
    health.lock().map_err(|_| Failure::Unavailable)?.record(
        id,
        result.as_ref().map(|_| ()).map_err(|e| *e),
        start.elapsed(),
        Instant::now(),
    );
    result
}

pub(super) async fn translate(
    parts: &[&str],
    target: &str,
    prefs: &OnlineTranslation,
) -> Result<Vec<String>, String> {
    validate(prefs)?;
    tokio::time::timeout(
        Duration::from_secs(90),
        run(
            &client()?,
            &HEALTH,
            parts,
            target,
            prefs,
            #[cfg(test)]
            None,
        ),
    )
    .await
    .map_err(|_| UNAVAILABLE)?
}

// Split before dispatch, so a shorter-limit fallback can take over without re-sending completed spans.
fn split_parts<'a>(parts: &[&'a str], limit: usize) -> (Vec<&'a str>, Vec<Range<usize>>) {
    let mut pieces = Vec::new();
    let mut spans = Vec::with_capacity(parts.len());
    for &part in parts {
        let start = pieces.len();
        let mut text = part;
        while text.len() > limit {
            let mut end = limit;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            if let Some((index, ch)) = text[..end]
                .char_indices()
                .rev()
                .find(|(_, ch)| ch.is_whitespace() || "。！？；".contains(*ch))
            {
                if index > limit / 2 {
                    end = index + ch.len_utf8();
                }
            }
            if !text[..end].trim().is_empty() {
                pieces.push(text[..end].trim_end());
            }
            text = text[end..].trim_start();
        }
        if !text.is_empty() {
            pieces.push(text);
        }
        spans.push(start..pieces.len());
    }
    (pieces, spans)
}

async fn run(
    client: &Client,
    health: &Mutex<Router>,
    parts: &[&str],
    target: &str,
    prefs: &OnlineTranslation,
    #[cfg(test)] test_server: Option<&str>,
) -> Result<Vec<String>, String> {
    let limit = prefs
        .services
        .iter()
        .map(|&s| services::limits(s).0)
        .min()
        .ok_or(UNAVAILABLE)?;
    let (pieces, spans) = split_parts(parts, limit);
    let mut output = vec![String::new(); pieces.len()];
    let mut pending = VecDeque::new();
    if !pieces.is_empty() {
        pending.push_back(0..pieces.len());
    }
    let concurrency = if prefs.strategy == OnlineStrategy::Smart {
        MAX_PARALLEL
    } else {
        1
    };
    let mut requests = FuturesUnordered::new();
    let mut busy = Vec::new();
    while !pending.is_empty() || !requests.is_empty() {
        while !pending.is_empty() && requests.len() < concurrency {
            let Some(id) =
                health
                    .lock()
                    .map_err(|_| UNAVAILABLE)?
                    .choose(prefs, &busy, Instant::now())
            else {
                break;
            };
            let range = pending.pop_front().unwrap();
            let (bytes, count) = services::limits(id);
            let mut end = range.start + 1;
            let mut size = pieces[range.start].len();
            while end < range.end
                && end - range.start < count
                && size + 1 + pieces[end].len() <= bytes
            {
                size += 1 + pieces[end].len();
                end += 1;
            }
            if end < range.end {
                pending.push_front(end..range.end);
            }
            let batch = range.start..end;
            let input = &pieces[batch.clone()];
            busy.push(id);
            requests.push(async move {
                let result = send(
                    client,
                    health,
                    id,
                    input,
                    target,
                    false,
                    #[cfg(test)]
                    test_server,
                )
                .await;
                (id, batch, result)
            });
        }
        let Some((id, batch, result)) = requests.next().await else {
            return Err(UNAVAILABLE.into());
        };
        busy.retain(|&s| s != id);
        match result {
            Ok(rows) => {
                for (index, row) in batch.zip(rows) {
                    output[index] = row;
                }
            }
            // Only the failed range is retried. The failed service is already cooling down.
            Err(_) => pending.push_front(batch),
        }
    }
    let separator = if target == "en" { " " } else { "" };
    Ok(spans
        .into_iter()
        .map(|span| output[span].join(separator))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use FreeService::*;

    #[test]
    fn invalid_choices_are_rejected_before_network_access() {
        for services in [vec![], vec![Google, Google], vec![Unknown]] {
            assert!(validate(&OnlineTranslation {
                services,
                ..Default::default()
            })
            .is_err());
        }
        let invalid: OnlineTranslation =
            serde_json::from_str(r#"{"strategy":"smart","services":["unrecognized"]}"#).unwrap();
        assert!(validate(&invalid).is_err());
    }

    #[test]
    fn splits_at_utf8_boundaries_and_keeps_span_order() {
        let text = "你好".repeat(200);
        let (parts, spans) = split_parts(&[&text, "Hello"], 479);
        assert!(parts.iter().all(|p| p.len() <= 479));
        assert_eq!(parts[spans[0].clone()].join(""), text);
        assert_eq!(parts[spans[1].clone()], ["Hello"]);
    }

    #[test]
    fn disabled_checks_and_exhausted_pools_make_no_requests() {
        tauri::async_runtime::block_on(async {
            let prefs = OnlineTranslation::previous();
            assert_eq!(
                check(&prefs, Some(Lara)).await.unwrap_err(),
                "online_invalid"
            );
            let health = Mutex::new(Router::default());
            for &id in &prefs.services {
                health.lock().unwrap().record(
                    id,
                    Err(Failure::RateLimited(300)),
                    Duration::ZERO,
                    Instant::now(),
                );
            }
            // An invalid test URL would panic if a request were attempted.
            let result = run(
                &client().unwrap(),
                &health,
                &["Hello"],
                "zh-CN",
                &prefs,
                Some("invalid"),
            )
            .await;
            assert_eq!(result.unwrap_err(), UNAVAILABLE);
        });
    }

    #[test]
    fn parallel_batches_preserve_original_order_even_if_the_last_batch_replies_first() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            // Neither batch can finish until both have been dispatched.
            let mut connections = Vec::new();
            for _ in 0..2 {
                let (mut stream, _) = server.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..n]);
                let memory = request.contains("/MyMemory");
                assert!(memory || request.contains("/Microsoft"));
                connections.push((memory, stream));
            }
            connections.sort_by_key(|(memory, _)| *memory);
            assert!(!connections[0].0 && connections[1].0);
            for (memory, mut stream) in connections {
                let json = if memory {
                    r#"{"responseStatus":200,"responseData":{"translatedText":"第一"}}"#
                } else {
                    r#"[{"translations":[{"text":"第二"}]},{"translations":[{"text":"第三"}]}]"#
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{json}",
                    json.len()
                )
                .unwrap();
            }
        });
        let result = tauri::async_runtime::block_on(async {
            let client = Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(3))
                .build()
                .unwrap();
            let prefs = OnlineTranslation {
                strategy: OnlineStrategy::Smart,
                services: vec![MyMemory, Microsoft],
            };
            run(
                &client,
                &Mutex::default(),
                &["First", "Second", "Third"],
                "zh-CN",
                &prefs,
                Some(&base),
            )
            .await
        });
        assert_eq!(result.unwrap(), ["第一", "第二", "第三"]);
        handle.join().unwrap();
    }

    #[test]
    fn rate_limit_retries_without_auth() {
        assert_fallback("429 Too Many Requests", "{}");
    }

    #[test]
    fn merged_lines_immediately_switch_to_fallback() {
        assert_fallback("200 OK", r#"[[["合并成一行"]]]"#);
    }

    fn assert_fallback(primary_status: &'static str, primary_json: &'static str) {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            for (path, status, json) in [
                ("/Google", primary_status, primary_json),
                (
                    "/MyMemory",
                    "200 OK",
                    r#"{"responseStatus":200,"responseData":{"translatedText":"你好"}}"#,
                ),
                (
                    "/MyMemory",
                    "200 OK",
                    r#"{"responseStatus":200,"responseData":{"translatedText":"世界"}}"#,
                ),
            ] {
                let (mut stream, _) = server.accept().unwrap();
                let mut buf = [0; 4096];
                let n = stream.read(&mut buf).unwrap();
                let request = String::from_utf8_lossy(&buf[..n]);
                assert!(request.contains(path));
                assert!(!request.to_lowercase().contains("authorization:"));
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{json}",
                    json.len()
                )
                .unwrap();
            }
        });
        let result = tauri::async_runtime::block_on(async {
            let client = Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(3))
                .build()
                .unwrap();
            run(
                &client,
                &Mutex::default(),
                &["Hello", "world"],
                "zh-CN",
                &OnlineTranslation::previous(),
                Some(&base),
            )
            .await
        });
        assert_eq!(result.unwrap(), ["你好", "世界"]);
        handle.join().unwrap();
    }

    #[test]
    #[ignore = "checks the original two-service priority list using a public sample"]
    fn online_priority_smoke() {
        tauri::async_runtime::block_on(async {
            let prefs = OnlineTranslation::previous();
            let health = Mutex::default();
            let rows = run(
                &client().unwrap(),
                &health,
                &["Read the guide before you start."],
                "zh-CN",
                &prefs,
                None,
            )
            .await
            .unwrap();
            assert_eq!(rows.len(), 1);
            assert!(rows[0].chars().any(|c| ('一'..='鿿').contains(&c)));
            let states = health.lock().unwrap().statuses(&prefs, Instant::now());
            let state = |id| states.iter().find(|row| row.service == id).unwrap().status;
            eprintln!("Google: {}, MyMemory: {}", state(Google), state(MyMemory));
            if state(Google) == "ready" {
                assert_eq!(state(MyMemory), "unchecked");
            } else {
                assert_eq!(state(MyMemory), "ready");
            }
            assert!(states
                .iter()
                .all(|row| prefs.services.contains(&row.service) || row.status == "unchecked"));
        });
    }

    #[test]
    #[ignore = "contacts public providers using only fixed non-sensitive examples"]
    fn online_services_smoke() {
        tauri::async_runtime::block_on(async {
            let client = client().unwrap();
            let mut successes = 0;
            for service in FreeService::ALL {
                let mut passed = true;
                for (source, target) in [
                    ("Read the guide before you start.", "zh-CN"),
                    ("开始之前，请阅读指南。", "en"),
                ] {
                    let outcome = services::send(&client, service, &[source], target, None).await;
                    passed = outcome.as_ref().is_ok_and(|rows| {
                        if target == "en" {
                            rows[0].chars().any(|c| c.is_ascii_alphabetic())
                        } else {
                            rows[0].chars().any(|c| ('一'..='鿿').contains(&c))
                        }
                    });
                    eprintln!(
                        "{service:?} -> {target}: {:?}",
                        outcome.as_ref().map(|_| passed)
                    );
                    if !passed {
                        break;
                    }
                }
                if passed {
                    successes += 1;
                }
            }
            assert_eq!(successes, FreeService::ALL.len());
        });
    }
}
