//! Lists the plugins the makers of the agents offer, and has each agent's own command add or
//! remove them. Modus never writes the plugin files itself.
mod agents;
mod content;
mod markets;

use agents::{Agent, State, LONGEST_RUN, LONGEST_SETUP};
use content::{Content, Files};
use markets::{List, Market};
use crate::platform::tool_adapters::members::Member;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

const MANIFESTS: [&str; 11] = [
    ".claude-plugin/plugin.json",
    ".codex-plugin/plugin.json",
    ".zcode-plugin/plugin.json",
    ".github/plugin/plugin.json",
    ".plugin/plugin.json",
    ".kiro-plugin/plugin.json",
    ".grok-plugin/plugin.json",
    ".minimax-plugin/plugin.json",
    ".codebuddy-plugin/plugin.json",
    ".qoder-plugin/plugin.json",
    "plugin.json",
];

fn json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// A name goes into a command, so it has to look like one.
fn plain(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// A commit never changes. A branch or a tag can.
pub fn is_commit(version: &str) -> bool {
    version.len() == 40 && version.bytes().all(|b| b.is_ascii_hexdigit())
}

fn source(row: &Value) -> (&str, &Value) {
    let source = row.get("source").unwrap_or(&Value::Null);
    (source.as_str().unwrap_or(text(source, "source")), source)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "unreadable")?
}

/// Whether the agent's command can take a plugin from this row.
fn fits(agent: Agent, row: &Value) -> bool {
    markets::offered(row) && (agent != Agent::Grok || content::on_github(row).is_some())
}

/// A plugin by its id, in any list the agent can use.
async fn find(agent: Agent, id: &str) -> Result<(List, Market, Value), String> {
    let mut lists = agent.lists().to_vec();
    if agent == Agent::ZCode {
        lists.push(List::Claude);
    }
    let mut problem = None;
    for list in lists {
        match markets::load(list).await {
            Ok(market) => {
                if let Some(row) = market.row(id).filter(|row| fits(agent, row)).cloned() {
                    let row = match agent {
                        Agent::Grok => content::pinned(&row).await?,
                        _ => row,
                    };
                    return Ok((list, market, row));
                }
            }
            // The plugin may be in another list.
            Err(error) => problem = problem.or(Some(error)),
        }
    }
    Err(problem.unwrap_or_else(|| "not_found".into()))
}

#[derive(Serialize)]
pub struct Plugin {
    /// Names it in every other call.
    id: String,
    name: String,
    title: String,
    description: String,
    /// The same in Chinese, when the list has it.
    title_zh: String,
    description_zh: String,
    category: String,
    author: String,
    homepage: String,
    state: State,
}

fn describe(id: String, row: &Value, root: Option<&Path>, state: State) -> Plugin {
    // Codex keeps the texts in the plugin, Claude Code in the list.
    let manifest = root
        .and_then(|root| {
            let file = root.join(".codex-plugin/plugin.json").canonicalize().ok()?;
            file.starts_with(root).then(|| json(&file))?
        })
        .or_else(|| row.get("manifest").cloned())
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
    let chinese = |key: &str| row.get(key).map_or("", |all| text(all, "zh-CN"));
    // Some lists name several categories.
    let category = row.get("category").and_then(Value::as_array).and_then(|all| all.first()?.as_str());
    Plugin {
        id,
        name: name.into(),
        title_zh: chinese("displayName_i18n").into(),
        description_zh: chinese("description_i18n").into(),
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
        category: category.unwrap_or(text(row, "category")).into(),
        author: first(&[
            &author(row),
            text(interface, "developerName"),
            &author(&manifest),
        ]),
        homepage: homepage.unwrap_or_default().into(),
        state,
    }
}

#[derive(Serialize)]
pub struct Plugins {
    /// Without the agent's own command nothing can be added.
    program: bool,
    /// Only the agent itself can install, so Modus shows what there is.
    read_only: bool,
    /// An installed plugin is only known by its name, so it may not be the one in the list.
    by_name: bool,
    plugins: Vec<Plugin>,
}

#[tauri::command]
pub async fn discover_plugins(agent: String) -> Result<Plugins, String> {
    let agent = Agent::parse(&agent)?;
    let mut markets = Vec::new();
    for list in agent.lists() {
        markets.push(markets::load(*list).await?);
    }
    blocking(move || {
        let installed = agent.installed(None)?;
        // A list that names a plugin twice would offer it twice.
        let mut seen = HashSet::new();
        let rows = markets.iter().flat_map(|market| market.rows.iter().map(move |row| (market, row)));
        let plugins = rows
            .filter(|(market, row)| fits(agent, row) && seen.insert(market.id(row)))
            .map(|(market, row)| {
                let folder = content::beside(market, row).filter(|_| agent == Agent::Codex);
                let id = market.id(row);
                let state = installed.state(&id);
                describe(id, row, folder.as_deref(), state)
            })
            .collect();
        Ok(Plugins {
            program: agent.program().is_some(),
            by_name: agent.by_name(),
            read_only: agent == Agent::Codex && markets.iter().all(|market| market.root.is_none()),
            plugins,
        })
    })
    .await
}

/// An agent that can have the plugin.
#[derive(Serialize)]
pub struct Target {
    agent: &'static str,
    state: Option<State>,
    /// Why Modus cannot add it there.
    problem: Option<String>,
}

/// Every agent on this Mac whose command takes the plugin, the given one first.
#[tauri::command]
pub async fn discover_plugin_targets(agent: String, id: String) -> Result<Vec<Target>, String> {
    let first = Agent::parse(&agent)?;
    let (list, _, row) = find(first, &id).await?;
    blocking(move || {
        let others = Agent::taking(list).into_iter().filter(|agent| *agent != first);
        let mut found = Vec::new();
        for agent in [first].into_iter().chain(others) {
            let program = agent.program().is_some();
            if !fits(agent, &row) || (agent != first && !program) {
                continue;
            }
            let state = agent.installed(None).map(|installed| installed.state(&id));
            let problem = if program { state.clone().err() } else { Some("no_program".into()) };
            found.push(Target { agent: agent.id(), state: state.ok(), problem });
        }
        Ok(found)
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
    /// Instructions the agent reads by itself.
    rules: Vec<Part>,
    hooks: bool,
    apps: bool,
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

fn parts(files: &Files, row: &Value) -> Result<Parts, String> {
    let read = |path: &str| serde_json::from_slice::<Value>(files.get(path)?).ok();
    // Each agent reads another one, and any of them can name hooks.
    let mut all = Vec::new();
    for path in MANIFESTS.into_iter().filter(|path| files.contains_key(*path)) {
        all.push(read(path).ok_or("unreadable")?);
    }
    // The list can add to what the plugin says about itself.
    let all: Vec<&Value> = all.iter().chain([row]).collect();
    let named = |key: &str| -> Vec<String> {
        all.iter()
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
            wanted.push(format!("com.github.copilot/{key}"));
        }
        let names = files.keys().filter_map(|file| {
            let name = file.strip_suffix(".md")?;
            let name = name.strip_suffix(".agent").unwrap_or(name);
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
    let rules = files.keys().filter_map(|file| {
        let name = file.strip_suffix(".md").or_else(|| file.strip_suffix(".mdc"))?;
        let (folder, _) = file.rsplit_once('/').unwrap_or_default();
        let kept = matches!(folder, "rules" | "steering") || file == "POWER.md";
        let part = || Part {
            folder: folder.into(),
            files: vec![last(file)],
            ..Part::default()
        };
        kept.then(|| (last(name), part()))
    });
    let rules = sorted(rules.collect());
    let servers = |defaults: &[&str], key: &str| {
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
        for file in defaults.iter().filter_map(|path| read(path)) {
            take(&file);
        }
        for value in &all {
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
    Ok(Parts {
        skills: sorted(skills),
        commands: documents("commands"),
        agents: documents("agents"),
        mcp: servers(&[".mcp.json", "mcp.json", "mcp_config.json"], "mcpServers"),
        lsp: servers(&[".lsp.json"], "lspServers"),
        rules,
        // Missing one is worse than a notice too many, so any file that looks like it counts.
        hooks: files.keys().any(|file| {
            file.ends_with("hooks.json")
                || (file.split('/').any(|part| part == "hooks" || part == ".hooks")
                    && [".json", ".hook"].iter().any(|end| file.ends_with(end)))
        }) || all.iter().any(|value| value.get("hooks").is_some())
            || row.get("hasHooks") == Some(&Value::Bool(true)),
        apps: all.iter().any(|value| value.get("apps").is_some()),
    })
}

type Shown = (Agent, String, Arc<Content>);
/// The plugin on screen, so that its files are the ones that were listed.
static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

#[tauri::command]
pub async fn discover_plugin_parts(agent: String, id: String) -> Result<Parts, String> {
    let agent = Agent::parse(&agent)?;
    let (_, market, row) = find(agent, &id).await?;
    let content = Arc::new(Content::open(&market, &row).await?);
    *SHOWN.lock().unwrap() = Some((agent, id, content.clone()));
    blocking(move || parts(&content.files()?, &row)).await
}

/// The text of a file in the plugin that was looked into last.
#[tauri::command]
pub async fn discover_plugin_read(
    agent: String,
    id: String,
    file: String,
) -> Result<String, String> {
    let agent = Agent::parse(&agent)?;
    let content = match &*SHOWN.lock().unwrap() {
        Some((of, plugin, content)) if *of == agent && *plugin == id => content.clone(),
        _ => return Err("not_found".into()),
    };
    content.read(file).await
}

/// What to run. Removing works for every plugin the agent has, listed or not.
async fn arguments(agent: Agent, member: Option<&Member>, id: &str, add: bool) -> Result<Vec<String>, String> {
    let row = if add {
        let (_, market, row) = find(agent, id).await?;
        // Its command would change the ChatGPT account, and may find another plugin with the name.
        if agent == Agent::Codex && market.root.is_none() {
            return Err("read_only".into());
        }
        Some(row)
    } else {
        None
    };
    if !agents::well_formed(agent, id) {
        return Err("not_found".into());
    }
    agent.arguments(&agent.dir()?.path, member, id, row.as_ref())
}

/// The command as the user would type it.
#[tauri::command]
pub async fn discover_plugin_command(
    agent: String,
    id: String,
    add: bool,
) -> Result<String, String> {
    let (agent, member) = Agent::with_member(&agent)?;
    let args = arguments(agent, member.as_ref(), &id, add).await?;
    blocking(move || Ok(agents::line(agent.program().as_ref(), agent, &agent.dir()?, &args))).await
}

#[derive(Serialize)]
pub struct Outcome {
    ok: bool,
    output: String,
    state: State,
}

/// `line` is the command the user agreed to. Should it be another one by now, for example because
/// the folder of the agent or the version changed, nothing runs.
#[tauri::command]
pub async fn discover_plugin_change(
    agent: String,
    id: String,
    add: bool,
    line: String,
) -> Result<Outcome, String> {
    let (agent, member) = Agent::with_member(&agent)?;
    let args = arguments(agent, member.as_ref(), &id, add).await?;
    blocking(move || {
        let program = agent.program().ok_or("no_program")?;
        let dir = agent.dir()?;
        if agents::line(Some(&program), agent, &dir, &args) != line {
            return Err("command_changed".into());
        }
        let state = agent.installed(member.as_ref())?.state(&id);
        if add && state == State::Yes && agent.by_name() {
            // Perhaps another plugin with the name, so it must not look like a success.
            return Err("name_taken".into());
        }
        if add && state == State::Yes {
            return Ok(Outcome { ok: true, output: String::new(), state });
        }
        if !add && state != State::Yes {
            return Err("not_installed".into());
        }
        let answer = agents::run(&program, &args, Some(&dir), LONGEST_RUN)?;
        // The agent's own records decide, not only what the command says.
        let state = agent.installed(member.as_ref())?.state(&id);
        Ok(Outcome {
            ok: answer.ok && (state == State::Yes) == add,
            output: answer.all,
            state,
        })
    })
    .await
}

fn setup_line(agent: Agent) -> Option<String> {
    Some(format!("brew {}", agent.setup()?.join(" ")))
}

/// The command that installs the agent's command line. `None` without Homebrew.
#[tauri::command]
pub async fn discover_cli_command(agent: String) -> Result<Option<String>, String> {
    let agent = Agent::parse(&agent)?;
    blocking(move || Ok(agents::homebrew().and_then(|_| setup_line(agent)))).await
}

#[derive(Serialize)]
pub struct Setup {
    ok: bool,
    output: String,
}

/// `line` is the command the user agreed to.
#[tauri::command]
pub async fn discover_cli_install(agent: String, line: String) -> Result<Setup, String> {
    let agent = Agent::parse(&agent)?;
    blocking(move || {
        let args = agent.setup().ok_or("not_found")?;
        if setup_line(agent).as_ref() != Some(&line) {
            return Err("command_changed".into());
        }
        if agent.program().is_some() {
            return Ok(Setup { ok: true, output: String::new() });
        }
        let homebrew = agents::homebrew().ok_or("no_program")?;
        let answer = agents::run(&homebrew, &args, None, LONGEST_SETUP)?;
        // What counts is that Modus can use it now.
        Ok(Setup { ok: agent.program().is_some(), output: answer.all })
    })
    .await
}

/// Tells by its id whether Modus can remove a plugin of the agent.
pub fn removable_plugins(agent: &str) -> impl Fn(&str) -> bool {
    let agent = Agent::parse(agent).ok().filter(|agent| agent.dir().is_ok());
    move |id| agent.is_some_and(|agent| agents::well_formed(agent, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::env::home_dir;
    use serde_json::json;

    fn listed(files: &[(&str, &str)]) -> Files {
        let own = |(path, text): &(&str, &str)| (path.to_string(), text.as_bytes().to_vec());
        files.iter().map(own).collect()
    }

    #[test]
    fn only_kiro_gets_its_command_line_from_homebrew() {
        assert_eq!(setup_line(Agent::Kiro).unwrap(), "brew install --cask kiro-cli");
        assert_eq!(setup_line(Agent::Grok), None);
        let run = |agent: &str, line: &str| {
            tauri::async_runtime::block_on(discover_cli_install(agent.into(), line.into())).err()
        };
        assert_eq!(run("kiro", "brew install --cask other").unwrap(), "command_changed");
        assert_eq!(run("cursor", "brew install --cask grok-build").unwrap(), "not_found");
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
        )
        .unwrap();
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
        )
        .unwrap();
        assert!(!bare.hooks && bare.mcp.is_empty());
        // Any manifest can name hooks, and one that makes no sense could.
        let two = |second: &str| parts(&listed(&[(".claude-plugin/plugin.json", "{}"), (".codex-plugin/plugin.json", second)]), &json!({}));
        assert!(two(r#"{"hooks":"./scripts/events.json"}"#).unwrap().hooks);
        assert_eq!(two("").err().unwrap(), "unreadable");
    }

    #[test]
    fn names_and_commands_from_a_list_are_not_trusted() {
        let row = |name: &str, source: Value| json!({ "name": name, "source": source });
        assert!(markets::offered(&row("ok-1", json!("./plugins/ok-1"))));
        assert!(!markets::offered(&row("--config", json!("./x"))));
        assert!(!markets::offered(&row("a b", json!("./x"))));
        assert!(!markets::offered(&row(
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
        assert!(content::beside(&market, &row("x", json!("./in"))).is_some());
        assert!(content::beside(&market, &row("x", json!("../list"))).is_none());
        std::os::unix::fs::symlink("/etc", dir.path().join("list/link")).unwrap();
        assert!(content::beside(&market, &row("x", json!("./link"))).is_none());
        let folder = content::beside(&market, &row("x", json!("./in"))).unwrap();
        let outside = dir.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("plugin.json"), r#"{"description":"private"}"#).unwrap();
        std::os::unix::fs::symlink(&outside, folder.join(".codex-plugin")).unwrap();
        let shown = describe("x@m".into(), &row("x", json!("./in")), Some(&folder), State::No);
        assert_eq!(shown.description, "");
        assert!(content::beside(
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
        let bytes = crate::domains::discover::archive::tests::pack(&[
            ("r/p/skills/a/SKILL.md", "# a"),
            ("r/p/link.md -> ../../secret", ""),
            ("r/secret", "x"),
        ]);
        let packed = Content::Archive { bytes, folder: "p".into() };
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let plain = zip::write::SimpleFileOptions::default();
        for (name, text) in [("p/skills/a/SKILL.md", "# a"), ("p/.mcp.json", "{}"), ("secret", "x"), ("p/../../out.json", "{}")] {
            zip.start_file(name, plain).unwrap();
            std::io::Write::write_all(&mut zip, text.as_bytes()).unwrap();
        }
        zip.add_symlink("p/link.md", "../secret", plain).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let zipped = Content::Package { bytes, folder: "p".into() };
        let files = zipped.files().unwrap();
        assert_eq!(files.keys().collect::<Vec<_>>(), [".mcp.json", "skills/a/SKILL.md"]);
        assert_eq!(files[".mcp.json"], b"{}");
        for content in [Content::Folder(root), packed, zipped].map(Arc::new) {
            let read = |file: &str| tauri::async_runtime::block_on(content.clone().read(file.into()));
            assert_eq!(read("skills/a/SKILL.md").unwrap(), "# a");
            for file in ["link.md", "../secret", "/etc/hosts", "skills", ""] {
                assert_eq!(read(file).unwrap_err(), "not_found", "{file}");
            }
        }
    }

    #[test]
    fn the_pinned_version_on_github_is_read() {
        let row = json!({ "name": "x", "source": {
            "source": "git-subdir", "url": "https://github.com/a/b.git", "path": "./plugins/x",
            "ref": "v1", "sha": "abc",
        } });
        let (link, folder) = content::on_github(&row).unwrap();
        assert_eq!((link.repo.as_str(), link.rest[0].as_str()), ("b", "abc"));
        assert_eq!(folder, "plugins/x");
        let other = json!({ "source": { "source": "url", "url": "https://gitlab.com/a/b" } });
        assert!(content::on_github(&other).is_none());
    }

    /// Reads the real lists. `cargo test --lib live_plugin_lists -- --ignored --nocapture`
    #[test]
    #[ignore = "needs Claude Code, Codex and the network"]
    fn live_plugin_lists() {
        tauri::async_runtime::block_on(live());
    }

    async fn live() {
        let ids = ["claude-code", "codex", "zcode", "kiro", "cursor", "antigravity-2", "github-copilot", "minimax-code"];
        for agent in ids {
            let found = match discover_plugins(agent.into()).await {
                Ok(found) => found,
                Err(error) => {
                    println!("{agent}: {error}");
                    continue;
                }
            };
            let has = |state: State| found.plugins.iter().filter(|plugin| plugin.state == state).count();
            println!("{agent}: {} {}, has {}", found.program, found.plugins.len(), has(State::Yes));
            assert!(found.plugins.iter().all(|plugin| !plugin.title.is_empty()));
            for plugin in found.plugins.iter().step_by(found.plugins.len() / 3 + 1) {
                let parts = discover_plugin_parts(agent.into(), plugin.id.clone()).await;
                let parts = parts.map(|found| {
                    let count = [&found.skills, &found.commands, &found.agents, &found.mcp, &found.rules];
                    (count.map(Vec::len), found.hooks)
                });
                println!("  {}: {parts:?}", plugin.id);
            }
        }
    }

    /// Adds and removes for real, so it only runs with a throwaway home folder.
    #[test]
    #[ignore = "needs the agents, the network and HOME below local/sandbox"]
    fn live_plugin_change() {
        assert!(home_dir().to_string_lossy().contains("/local/sandbox/"));
        tauri::async_runtime::block_on(async {
            for (agent, id) in [
                ("claude-code", "playground@claude-plugins-official"),
                ("zcode", "apify@zcode-plugins-official"),
                ("zcode", "commit-commands@claude-plugins-official"),
                ("kiro", "figma"),
                ("cursor", "commit-commands@claude-plugins-official"),
                ("github-copilot", "adobe-illustrator@awesome-copilot"),
            ] {
                for add in [true, false] {
                    let line = discover_plugin_command(agent.into(), id.into(), add).await;
                    let other = discover_plugin_change(agent.into(), id.into(), add, "x".into()).await;
                    assert_eq!(other.err().unwrap(), "command_changed");
                    let done = discover_plugin_change(agent.into(), id.into(), add, line.clone().unwrap()).await;
                    println!("{line:?}\n  {:?}", done.as_ref().map(|done| (done.ok, done.state, &done.output)));
                    assert!(done.unwrap().ok);
                }
                let line = discover_plugin_command(agent.into(), id.into(), false).await.unwrap();
                let again = discover_plugin_change(agent.into(), id.into(), false, line).await;
                assert_eq!(again.err().unwrap(), "not_installed");
            }
        });
    }

    /// Removes everything these agents have, so it only runs with a throwaway home folder.
    #[test]
    #[ignore = "needs the agents with plugins of their own, and HOME below local/sandbox"]
    fn live_plugin_removal() {
        assert!(home_dir().to_string_lossy().contains("/local/sandbox/"));
        tauri::async_runtime::block_on(async {
            for agent in ["openclaw", "hermes-agent", "pi-agent", "deepseek-harness"] {
                let ids = crate::domains::agents::installed_plugins(agent, None).unwrap();
                assert!(!ids.is_empty(), "{agent}");
                for id in ids {
                    let line = discover_plugin_command(agent.into(), id.clone(), false).await.unwrap();
                    let done = discover_plugin_change(agent.into(), id.clone(), false, line.clone()).await;
                    println!("{line}\n  {:?}", done.as_ref().map(|done| (done.ok, done.state, &done.output)));
                    assert!(done.unwrap().ok);
                    let again = discover_plugin_change(agent.into(), id, false, line).await;
                    assert_eq!(again.err().unwrap(), "not_installed");
                }
            }
        });
    }
}
