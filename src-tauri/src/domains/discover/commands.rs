// Purpose: Tauri command adapters for finding, viewing and adding skills.

use super::archive::{self, File, Skill, LONGEST_HEADER};
use super::cache::{Cache, Kept};
use super::fetch;
use super::link::{self, Link};
use crate::adapters::ToolRegistry;
use crate::platform::lock;
use crate::domains::skills::creation::{self, NewFile};
use crate::platform::tool_capabilities::skills::frontmatter_has_hooks;
use futures_util::future::{select, Either};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use tauri::State;
use tokio::sync::watch;

/// Repositories stay in memory for going back and forth. Older ones are downloaded again.
const MOST_OPENED: usize = 3;
/// Text above this size is not shown. It is still added with the skill.
pub(super) const LONGEST_TEXT: usize = 1024 * 1024;

struct Repository {
    id: u64,
    skills: Vec<Skill>,
}

#[derive(Default)]
pub struct Opened {
    kept: Mutex<(u64, Vec<Arc<Repository>>)>,
    /// The number of the newest request. Downloads started for an earlier one stop.
    newest: watch::Sender<u64>,
}

impl Opened {
    fn replace(&self, request: u64) {
        self.newest.send_if_modified(|newest| {
            let later = request > *newest;
            *newest = request.max(*newest);
            later
        });
    }

    /// Runs `work` until a newer request arrives.
    async fn unless_replaced<T>(
        &self,
        request: u64,
        work: impl Future<Output = Result<T, String>>,
    ) -> Result<T, String> {
        let mut newest = self.newest.subscribe();
        let replaced = async move {
            while *newest.borrow_and_update() <= request {
                if newest.changed().await.is_err() {
                    break;
                }
            }
        };
        match select(pin!(replaced), pin!(work)).await {
            Either::Left(_) => Err("cancelled".into()),
            Either::Right((result, _)) => result,
        }
    }

    /// Takes no place for a request that was replaced in the meantime.
    fn keep(&self, request: u64, skills: Vec<Skill>) -> Result<Arc<Repository>, String> {
        let mut opened = self.kept.lock().unwrap();
        if *self.newest.borrow() > request {
            return Err("cancelled".into());
        }
        opened.0 += 1;
        let repository = Arc::new(Repository {
            id: opened.0,
            skills,
        });
        if opened.1.len() == MOST_OPENED {
            opened.1.remove(0);
        }
        opened.1.push(repository.clone());
        Ok(repository)
    }

    fn get(&self, id: u64) -> Result<Arc<Repository>, String> {
        let opened = self.kept.lock().unwrap();
        let found = opened.1.iter().find(|repository| repository.id == id);
        found.cloned().ok_or_else(|| "closed".into())
    }
}

impl Repository {
    fn skill(&self, folder: &str) -> Result<&Skill, String> {
        let found = self.skills.iter().find(|skill| skill.folder == folder);
        found.ok_or_else(|| "not_found".into())
    }
}

/// How a skill compares with those on this Mac that have the same name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Copy {
    None,
    Same,
    Different,
}

fn on_disk(root: &Path) -> Option<BTreeMap<String, PathBuf>> {
    fn collect(root: &Path, dir: &Path, found: &mut BTreeMap<String, PathBuf>) -> Option<()> {
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let (path, kind) = (entry.path(), entry.file_type().ok()?);
            if entry.file_name() == ".DS_Store" {
                continue;
            }
            if kind.is_dir() {
                collect(root, &path, found)?;
            } else {
                let name = path.strip_prefix(root).ok()?.to_str()?.to_string();
                found.insert(name, path);
            }
        }
        Some(())
    }
    let mut found = BTreeMap::new();
    collect(root, root, &mut found)?;
    Some(found)
}

fn compare(skill: &Skill, folder: &Path) -> Copy {
    let same = on_disk(folder).is_some_and(|files| {
        files.keys().eq(skill.files.keys())
            && files
                .values()
                .zip(skill.files.values())
                .all(|(path, file)| {
                    let size = fs::symlink_metadata(path).map(|meta| (meta.is_file(), meta.len()));
                    size.is_ok_and(|size| size == (true, file.data.len() as u64))
                        && fs::read(path).is_ok_and(|data| data == file.data)
                })
    });
    if same {
        Copy::Same
    } else {
        Copy::Different
    }
}

/// Every skill folder name on this Mac, with where it is.
fn installed(registry: &Mutex<ToolRegistry>) -> HashMap<String, Vec<PathBuf>> {
    let mut found: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for path in creation::existing(&registry.lock().unwrap()) {
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            found.entry(name.to_string()).or_default().push(path);
        }
    }
    found
}

#[derive(Serialize)]
pub struct Found {
    #[serde(flatten)]
    row: fetch::Match,
    /// A skill with this name is already on this Mac. It may be a different one.
    taken: bool,
}

#[tauri::command]
pub async fn discover_search(
    registry: State<'_, Mutex<ToolRegistry>>,
    query: String,
) -> Result<Vec<Found>, String> {
    if link::is_private(&query) {
        return Err("not_a_link".into());
    }
    let rows = fetch::search(query.trim()).await?;
    let installed = installed(&registry);
    Ok(rows
        .into_iter()
        .map(|row| Found {
            taken: installed.contains_key(&row.name) || installed.contains_key(&row.skill),
            row,
        })
        .collect())
}

/// GitHub's directory of MCP servers. Adding one is up to the MCP commands.
#[tauri::command]
pub async fn discover_servers(query: String) -> Result<Vec<super::servers::Server>, String> {
    if link::is_private(&query) {
        return Err("not_a_link".into());
    }
    fetch::servers(query.trim()).await
}

#[derive(Serialize)]
pub struct Listed {
    folder: String,
    name: String,
    description: String,
    /// Only known when the address names no single skill.
    copy: Copy,
}

#[derive(Serialize)]
pub struct Listing {
    id: u64,
    repo: String,
    branch: String,
    skills: Vec<Listed>,
    /// The skill the address named.
    picked: Option<String>,
    /// Read from the copy on this Mac, which may be out of date.
    cached: bool,
    /// Differs when GitHub has other content.
    version: String,
}

fn cache() -> Cache {
    Cache::new(crate::platform::env::data_dir().join("discover-cache"))
}

/// The copy on this Mac, with the branch and folder the address means.
fn kept(link: &Link) -> Option<(Kept, String, String)> {
    let cache = cache();
    fetch::readings(&link.rest)
        .into_iter()
        .find_map(|(branch, folder)| Some((cache.read(link, &branch)?, branch, folder)))
}

async fn unpack(
    opened: &Opened,
    request: u64,
    link: &Link,
    bytes: Vec<u8>,
) -> Result<Vec<Skill>, String> {
    let (repo, newest) = (link.repo.clone(), opened.newest.subscribe());
    tauri::async_runtime::spawn_blocking(move || {
        archive::skills(&bytes, &repo, &|| *newest.borrow() > request)
    })
    .await
    .map_err(|_| "unreadable")?
}

async fn store(link: &Link, branch: &str, bytes: Vec<u8>, etag: String) -> bool {
    let (link, branch) = (link.clone(), branch.to_string());
    let write = move || cache().write(&link, &branch, &bytes, &etag);
    tauri::async_runtime::spawn_blocking(write)
        .await
        .unwrap_or(false)
}

/// Which skills an address means: one of them, those in a folder, or all.
fn scope(skills: &[Skill], folder: &str, name: Option<&str>) -> (Option<String>, String) {
    // A skill can be the repository itself. Its file is the only way to name it.
    let root = folder == "SKILL.md";
    let folder = folder.strip_suffix("SKILL.md").unwrap_or(folder);
    let folder = folder.trim_end_matches('/');
    let find = |fits: &dyn Fn(&Skill) -> bool| skills.iter().find(|skill| fits(skill));
    let picked = match name {
        // Another skill may sit in a folder with this name, so the skill's own name comes first.
        Some(name) => find(&|skill| skill.name.eq_ignore_ascii_case(name))
            .or_else(|| find(&|skill| skill.folder.rsplit('/').next() == Some(name))),
        None => find(&|skill| (root || !folder.is_empty()) && skill.folder == folder),
    };
    let prefix = format!("{folder}/");
    let inside = !folder.is_empty() && skills.iter().any(|s| s.folder.starts_with(&prefix));
    (
        picked.map(|skill| skill.folder.clone()),
        if inside && picked.is_none() {
            prefix
        } else {
            String::new()
        },
    )
}

#[tauri::command]
pub async fn discover_open(
    registry: State<'_, Mutex<ToolRegistry>>,
    opened: State<'_, Opened>,
    address: String,
    request: u64,
) -> Result<Listing, String> {
    opened.replace(request);
    let link = link::parse(&address).ok_or("not_a_link")?;
    let work = async {
        if let Some((kept, branch, folder)) = kept(&link) {
            if let Ok(skills) = unpack(&opened, request, &link, kept.bytes).await {
                return Ok((branch, folder, skills, true, kept.etag));
            }
        }
        let download = fetch::repository(&link).await?;
        let (branch, etag, bytes) = (download.branch, download.etag, download.bytes);
        let skills = unpack(&opened, request, &link, bytes.clone()).await?;
        store(&link, &branch, bytes, etag.clone()).await;
        Ok((branch, download.folder, skills, false, etag))
    };
    let (branch, folder, skills, cached, version) = opened.unless_replaced(request, work).await?;
    let (picked, inside) = scope(&skills, &folder, link.skill.as_deref());
    // One skill is opened to be read, and looking for agents would only make that wait.
    let installed = match picked {
        Some(_) => HashMap::new(),
        None => installed(&registry),
    };
    let repository = opened.keep(request, skills)?;
    let listed = repository
        .skills
        .iter()
        .filter(|skill| skill.folder.starts_with(&inside))
        .map(|skill| Listed {
            folder: skill.folder.clone(),
            name: skill.name.clone(),
            description: skill.description.clone(),
            copy: closest(skill, installed.get(&skill.name).map_or(&[], Vec::as_slice)),
        })
        .collect();
    Ok(Listing {
        id: repository.id,
        repo: format!("{}/{}", link.owner, link.repo),
        branch,
        cached,
        version,
        skills: listed,
        picked,
    })
}

/// Checks a repository that was opened from the cache. `true` means a newer copy is ready to open.
#[tauri::command]
pub async fn discover_refresh(
    opened: State<'_, Opened>,
    address: String,
    request: u64,
) -> Result<bool, String> {
    let link = link::parse(&address).ok_or("not_a_link")?;
    let work = async {
        let Some((copy, branch, _)) = kept(&link) else {
            return Ok(true);
        };
        match fetch::newer(&link, &branch, &copy.etag).await {
            Ok(None) => Ok(false),
            Ok(Some((bytes, etag))) => {
                let same = bytes == copy.bytes;
                unpack(&opened, request, &link, bytes.clone()).await?;
                if !store(&link, &branch, bytes, etag).await && !same {
                    return Err("unreadable".into());
                }
                Ok(!same)
            }
            Err(error) => {
                // Gone from GitHub, perhaps for a reason. It is not offered from here any longer.
                if error == "not_found" {
                    cache().remove(&link, &branch);
                }
                Err(error)
            }
        }
    };
    opened.unless_replaced(request, work).await
}

/// Stops the download of every request before this one.
#[tauri::command]
pub fn discover_cancel(opened: State<'_, Opened>, request: u64) {
    opened.replace(request);
}

/// The skills of a repository as GitHub has them now.
pub(crate) struct Remote {
    pub repo: String,
    pub branch: String,
    pub skills: Vec<Skill>,
    /// The folder of the skill the address named.
    pub picked: Option<String>,
}

/// Downloads only when the copy on this Mac is out of date.
pub(crate) async fn current(address: &str) -> Result<Remote, String> {
    let link = link::parse(address).ok_or("not_a_link")?;
    let copy = match kept(&link) {
        Some((copy, branch, folder)) => match fetch::newer(&link, &branch, &copy.etag).await? {
            None => Some((copy.bytes, branch, folder)),
            Some((bytes, etag)) => {
                store(&link, &branch, bytes.clone(), etag).await;
                Some((bytes, branch, folder))
            }
        },
        None => None,
    };
    let (bytes, branch, folder) = match copy {
        Some(copy) => copy,
        None => {
            let found = fetch::repository(&link).await?;
            store(&link, &found.branch, found.bytes.clone(), found.etag).await;
            (found.bytes, found.branch, found.folder)
        }
    };
    let mut skills = archive::skills(&bytes, &link.repo, &|| false)?;
    let (picked, inside) = scope(&skills, &folder, link.skill.as_deref());
    if link.skill.is_some() && picked.is_none() {
        return Err("not_found".into());
    }
    skills.retain(|skill| skill.folder.starts_with(&inside));
    Ok(Remote { repo: format!("{}/{}", link.owner, link.repo), branch, skills, picked })
}

pub(crate) async fn find_skills(query: &str) -> Result<Vec<fetch::Match>, String> {
    if link::is_private(query) {
        return Err("not_a_link".into());
    }
    fetch::search(query.trim()).await
}

pub(crate) fn scripts(skill: &Skill) -> Vec<String> {
    let scripts = skill.files.iter().filter(|(path, file)| is_script(path, file));
    scripts.map(|(path, _)| path.clone()).collect()
}

pub(crate) fn is_same(skill: &Skill, folder: &Path) -> bool {
    compare(skill, folder) == Copy::Same
}

/// Loading the skill is enough to run a command, without the agent deciding to.
pub(crate) fn starts_commands(skill: &Skill) -> bool {
    let main = skill.files.get("SKILL.md");
    main.is_some_and(|main| runs_commands(&String::from_utf8_lossy(&main.data)))
}

fn closest(skill: &Skill, copies: &[PathBuf]) -> Copy {
    match copies {
        [] => Copy::None,
        copies if copies.iter().any(|path| compare(skill, path) == Copy::Same) => Copy::Same,
        _ => Copy::Different,
    }
}

#[derive(Serialize)]
pub struct Entry {
    path: String,
    script: bool,
}

#[derive(Serialize)]
pub struct Existing {
    path: PathBuf,
    copy: Copy,
}

#[derive(Serialize)]
pub struct Place {
    id: String,
    root: PathBuf,
    existing: Vec<Existing>,
}

#[derive(Serialize)]
pub struct Detail {
    files: Vec<Entry>,
    skipped: Vec<String>,
    /// Loading the skill is enough to run a command, without the agent deciding to.
    runs_commands: bool,
    places: Vec<Place>,
    /// Agents that can use the skill once it is in the shared folder.
    shared_readers: Vec<String>,
}

fn is_script(path: &str, file: &File) -> bool {
    const ENDINGS: [&str; 19] = [
        "sh",
        "bash",
        "zsh",
        "fish",
        "command",
        "py",
        "js",
        "mjs",
        "cjs",
        "ts",
        "rb",
        "pl",
        "php",
        "lua",
        "swift",
        "scpt",
        "applescript",
        "ps1",
        "exe",
    ];
    let ending = path
        .rsplit_once('.')
        .map(|(_, ending)| ending.to_lowercase());
    // The executable bit alone says little. Some repositories set it on every file.
    ending.is_some_and(|ending| ENDINGS.contains(&ending.as_str()))
        || file.data.starts_with(b"#!")
        || file.data.starts_with(b"\xcf\xfa\xed\xfe")
        || file.data.starts_with(b"\xca\xfe\xba\xbe")
        || file.data.starts_with(b"\x7fELF")
}

fn names_hooks(line: &str) -> bool {
    let rest = line.trim_start_matches([' ', '\t', '"', '\'']);
    rest.strip_prefix("hooks").is_some_and(|rest| {
        rest.trim_start_matches(['"', '\'', ' ', '\t'])
            .starts_with(':')
    })
}

/// Claude Code runs hooks from a skill's header, and commands written as `` !`command` ``.
fn runs_commands(main: &str) -> bool {
    let header = main
        .trim_start_matches('\u{feff}')
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"));
    let (header, text) = header.unwrap_or(("", main));
    let hooks = Some(header)
        .filter(|header| header.len() <= LONGEST_HEADER)
        .and_then(frontmatter_has_hooks);
    // Agents may be more lenient than the parser, so a broken header is searched for the word.
    hooks.unwrap_or_else(|| header.lines().any(names_hooks))
        || text.contains("!`")
        || text.lines().any(|line| line.trim() == "```!")
}

/// `places` asks where the skill can go, which takes longer than the rest.
#[tauri::command(async)]
pub fn discover_skill(
    registry: State<'_, Mutex<ToolRegistry>>,
    opened: State<'_, Opened>,
    id: u64,
    folder: String,
    places: bool,
) -> Result<Detail, String> {
    let repository = opened.get(id)?;
    let skill = repository.skill(&folder)?;
    let (places, shared_readers) = if places {
        creation::places(&registry.lock().unwrap(), &skill.name)
    } else {
        Default::default()
    };
    let main = skill.files.get("SKILL.md").ok_or("not_found")?;
    Ok(Detail {
        files: skill
            .files
            .iter()
            .map(|(path, file)| Entry {
                path: path.clone(),
                script: is_script(path, file),
            })
            .collect(),
        skipped: skill.skipped.clone(),
        shared_readers,
        runs_commands: runs_commands(&String::from_utf8_lossy(&main.data)),
        places: places
            .into_iter()
            .map(|place| Place {
                existing: place
                    .existing
                    .into_iter()
                    .map(|path| Existing {
                        copy: compare(skill, &path),
                        path,
                    })
                    .collect(),
                id: place.id,
                root: place.root,
            })
            .collect(),
    })
}

#[tauri::command(async)]
pub fn discover_read(
    opened: State<'_, Opened>,
    id: u64,
    folder: String,
    file: String,
) -> Result<String, String> {
    let repository = opened.get(id)?;
    let file = repository.skill(&folder)?.files.get(&file);
    readable(&file.ok_or("not_found")?.data)
}

/// Text to show. Anything else is only named.
pub(crate) fn readable(data: &[u8]) -> Result<String, String> {
    if data.len() > LONGEST_TEXT {
        return Err("too_large".into());
    }
    if data.contains(&0) {
        return Err("not_text".into());
    }
    String::from_utf8(data.to_vec()).map_err(|_| "not_text".into())
}

#[derive(Deserialize)]
pub struct Target {
    id: String,
    root: PathBuf,
}

#[derive(Serialize)]
pub struct Added {
    id: String,
    path: Option<PathBuf>,
    error: Option<String>,
}

/// Adds to each place on its own, so one that fails does not undo the others.
#[tauri::command(async)]
pub fn discover_add(
    registry: State<'_, Mutex<ToolRegistry>>,
    opened: State<'_, Opened>,
    id: u64,
    folder: String,
    targets: Vec<Target>,
) -> Result<Vec<Added>, String> {
    let _turn = lock::files()?;
    let repository = opened.get(id)?;
    let skill = repository.skill(&folder)?;
    let files: Vec<NewFile> = skill
        .files
        .iter()
        .map(|(path, file)| NewFile {
            path,
            data: &file.data,
            runs: file.runs,
        })
        .collect();
    let mut registry = registry.lock().unwrap();
    Ok(targets
        .into_iter()
        .map(|Target { id, root }| {
            let added = registry.focus_to_change(&id)
                .and_then(|(registry, agent)| creation::add(&registry, &agent, &root, &skill.name, &files));
            let (path, error) = match added {
                Ok(path) => (Some(path), None),
                Err(error) => (None, Some(error)),
            };
            Added { id, path, error }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::archive::tests::{pack, text};
    use super::*;

    fn found(entries: &[(&str, &str)]) -> Vec<Skill> {
        archive::skills(&pack(entries), "repo", &|| false).unwrap()
    }

    #[test]
    fn an_address_names_one_skill_a_folder_or_everything() {
        let (a, b) = (text("vercel-a"), text("b"));
        let skills = found(&[("r/skills/a/SKILL.md", &a), ("r/more/b/SKILL.md", &b)]);
        let one = |folder: &str| (Some(folder.to_string()), String::new());
        assert_eq!(scope(&skills, "", None), (None, String::new()));
        assert_eq!(scope(&skills, "skills/a", None), one("skills/a"));
        assert_eq!(scope(&skills, "skills/a/SKILL.md", None), one("skills/a"));
        assert_eq!(scope(&skills, "", Some("vercel-a")), one("skills/a"));
        assert_eq!(scope(&skills, "", Some("a")), one("skills/a"));
        let other = found(&[("r/b/SKILL.md", &text("a-helper")), ("r/z/SKILL.md", &b)]);
        assert_eq!(scope(&other, "", Some("b")), one("z"));
        let root = found(&[("r/SKILL.md", &a), ("r/b/SKILL.md", &b)]);
        assert_eq!(scope(&root, "SKILL.md", None), one(""));
        assert_eq!(scope(&root, "", None), (None, String::new()));
        assert_eq!(scope(&skills, "skills", None), (None, "skills/".into()));
        assert_eq!(scope(&skills, "gone", None), (None, String::new()));
    }

    #[test]
    fn copies_are_compared_by_content() {
        let a = text("a");
        let skill = &found(&[("r/a/SKILL.md", &a), ("r/a/x/y.md", "y")])[0];
        let dir = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write("SKILL.md", &a);
        assert_eq!(compare(skill, dir.path()), Copy::Different);
        write("x/y.md", "y");
        write(".DS_Store", "x");
        assert_eq!(compare(skill, dir.path()), Copy::Same);
        write("x/y.md", "z");
        assert_eq!(compare(skill, dir.path()), Copy::Different);
        assert_eq!(closest(skill, &[]), Copy::None);
    }

    #[test]
    fn scripts_and_commands_that_run_by_themselves_are_pointed_out() {
        let file = |data: &[u8], runs| File {
            data: data.to_vec(),
            runs,
        };
        assert!(is_script("scripts/a.PY", &file(b"", false)));
        assert!(is_script("bin/tool", &file(b"#!/bin/sh", false)));
        assert!(!is_script("a.md", &file(b"# a", true)));
        assert!(runs_commands("---\nname: a\nhooks:\n  Stop: x\n---\nhi"));
        for key in ["\"hooks\"", "'hooks'", "hooks ", "\"\\x68ooks\""] {
            assert!(
                runs_commands(&format!("---\n{key}:\n  Stop: x\n---\nhi")),
                "{key}"
            );
        }
        assert!(runs_commands(
            "---\nname: a: b\n\"hooks\" :\n  Stop: x\n---\nhi"
        ));
        assert!(!runs_commands("---\nmetadata:\n  hooks: x\n---\nhi"));
        assert!(runs_commands("---\nname: a\n---\nNow: !`git status`"));
        assert!(!runs_commands(
            "---\nname: a\n---\nUse `x`! And hooks:\nhooks: no"
        ));
    }

    #[test]
    fn a_newer_request_stops_an_earlier_download() {
        let opened = Opened::default();
        tauri::async_runtime::block_on(async {
            opened.replace(5);
            let done = opened.unless_replaced(5, async { Ok(1) }).await;
            assert_eq!(done, Ok(1));
            let endless = opened.unless_replaced(5, std::future::pending::<Result<(), String>>());
            let cancel = async { opened.replace(6) };
            let (stopped, ()) = futures_util::future::join(endless, cancel).await;
            assert_eq!(stopped, Err("cancelled".into()));
            // A late cancel for an old request leaves the current one alone.
            opened.replace(4);
            assert_eq!(*opened.newest.borrow(), 6);
        });
    }

    #[test]
    fn older_repositories_are_dropped() {
        let opened = Opened::default();
        let first = opened.keep(0, Vec::new()).unwrap().id;
        for _ in 0..MOST_OPENED {
            opened.keep(0, Vec::new()).unwrap();
        }
        assert_eq!(opened.get(first).err().unwrap(), "closed");
        opened.replace(1);
        assert_eq!(opened.keep(0, Vec::new()).err().unwrap(), "cancelled");
        assert!(opened.get(first + 1).is_ok());
    }
}
