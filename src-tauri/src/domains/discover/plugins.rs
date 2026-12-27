//! Lists the plugins the makers of Claude Code and Codex offer, and has the agent's own
//! command add or remove them. Modus never writes the plugin files itself.
use super::commands::{readable as readable_text, LONGEST_TEXT};
use super::link::{self, Link};
use super::{archive, cache::Cache, fetch};
use crate::platform::{
    config::load_config, env::home_dir, programs, tool_adapters::Folders,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CLAUDE_MARKET: &str = "claude-plugins-official";
const CLAUDE_REPO: &str = "anthropics/claude-plugins-official";
/// The name depends on whether Codex is signed in.
const CODEX_MARKETS: [&str; 2] = ["openai-curated", "openai-api-curated"];
/// Plugins from the ChatGPT account. They are managed there.
const CODEX_ACCOUNT: &str = "openai-curated-remote";
/// The command downloads whole repositories.
const LONGEST_RUN: Duration = Duration::from_secs(300);
const LONGEST_QUESTION: Duration = Duration::from_secs(15);
const MOST_OUTPUT: usize = 4000;
const MOST_FILES: usize = 20_000;
const LARGEST_JSON: u64 = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Agent {
    Claude,
    Codex,
}

impl Agent {
    fn parse(id: &str) -> Result<Self, String> {
        match id {
            "claude-code" => Ok(Self::Claude),
            "codex" => Ok(Self::Codex),
            _ => Err("not_found".into()),
        }
    }

    /// The variable that names the agent's folder, and its built-in location.
    fn folder(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Claude => ("claude-code", "CLAUDE_CONFIG_DIR", ".claude"),
            Self::Codex => ("codex", "CODEX_HOME", ".codex"),
        }
    }

    /// The agent's folder, and the variable to set when Settings moved it. While the chosen
    /// folder is gone there is nothing to change, and the agent would create it again.
    fn dir(self) -> Result<Dir, String> {
        let (id, variable, default) = self.folder();
        let home = home_dir();
        let default = home.join(default);
        let path = Folders::saved(&home, &load_config(), id)
            .usable(&default)
            .ok_or("unknown_state")?;
        let variable = (path != default).then_some(variable);
        Ok(Dir { path, variable })
    }

    fn program(self) -> Option<PathBuf> {
        match self {
            Self::Claude => programs::find("claude"),
            // The app brings its own copy for people without the command line.
            Self::Codex => programs::find("codex").or_else(|| {
                let bundled = PathBuf::from("/Applications/Codex.app/Contents/Resources/codex");
                bundled.is_file().then_some(bundled)
            }),
        }
    }
}

struct Dir {
    path: PathBuf,
    variable: Option<&'static str>,
}

struct Market {
    name: String,
    /// Where plugins that come with the list are. Missing when only the list was downloaded.
    root: Option<PathBuf>,
    rows: Vec<Value>,
}

fn json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// `None` when there is no such file. One that cannot be read must not look like an empty one.
fn record(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("unknown_state".into()),
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn rows(list: &Value) -> Option<Vec<Value>> {
    list.get("plugins")?.as_array().cloned()
}

/// A name goes into a command, so it has to look like one.
fn plain(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn source(row: &Value) -> (&str, &Value) {
    let source = row.get("source").unwrap_or(&Value::Null);
    (source.as_str().unwrap_or(text(source, "source")), source)
}

/// Whether Modus can offer it. Claude Code asks the user before it runs a command that a list
/// names, and that question is not Modus's to answer.
fn offered(row: &Value) -> bool {
    plain(text(row, "name")) && source(row).0 != "command"
}

async fn claude_market() -> Result<Market, String> {
    static DOWNLOADED: Mutex<Option<Vec<Value>>> = Mutex::new(None);
    let root = Agent::Claude.dir()?.path.join("plugins/marketplaces").join(CLAUDE_MARKET);
    let own = json(&root.join(".claude-plugin/marketplace.json")).and_then(|list| rows(&list));
    let (root, rows) = match own {
        Some(rows) => (Some(root), rows),
        None => {
            let kept = DOWNLOADED.lock().unwrap().clone();
            let rows = match kept {
                Some(rows) => rows,
                None => {
                    let list = fetch::claude_plugins().await?;
                    let list = serde_json::from_slice(&list).map_err(|_| "unreadable")?;
                    let rows = rows(&list).ok_or("unreadable")?;
                    *DOWNLOADED.lock().unwrap() = Some(rows.clone());
                    rows
                }
            };
            (None, rows)
        }
    };
    Ok(Market {
        name: CLAUDE_MARKET.into(),
        root,
        rows,
    })
}

fn codex_market(program: &Path) -> Result<Market, String> {
    let args = ["plugin", "marketplace", "list", "--json"].map(String::from);
    let answer = run(program, &args, Some(&Agent::Codex.dir()?), LONGEST_QUESTION)?;
    let answer: Value = serde_json::from_str(&answer.stdout).map_err(|_| "no_list")?;
    let markets = answer.get("marketplaces").and_then(Value::as_array);
    let found = markets.into_iter().flatten().find_map(|market| {
        let name = CODEX_MARKETS
            .into_iter()
            .find(|name| *name == text(market, "name"))?;
        let root = PathBuf::from(text(market, "root"));
        // One folder holds a list for each way to sign in.
        let list = ["marketplace.json", "api_marketplace.json"]
            .iter()
            .filter_map(|file| json(&root.join(".agents/plugins").join(file)))
            .find(|list| text(list, "name") == name)?;
        Some(Market {
            name: name.into(),
            rows: rows(&list)?,
            root: Some(root),
        })
    });
    // Codex fetches the list when it runs for the first time.
    found.ok_or_else(|| "no_list".into())
}

async fn market(agent: Agent) -> Result<Market, String> {
    match agent {
        Agent::Claude => claude_market().await,
        Agent::Codex => blocking(move || codex_market(&agent.program().ok_or("no_program")?)).await,
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "unreadable")?
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    No,
    Yes,
    /// Comes with the ChatGPT account.
    Account,
}

/// Which plugins of a list the agent has for all projects.
struct Installed {
    own: BTreeSet<String>,
    account: BTreeSet<String>,
}

impl Installed {
    fn read(agent: Agent, dir: &Path, market: &str) -> Result<Self, String> {
        let mut found = Self {
            own: BTreeSet::new(),
            account: BTreeSet::new(),
        };
        let ending = format!("@{market}");
        match agent {
            Agent::Claude => {
                let file = record(&dir.join("plugins/installed_plugins.json"))?
                    .map(|text| serde_json::from_str::<Value>(&text))
                    .transpose()
                    .map_err(|_| "unknown_state")?;
                let all = file
                    .as_ref()
                    .and_then(|file| file.get("plugins")?.as_object());
                found.own = all
                    .into_iter()
                    .flatten()
                    .filter(|(_, installs)| {
                        let mut installs = installs.as_array().into_iter().flatten();
                        installs.any(|install| text(install, "scope") == "user")
                    })
                    .filter_map(|(id, _)| Some(id.strip_suffix(&ending)?.to_string()))
                    .collect();
            }
            Agent::Codex => {
                let config = record(&dir.join("config.toml"))?
                    .map(|text| text.parse::<toml::Table>())
                    .transpose()
                    .map_err(|_| "unknown_state")?;
                let all = config
                    .as_ref()
                    .and_then(|file| file.get("plugins")?.as_table());
                found.own = all
                    .into_iter()
                    .flatten()
                    .filter_map(|(id, _)| Some(id.strip_suffix(&ending)?.to_string()))
                    .collect();
                // Only its presence matters. The file holds credentials and is never read.
                if dir.join("auth.json").is_file() {
                    let folder = dir.join("plugins/cache").join(CODEX_ACCOUNT);
                    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
                    found.account = entries
                        .filter_map(|entry| entry.file_name().into_string().ok())
                        .collect();
                }
            }
        }
        Ok(found)
    }

    fn state(&self, name: &str) -> State {
        if self.own.contains(name) {
            State::Yes
        } else if self.account.contains(name) {
            State::Account
        } else {
            State::No
        }
    }
}

#[derive(Serialize)]
pub struct Plugin {
    name: String,
    title: String,
    description: String,
    category: String,
    author: String,
    homepage: String,
    state: State,
}

fn describe(row: &Value, root: Option<&Path>, state: State) -> Plugin {
    // Codex keeps the texts in the plugin, Claude Code in the list.
    let manifest = root
        .and_then(|root| {
            let file = root.join(".codex-plugin/plugin.json").canonicalize().ok()?;
            file.starts_with(root).then(|| json(&file))?
        })
        .unwrap_or_default();
    let interface = manifest.get("interface").unwrap_or(&Value::Null);
    let first = |texts: &[&str]| {
        let found = texts.iter().find(|text| !text.trim().is_empty());
        found
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    };
    let author = |value: &Value| {
        let author = value.get("author").unwrap_or(&Value::Null);
        author.as_str().unwrap_or(text(author, "name")).to_string()
    };
    let name = text(row, "name");
    let homepage = [
        text(row, "homepage"),
        text(&manifest, "homepage"),
        text(&manifest, "repository"),
    ]
    .into_iter()
    .find(|url| url.starts_with("https://"));
    Plugin {
        name: name.into(),
        title: first(&[
            text(row, "displayName"),
            text(interface, "displayName"),
            row.get("interface")
                .map_or("", |own| text(own, "displayName")),
            name,
        ]),
        description: first(&[
            text(row, "description"),
            text(interface, "shortDescription"),
            text(&manifest, "description"),
        ]),
        category: text(row, "category").into(),
        author: first(&[
            &author(row),
            text(interface, "developerName"),
            &author(&manifest),
        ]),
        homepage: homepage.unwrap_or_default().into(),
        state,
    }
}

/// The folder of a plugin that comes with the list.
fn beside(market: &Market, row: &Value) -> Option<PathBuf> {
    let (kind, detail) = source(row);
    let path = match kind {
        "local" => text(detail, "path"),
        path if detail.is_string() => path,
        _ => return None,
    };
    let path = Path::new(path.strip_prefix("./").unwrap_or(path));
    let inside = path
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)));
    // A link in the list's folder could lead anywhere.
    let root = market.root.as_ref()?.canonicalize().ok()?;
    let folder = root.join(path).canonicalize().ok()?;
    (inside && folder.is_dir() && folder.starts_with(&root)).then_some(folder)
}

#[derive(Serialize)]
pub struct Plugins {
    /// Without the agent's own command nothing can be added.
    program: bool,
    plugins: Vec<Plugin>,
}

#[tauri::command]
pub async fn discover_plugins(agent: String) -> Result<Plugins, String> {
    let agent = Agent::parse(&agent)?;
    let market = market(agent).await?;
    blocking(move || {
        let installed = Installed::read(agent, &agent.dir()?.path, &market.name)?;
        let plugins = market
            .rows
            .iter()
            .filter(|row| offered(row))
            .map(|row| {
                let folder = beside(&market, row).filter(|_| agent == Agent::Codex);
                describe(row, folder.as_deref(), installed.state(text(row, "name")))
            })
            .collect();
        Ok(Plugins {
            program: agent.program().is_some(),
            plugins,
        })
    })
    .await
}

/// One thing in a plugin, with what there is to read about it.
#[derive(Debug, Default, Serialize)]
pub struct Part {
    name: String,
    /// Where `files` are, inside the plugin.
    folder: String,
    files: Vec<String>,
    /// How a server is set up. It has no file of its own.
    config: String,
}

/// What a plugin adds to the agent.
#[derive(Debug, Default, Serialize)]
pub struct Parts {
    skills: Vec<Part>,
    commands: Vec<Part>,
    agents: Vec<Part>,
    mcp: Vec<Part>,
    lsp: Vec<Part>,
    hooks: bool,
    apps: bool,
}

/// Every file of a plugin. Only JSON files come with their content.
type Files = BTreeMap<String, Vec<u8>>;

fn on_disk(root: &Path) -> Result<Files, String> {
    let mut files = Files::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(|_| "unreadable")?.flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            let kind = entry.file_type().map_err(|_| "unreadable")?;
            if kind.is_dir() {
                if name != ".git" && name != "node_modules" {
                    folders.push(path);
                }
                continue;
            }
            let Some(name) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
                continue;
            };
            let small = entry
                .metadata()
                .is_ok_and(|meta| meta.len() <= LARGEST_JSON);
            let data = if kind.is_file() && small && name.ends_with(".json") {
                fs::read(&path).unwrap_or_default()
            } else {
                Vec::new()
            };
            files.insert(name.into(), data);
            if files.len() > MOST_FILES {
                return Err("too_large".into());
            }
        }
    }
    Ok(files)
}

fn strings(value: Option<&Value>) -> Vec<String> {
    let one = |value: &Value| {
        let path = value.as_str()?.trim_start_matches("./");
        Some(path.trim_end_matches('/').to_string())
    };
    match value {
        Some(Value::Array(all)) => all.iter().filter_map(one).collect(),
        Some(value) => one(value).into_iter().collect(),
        None => Vec::new(),
    }
}

fn parts(files: &Files, row: &Value) -> Parts {
    let read = |path: &str| serde_json::from_slice::<Value>(files.get(path)?).ok();
    let manifest = [".claude-plugin/plugin.json", ".codex-plugin/plugin.json"]
        .into_iter()
        .find_map(read)
        .unwrap_or_default();
    // The list can add to what the plugin says about itself.
    let both = [&manifest, row];
    let named = |key: &str| -> Vec<String> {
        both.iter()
            .flat_map(|value| strings(value.get(key)))
            .collect()
    };
    let sorted = |found: BTreeMap<String, Part>| -> Vec<Part> {
        let named = |(name, part)| Part { name, ..part };
        found.into_iter().map(named).collect()
    };
    let last = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();

    let mut skills = BTreeMap::new();
    let mut folders = named("skills");
    folders.push("skills".into());
    for file in files.keys() {
        let Some(folder) = file.strip_suffix("SKILL.md") else {
            continue;
        };
        let folder = folder.trim_end_matches('/');
        let parent = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        if folders
            .iter()
            .any(|wanted| wanted == folder || wanted == parent)
        {
            let own = if folder.is_empty() {
                text(row, "name")
            } else {
                folder
            };
            let below = |file: &String| {
                let rest = file.strip_prefix(folder)?;
                let rest = if folder.is_empty() { rest } else { rest.strip_prefix('/')? };
                Some(rest.to_string())
            };
            skills.entry(last(own)).or_insert_with(|| Part {
                folder: folder.into(),
                files: files.keys().filter_map(below).collect(),
                ..Part::default()
            });
        }
    }
    let documents = |key: &str| {
        let mut wanted = named(key);
        if wanted.is_empty() {
            wanted.push(key.into());
        }
        let names = files.keys().filter_map(|file| {
            let name = file.strip_suffix(".md")?;
            let inside = wanted.iter().any(|path| {
                path == file
                    || file
                        .strip_prefix(path.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
            });
            let part = || Part {
                folder: file.rsplit_once('/').map_or("", |(folder, _)| folder).into(),
                files: vec![last(file)],
                ..Part::default()
            };
            (inside && last(name) != "README").then(|| (last(name), part()))
        });
        sorted(names.collect())
    };
    let servers = |default: &str, key: &str| {
        let mut found = BTreeMap::new();
        let mut take = |value: &Value| {
            let value = value.get(key).unwrap_or(value);
            for (name, setup) in value.as_object().into_iter().flatten() {
                let part = Part {
                    config: serde_json::to_string_pretty(setup).unwrap_or_default(),
                    ..Part::default()
                };
                found.insert(name.clone(), part);
            }
        };
        if let Some(file) = read(default) {
            take(&file);
        }
        for value in both {
            match value.get(key) {
                Some(found @ Value::Object(_)) => take(found),
                found => {
                    for file in strings(found).iter().filter_map(|path| read(path)) {
                        take(&file);
                    }
                }
            }
        }
        sorted(found)
    };
    Parts {
        skills: sorted(skills),
        commands: documents("commands"),
        agents: documents("agents"),
        mcp: servers(".mcp.json", "mcpServers"),
        lsp: servers(".lsp.json", "lspServers"),
        hooks: ["hooks/hooks.json", "hooks.json"]
            .iter()
            .any(|path| files.contains_key(*path))
            || both.iter().any(|value| value.get("hooks").is_some()),
        apps: manifest.get("apps").is_some(),
    }
}

/// Where on GitHub a plugin is, at the version the list names, and its folder in there.
fn on_github(row: &Value) -> Option<(Link, String)> {
    let (kind, detail) = source(row);
    let address = match kind {
        "url" | "git-subdir" => text(detail, "url"),
        "github" => text(detail, "repo"),
        // Plugins next to the list, when only the list was downloaded.
        path if detail.is_string() => {
            let mut link = link::parse(CLAUDE_REPO)?;
            link.rest = vec!["HEAD".into()];
            return Some((link, path.trim_start_matches("./").into()));
        }
        _ => return None,
    };
    let mut link = link::parse(address)?;
    let version = [text(detail, "sha"), text(detail, "ref"), "HEAD"]
        .into_iter()
        .find(|version| !version.is_empty())?;
    link.rest = vec![version.into()];
    Some((link, text(detail, "path").trim_matches(['.', '/']).into()))
}

/// A plugin that is ready to be read.
enum Content {
    Folder(PathBuf),
    Archive { bytes: Vec<u8>, folder: String },
}

impl Content {
    async fn open(market: &Market, row: &Value) -> Result<Self, String> {
        if let Some(folder) = beside(market, row) {
            return Ok(Self::Folder(folder));
        }
        let (link, folder) = on_github(row).ok_or("unknown_source")?;
        let version = link.rest[0].clone();
        let cache = || Cache::new(crate::platform::env::data_dir().join("discover-cache"));
        // A commit never changes. A branch does, so its copy is not used here.
        let fixed = version.len() == 40;
        let kept = fixed.then(|| cache().read(&link, &version)).flatten();
        let bytes = match kept {
            Some(kept) => kept.bytes,
            None => {
                let download = fetch::repository(&link).await?;
                if fixed {
                    cache().write(&link, &version, &download.bytes, &download.etag);
                }
                download.bytes
            }
        };
        Ok(Self::Archive { bytes, folder })
    }

    fn files(&self) -> Result<Files, String> {
        match self {
            Self::Folder(root) => on_disk(root),
            Self::Archive { bytes, folder } => archive::files(bytes, folder, LARGEST_JSON),
        }
    }

    fn read(&self, file: &str) -> Result<String, String> {
        const LARGEST: u64 = LONGEST_TEXT as u64;
        let data = match self {
            Self::Folder(root) => {
                // A link in the plugin could lead anywhere.
                let root = root.canonicalize().map_err(|_| "not_found")?;
                let path = root.join(file).canonicalize().map_err(|_| "not_found")?;
                if !path.starts_with(&root) || !path.is_file() {
                    return Err("not_found".into());
                }
                if fs::metadata(&path).map_err(|_| "unreadable")?.len() > LARGEST {
                    return Err("too_large".into());
                }
                fs::read(&path).map_err(|_| "unreadable")?
            }
            Self::Archive { bytes, folder } => {
                let path = if folder.is_empty() { file.into() } else { format!("{folder}/{file}") };
                archive::file(bytes, &path, LARGEST)?
            }
        };
        readable_text(&data)
    }
}

type Shown = (Agent, String, Arc<Content>);
/// The plugin on screen, so that its files are the ones that were listed.
static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

fn row<'a>(market: &'a Market, name: &str) -> Result<&'a Value, String> {
    let mut rows = market.rows.iter();
    rows.find(|row| offered(row) && text(row, "name") == name)
        .ok_or_else(|| "not_found".into())
}

#[tauri::command]
pub async fn discover_plugin_parts(agent: String, name: String) -> Result<Parts, String> {
    let agent = Agent::parse(&agent)?;
    let market = market(agent).await?;
    let row = row(&market, &name)?.clone();
    let content = Arc::new(Content::open(&market, &row).await?);
    *SHOWN.lock().unwrap() = Some((agent, name, content.clone()));
    blocking(move || Ok(parts(&content.files()?, &row))).await
}

/// The text of a file in the plugin that was looked into last.
#[tauri::command]
pub async fn discover_plugin_read(
    agent: String,
    name: String,
    file: String,
) -> Result<String, String> {
    let agent = Agent::parse(&agent)?;
    let content = match &*SHOWN.lock().unwrap() {
        Some((of, plugin, content)) if *of == agent && *plugin == name => content.clone(),
        _ => return Err("not_found".into()),
    };
    blocking(move || content.read(&file)).await
}

struct Answer {
    ok: bool,
    stdout: String,
    /// Both streams, for the user to read.
    all: String,
}

fn run(
    program: &Path,
    args: &[String],
    dir: Option<&Dir>,
    limit: Duration,
) -> Result<Answer, String> {
    let mut child = Command::new(program)
        .args(args)
        .env("PATH", programs::search_path())
        // Nobody could answer a question about a password.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("NO_COLOR", "1")
        // Modus reads the folder chosen in Settings, whatever it was started with.
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CODEX_HOME")
        .envs(dir.and_then(|dir| Some((dir.variable?, &dir.path))))
        .current_dir(home_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "no_program")?;
    fn reader(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let _ = pipe.read_to_end(&mut data);
            String::from_utf8_lossy(&data).to_string()
        })
    }
    let stdout = reader(child.stdout.take().ok_or("unreadable")?);
    let stderr = reader(child.stderr.take().ok_or("unreadable")?);
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|_| "unreadable")? {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err("too_slow".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // Something the command left running can keep the pipes open.
    let ended = Instant::now();
    let text = |reader: std::thread::JoinHandle<String>| {
        while !reader.is_finished() && ended.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let done = reader.is_finished();
        done.then(|| reader.join().unwrap_or_default())
            .unwrap_or_default()
    };
    let (stdout, stderr) = (text(stdout), text(stderr));
    let all = readable(&format!("{}\n{}", stdout.trim(), stderr.trim()));
    Ok(Answer {
        ok: status.success(),
        stdout,
        all,
    })
}

/// Without colours and cursor moves, and not longer than a screen or two.
fn readable(text: &str) -> String {
    let mut plain = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                chars.by_ref().find(|c| ('@'..='~').contains(c));
            }
        } else if c == '\n' || c == '\t' || !c.is_control() {
            plain.push(c);
        }
    }
    let plain = plain.trim();
    let start = plain.chars().count().saturating_sub(MOST_OUTPUT);
    plain.chars().skip(start).collect()
}

fn arguments(agent: Agent, dir: &Path, market: &str, name: &str, add: bool) -> Vec<String> {
    let id = format!("{name}@{market}");
    let words: Vec<&str> = match (agent, add) {
        (Agent::Claude, true) => {
            let known = json(&dir.join("plugins/known_marketplaces.json"));
            if known.is_some_and(|known| known.get(CLAUDE_MARKET).is_some()) {
                vec!["plugin", "install", &id]
            } else {
                vec!["plugin", "install", name, "--marketplace", CLAUDE_REPO]
            }
        }
        // What the plugin saved stays, so removing can be undone.
        (Agent::Claude, false) => vec!["plugin", "uninstall", &id, "--keep-data"],
        (Agent::Codex, true) => vec!["plugin", "add", &id],
        (Agent::Codex, false) => vec!["plugin", "remove", &id],
    };
    words.into_iter().map(String::from).collect()
}

/// The command as the user would type it.
#[tauri::command]
pub async fn discover_plugin_command(
    agent: String,
    name: String,
    add: bool,
) -> Result<String, String> {
    let kind = Agent::parse(&agent)?;
    let market = market(kind).await?;
    row(&market, &name)?;
    let program = if kind == Agent::Claude {
        "claude"
    } else {
        "codex"
    };
    let dir = kind.dir()?;
    let args = arguments(kind, &dir.path, &market.name, &name, add);
    let folder = dir.variable.map(|variable| {
        format!("{variable}='{}' ", dir.path.to_string_lossy().replace('\'', "'\\''"))
    });
    Ok(format!("{}{program} {}", folder.unwrap_or_default(), args.join(" ")))
}

#[derive(Serialize)]
pub struct Outcome {
    ok: bool,
    output: String,
    state: State,
}

#[tauri::command]
pub async fn discover_plugin_change(
    agent: String,
    name: String,
    add: bool,
) -> Result<Outcome, String> {
    let agent = Agent::parse(&agent)?;
    let market = market(agent).await?;
    row(&market, &name)?;
    blocking(move || {
        let program = agent.program().ok_or("no_program")?;
        let dir = agent.dir()?;
        let args = arguments(agent, &dir.path, &market.name, &name, add);
        let answer = run(&program, &args, Some(&dir), LONGEST_RUN)?;
        let installed = Installed::read(agent, &dir.path, &market.name)?;
        // The agent's own records decide, not only what the command says.
        let done = installed.own.contains(&name) == add;
        Ok(Outcome {
            ok: answer.ok && done,
            output: answer.all,
            state: installed.state(&name),
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn listed(files: &[(&str, &str)]) -> Files {
        let own = |(path, text): &(&str, &str)| (path.to_string(), text.as_bytes().to_vec());
        files.iter().map(own).collect()
    }

    #[test]
    fn a_plugin_is_taken_apart() {
        let files = listed(&[
            (
                ".claude-plugin/plugin.json",
                r#"{"skills":["./extra"],"mcpServers":{"api":{}},"commands":"./cmd/go.md"}"#,
            ),
            ("skills/one/SKILL.md", ""),
            ("skills/one/more/SKILL.md", ""),
            ("extra/two/SKILL.md", ""),
            ("other/three/SKILL.md", ""),
            ("commands/unused.md", ""),
            ("cmd/go.md", ""),
            ("agents/reviewer.md", ""),
            ("agents/README.md", ""),
            (".mcp.json", r#"{"mcpServers":{"local":{"command":"run"}}}"#),
            ("hooks/hooks.json", "{}"),
        ]);
        let found = parts(
            &files,
            &json!({ "name": "x", "lspServers": { "clangd": {} } }),
        );
        let names = |parts: &[Part]| -> Vec<String> {
            parts.iter().map(|part| part.name.clone()).collect()
        };
        assert_eq!(names(&found.skills), ["one", "two"]);
        assert_eq!(names(&found.commands), ["go"]);
        assert_eq!(names(&found.agents), ["reviewer"]);
        assert_eq!(names(&found.mcp), ["api", "local"]);
        assert_eq!(names(&found.lsp), ["clangd"]);
        assert_eq!(found.skills[0].folder, "skills/one");
        assert_eq!(found.skills[0].files, ["SKILL.md", "more/SKILL.md"]);
        assert_eq!((found.commands[0].folder.as_str(), &found.commands[0].files[..]), ("cmd", &["go.md".to_string()][..]));
        assert_eq!(found.mcp[1].config, "{\n  \"command\": \"run\"\n}");
        assert!(found.hooks && !found.apps);
        let bare = parts(
            &listed(&[("skills/a/SKILL.md", "")]),
            &json!({ "name": "x" }),
        );
        assert!(!bare.hooks && bare.mcp.is_empty());
    }

    #[test]
    fn names_and_commands_from_a_list_are_not_trusted() {
        let row = |name: &str, source: Value| json!({ "name": name, "source": source });
        assert!(offered(&row("ok-1", json!("./plugins/ok-1"))));
        assert!(!offered(&row("--config", json!("./x"))));
        assert!(!offered(&row("a b", json!("./x"))));
        assert!(!offered(&row(
            "x",
            json!({ "source": "command", "command": "rm" })
        )));
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("list/in")).unwrap();
        let market = Market {
            name: "m".into(),
            root: Some(dir.path().join("list")),
            rows: vec![],
        };
        assert!(beside(&market, &row("x", json!("./in"))).is_some());
        assert!(beside(&market, &row("x", json!("../list"))).is_none());
        std::os::unix::fs::symlink("/etc", dir.path().join("list/link")).unwrap();
        assert!(beside(&market, &row("x", json!("./link"))).is_none());
        let folder = beside(&market, &row("x", json!("./in"))).unwrap();
        let outside = dir.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("plugin.json"), r#"{"description":"private"}"#).unwrap();
        std::os::unix::fs::symlink(&outside, folder.join(".codex-plugin")).unwrap();
        let shown = describe(&row("x", json!("./in")), Some(&folder), State::No);
        assert_eq!(shown.description, "");
        assert!(beside(
            &market,
            &row("x", json!({ "source": "local", "path": "/etc" }))
        )
        .is_none());
    }

    #[test]
    fn only_files_of_the_plugin_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugin");
        fs::create_dir_all(root.join("skills/a")).unwrap();
        fs::write(root.join("skills/a/SKILL.md"), "# a").unwrap();
        fs::write(dir.path().join("secret"), "x").unwrap();
        std::os::unix::fs::symlink(dir.path().join("secret"), root.join("link.md")).unwrap();
        let bytes = archive::tests::pack(&[
            ("r/p/skills/a/SKILL.md", "# a"),
            ("r/p/link.md -> ../../secret", ""),
            ("r/secret", "x"),
        ]);
        let packed = Content::Archive { bytes, folder: "p".into() };
        for content in [Content::Folder(root), packed] {
            assert_eq!(content.read("skills/a/SKILL.md").unwrap(), "# a");
            for file in ["link.md", "../secret", "/etc/hosts", "skills", ""] {
                assert_eq!(content.read(file).unwrap_err(), "not_found", "{file}");
            }
        }
    }

    #[test]
    fn the_pinned_version_on_github_is_read() {
        let row = json!({ "name": "x", "source": {
            "source": "git-subdir", "url": "https://github.com/a/b.git", "path": "./plugins/x",
            "ref": "v1", "sha": "abc",
        } });
        let (link, folder) = on_github(&row).unwrap();
        assert_eq!((link.repo.as_str(), link.rest[0].as_str()), ("b", "abc"));
        assert_eq!(folder, "plugins/x");
        let other = json!({ "source": { "source": "url", "url": "https://gitlab.com/a/b" } });
        assert!(on_github(&other).is_none());
    }

    #[test]
    fn installed_plugins_are_told_apart() {
        let home = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = home.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            ".claude/plugins/installed_plugins.json",
            r#"{"plugins":{"a@m":[{"scope":"user"}],"b@m":[{"scope":"project"}],"c@n":[{"scope":"user"}]}}"#,
        );
        let claude = Installed::read(Agent::Claude, &home.path().join(".claude"), "m").unwrap();
        assert_eq!(
            ["a", "b", "c"].map(|name| claude.state(name)),
            [State::Yes, State::No, State::No]
        );
        write(".codex/config.toml", "[plugins.\"a@m\"]\nenabled = true\n");
        write(".codex/plugins/cache/openai-curated-remote/b/1/x", "");
        let state = || {
            let found = Installed::read(Agent::Codex, &home.path().join(".codex"), "m");
            found.unwrap().state("b")
        };
        assert_eq!(state(), State::No);
        write(".codex/auth.json", "");
        assert_eq!(state(), State::Account);
        let codex = Installed::read(Agent::Codex, &home.path().join(".codex"), "m").unwrap();
        assert_eq!(codex.state("a"), State::Yes);
        // Neither installed nor removed can be claimed from a file that makes no sense.
        write(".codex/config.toml", "[plugins");
        write(".claude/plugins/installed_plugins.json", "{");
        for (agent, dir) in [(Agent::Claude, ".claude"), (Agent::Codex, ".codex")] {
            let found = Installed::read(agent, &home.path().join(dir), "m");
            assert_eq!(found.err().unwrap(), "unknown_state");
        }
    }

    /// Reads the real lists. `cargo test --lib live_plugin_lists -- --ignored --nocapture`
    #[test]
    #[ignore = "needs Claude Code, Codex and the network"]
    fn live_plugin_lists() {
        tauri::async_runtime::block_on(live());
    }

    async fn live() {
        for agent in ["claude-code", "codex"] {
            let found = discover_plugins(agent.into()).await.unwrap();
            println!("{agent}: {} {}", found.program, found.plugins.len());
            for plugin in found.plugins.iter().take(400) {
                assert!(!plugin.title.is_empty());
                if plugin.state != State::No {
                    println!("  {} {:?}", plugin.name, plugin.state);
                }
            }
            for plugin in found.plugins.iter().step_by(23) {
                let parts = discover_plugin_parts(agent.into(), plugin.name.clone()).await;
                println!("  {}: {parts:?}", plugin.name);
            }
        }
    }

    /// Adds and removes for real, so it only runs with a throwaway home folder.
    #[test]
    #[ignore = "needs Claude Code, Codex, the network and HOME below local/sandbox"]
    fn live_plugin_change() {
        assert!(home_dir().to_string_lossy().contains("/local/sandbox/"));
        tauri::async_runtime::block_on(async {
            for (agent, name) in [("claude-code", "playground"), ("codex", "game-studio")] {
                for add in [true, true, false, false] {
                    let line = discover_plugin_command(agent.into(), name.into(), add).await;
                    let done = discover_plugin_change(agent.into(), name.into(), add).await;
                    let done = done.map(|done| (done.ok, done.state, done.output));
                    println!("{line:?}\n  {done:?}");
                }
            }
        });
    }

    #[test]
    fn a_command_has_an_end_and_readable_output() {
        let sh = Path::new("/bin/sh");
        let args = |text: &str| ["-c".to_string(), text.to_string()];
        let answer = run(
            sh,
            &args("printf '\\033[31mno\\033[0m'; exit 3"),
            None,
            LONGEST_QUESTION,
        )
        .unwrap();
        assert_eq!((answer.ok, answer.all.as_str()), (false, "no"));
        let limit = Duration::from_millis(200);
        assert_eq!(run(sh, &args("sleep 5"), None, limit).err().unwrap(), "too_slow");
    }
}
