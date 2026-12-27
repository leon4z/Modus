//! The only places this feature talks to: skills.sh, GitHub, and the makers of the plugin lists.
use super::link::Link;
use reqwest::{header, redirect, Client, Proxy, StatusCode, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

const LARGEST_ARCHIVE: usize = 60 * 1024 * 1024;
const LARGEST_ANSWER: usize = 2 * 1024 * 1024;
/// Branch names may contain slashes, so a pasted address is tried with a longer branch each time.
const BRANCH_PARTS: usize = 3;

/// GitHub's directory sends the introduction of every server along.
const LARGEST_DIRECTORY: usize = 12 * 1024 * 1024;

const OFFLINE: &str = "offline";

/// The proxy set in System Settings. The HTTP client itself only knows environment variables,
/// which apps opened from the Dock do not get.
fn system_proxy() -> Option<Proxy> {
    let output = std::process::Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .output()
        .ok()?;
    Proxy::https(proxy_address(&String::from_utf8_lossy(&output.stdout))?).ok()
}

fn proxy_address(settings: &str) -> Option<String> {
    let value = |key: &str| {
        settings.lines().find_map(|line| {
            let (name, value) = line.split_once(" : ")?;
            (name.trim() == key).then(|| value.trim().to_string())
        })
    };
    let host = value("HTTPSProxy").filter(|host| !host.is_empty())?;
    let port: u16 = value("HTTPSPort")?.parse().ok()?;
    (value("HTTPSEnable")? == "1").then(|| format!("http://{host}:{port}"))
}

fn client(seconds: u64) -> Result<Client, String> {
    let mut builder = Client::builder()
        .https_only(true)
        .user_agent("Modus/1.0")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(seconds))
        .redirect(redirect::Policy::custom(|attempt| {
            let known = matches!(
                attempt.url().host_str(),
                Some("github.com" | "codeload.github.com" | "skills.sh")
            );
            if known && attempt.previous().len() < 5 {
                attempt.follow()
            } else {
                attempt.error("unexpected redirect")
            }
        }));
    if let Some(proxy) = system_proxy() {
        builder = builder.proxy(proxy);
    }
    builder.build().map_err(|_| OFFLINE.into())
}

/// The body, unless it is larger than expected. The announced length cannot be trusted.
async fn body(mut response: reqwest::Response, largest: usize) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| OFFLINE)? {
        if data.len() + chunk.len() > largest {
            return Err("too_large".into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

fn refused(status: StatusCode) -> String {
    match status {
        // GitHub answers 451 for repositories removed after a legal request.
        StatusCode::NOT_FOUND | StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS => "not_found",
        StatusCode::TOO_MANY_REQUESTS | StatusCode::FORBIDDEN => "busy",
        // Not the same as no network, where an older copy is good enough.
        _ => "unreadable",
    }
    .into()
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Match {
    pub repo: String,
    pub skill: String,
    pub name: String,
    pub installs: u64,
}

#[derive(Deserialize)]
struct Answer {
    skills: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    source: String,
    skill_id: String,
    name: String,
    #[serde(default)]
    installs: u64,
    /// The same skill published again by someone else.
    #[serde(default)]
    is_duplicate: bool,
}

fn matches(answer: &[u8]) -> Result<Vec<Match>, String> {
    let answer: Answer = serde_json::from_slice(answer).map_err(|_| "unreadable")?;
    let rows = answer.skills.into_iter().filter(|row| !row.is_duplicate);
    Ok(rows
        // skills.sh also lists websites. Only repositories can be opened here.
        .filter(|row| {
            let link = super::link::parse(&row.source);
            link.is_some_and(|link| format!("{}/{}", link.owner, link.repo) == row.source)
        })
        .map(|row| Match {
            repo: row.source,
            skill: row.skill_id,
            name: row.name,
            installs: row.installs,
        })
        .collect())
}

pub async fn search(query: &str) -> Result<Vec<Match>, String> {
    let url = Url::parse_with_params(
        "https://skills.sh/api/search",
        [("q", query), ("limit", "50")],
    )
    .map_err(|_| "unreadable")?;
    matches(&page(url, LARGEST_ANSWER).await?)
}

async fn page(url: Url, largest: usize) -> Result<Vec<u8>, String> {
    let client = client(30)?;
    let ask = || client.get(url.clone()).send();
    let mut response = ask().await.map_err(|_| OFFLINE)?;
    // GitHub now and then answers 503 for a second or two.
    for wait in [500, 1500] {
        if !response.status().is_server_error() {
            break;
        }
        let pause = move || std::thread::sleep(Duration::from_millis(wait));
        let _ = tauri::async_runtime::spawn_blocking(pause).await;
        response = ask().await.map_err(|_| OFFLINE)?;
    }
    if !response.status().is_success() {
        return Err(refused(response.status()));
    }
    body(response, largest).await
}

pub async fn servers(query: &str) -> Result<Vec<super::servers::Server>, String> {
    let url = Url::parse_with_params(
        "https://api.mcp.github.com/v0.1/servers",
        [("search", query), ("limit", "30")],
    )
    .map_err(|_| "unreadable")?;
    super::servers::read(&page(url, LARGEST_DIRECTORY).await?)
}

/// A plugin list. `url` is one of those written in the code.
pub async fn plugin_list(url: &'static str) -> Result<Vec<u8>, String> {
    page(Url::parse(url).map_err(|_| "unreadable")?, LARGEST_ANSWER).await
}

/// A plugin that its maker offers as one file, checked against the list that names it.
pub async fn package(url: &str, sha256: &str) -> Result<Vec<u8>, String> {
    let url = Url::parse(url).map_err(|_| "unknown_source")?;
    if !matches!(url.host_str(), Some("www.gstatic.com" | "cdn-zcode.z.ai")) {
        return Err("unknown_source".into());
    }
    let bytes = page(url, LARGEST_ARCHIVE).await?;
    if format!("{:x}", Sha256::digest(&bytes)) != sha256.to_lowercase() {
        return Err("changed".into());
    }
    Ok(bytes)
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<Entry>,
    #[serde(default)]
    truncated: bool,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    size: u64,
}

/// An address below the repository in GitHub's API.
fn api(link: &Link, rest: &[&str]) -> Result<Url, String> {
    let mut url = Url::parse("https://api.github.com").map_err(|_| "not_found")?;
    url.path_segments_mut()
        .map_err(|()| "not_found")?
        .extend(["repos", &link.owner, &link.repo])
        .extend(rest);
    Ok(url)
}

/// The commit a branch, a tag or `HEAD` is at.
pub async fn commit(link: &Link, name: &str) -> Result<String, String> {
    let mut url = api(link, &["commits", name])?;
    url.set_query(Some("per_page=1"));
    let found: serde_json::Value =
        serde_json::from_slice(&page(url, LARGEST_ANSWER).await?).map_err(|_| "unreadable")?;
    let sha = found["sha"].as_str().filter(|sha| super::plugins::is_commit(sha));
    Ok(sha.ok_or("unreadable")?.to_string())
}

/// The commit a branch is at, and every file below `folder` with its size.
pub async fn tree(link: &Link, branch: &str, folder: &str) -> Result<(String, Vec<(String, u64)>), String> {
    let commit: serde_json::Value =
        serde_json::from_slice(&page(api(link, &["git", "ref", "heads", branch])?, LARGEST_ANSWER).await?)
            .map_err(|_| "unreadable")?;
    let commit = commit["object"]["sha"].as_str().ok_or("unreadable")?.to_string();
    let mut url = api(link, &["git", "trees", &format!("{commit}:{folder}")])?;
    url.set_query(Some("recursive=1"));
    let found: Tree =
        serde_json::from_slice(&page(url, LARGEST_ANSWER).await?).map_err(|_| "unreadable")?;
    if found.truncated {
        return Err("too_large".into());
    }
    let files = found.tree.into_iter().filter(|entry| entry.kind == "blob");
    Ok((commit, files.map(|entry| (entry.path, entry.size)).collect()))
}

/// One file of a repository. `link.rest` names the commit.
pub async fn file(link: &Link, path: &str, largest: u64) -> Result<Vec<u8>, String> {
    let mut url = Url::parse("https://raw.githubusercontent.com").map_err(|_| "not_found")?;
    url.path_segments_mut()
        .map_err(|()| "not_found")?
        .extend([&link.owner, &link.repo])
        .extend(&link.rest)
        .extend(path.split('/'));
    page(url, usize::try_from(largest).map_err(|_| "too_large")?).await
}

/// Branch and folder readings of an address, most likely first.
pub fn readings(rest: &[String]) -> Vec<(String, String)> {
    if rest.is_empty() {
        return vec![("HEAD".into(), String::new())];
    }
    (1..=rest.len().min(BRANCH_PARTS))
        .map(|parts| (rest[..parts].join("/"), rest[parts..].join("/")))
        .collect()
}

pub struct Download {
    pub bytes: Vec<u8>,
    /// The branch or tag the address named, or `HEAD`.
    pub branch: String,
    /// The folder or file the address named.
    pub folder: String,
    /// Lets GitHub answer that nothing changed instead of sending the repository again.
    pub etag: String,
}

/// One branch, or `None` when the copy with `etag` is still current.
async fn branch(
    client: &Client,
    link: &Link,
    branch: &str,
    etag: Option<&str>,
) -> Result<Option<(Vec<u8>, String)>, String> {
    let mut url = Url::parse("https://github.com").map_err(|_| "not_found")?;
    url.path_segments_mut()
        .map_err(|()| "not_found")?
        .extend([&link.owner, &link.repo, "archive"])
        .extend(format!("{branch}.tar.gz").split('/'));
    let mut request = client.get(url).header(header::ACCEPT, "application/gzip");
    if let Some(etag) = etag {
        request = request.header(header::IF_NONE_MATCH, etag);
    }
    let response = request.send().await.map_err(|_| OFFLINE)?;
    if response.status() == StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(refused(response.status()));
    }
    let etag = response.headers().get(header::ETAG);
    let etag = etag.and_then(|etag| etag.to_str().ok()).unwrap_or_default();
    let etag = etag.to_string();
    Ok(Some((body(response, LARGEST_ARCHIVE).await?, etag)))
}

pub async fn newer(
    link: &Link,
    name: &str,
    etag: &str,
) -> Result<Option<(Vec<u8>, String)>, String> {
    branch(&client(180)?, link, name, Some(etag)).await
}

pub async fn repository(link: &Link) -> Result<Download, String> {
    let client = client(180)?;
    for (name, folder) in readings(&link.rest) {
        match branch(&client, link, &name, None).await {
            Err(error) if error == "not_found" => {}
            Err(error) => return Err(error),
            Ok(None) => return Err(OFFLINE.into()),
            Ok(Some((bytes, etag))) => {
                return Ok(Download {
                    bytes,
                    branch: name,
                    folder,
                    etag,
                })
            }
        }
    }
    Err("not_found".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_answers_keep_repositories_and_drop_copies() {
        let answer = br#"{"query":"pdf","skills":[
            {"id":"1","source":"anthropics/skills","skillId":"pdf","name":"pdf","installs":9},
            {"id":"2","source":"copy/skills","skillId":"pdf","name":"pdf","installs":1,"isDuplicate":true},
            {"id":"3","source":"docs.example.com","skillId":"x","name":"x"},
            {"id":"4","source":"https://evil.dev/a/b","skillId":"x","name":"x"}
        ]}"#;
        let found = matches(answer).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].repo.as_str(), found[0].installs),
            ("anthropics/skills", 9)
        );
        assert!(matches(b"<html>").is_err());
    }

    #[test]
    fn a_branch_can_contain_slashes() {
        let rest = ["feat", "x", "skills", "pdf"].map(String::from);
        assert_eq!(
            readings(&rest),
            [
                ("feat".into(), "x/skills/pdf".into()),
                ("feat/x".into(), "skills/pdf".into()),
                ("feat/x/skills".into(), "pdf".into()),
            ]
        );
        assert_eq!(readings(&[]), [("HEAD".into(), String::new())]);
    }

    #[test]
    fn the_system_proxy_counts_only_while_on() {
        let on =
            "<dictionary> {\n  HTTPSEnable : 1\n  HTTPSPort : 7890\n  HTTPSProxy : 127.0.0.1\n}";
        assert_eq!(proxy_address(on).unwrap(), "http://127.0.0.1:7890");
        assert_eq!(proxy_address(&on.replace("Enable : 1", "Enable : 0")), None);
        assert_eq!(proxy_address("<dictionary> {\n}"), None);
    }
}
