// Purpose: Apply Codex's own loading rules to the files on disk.
//! Checked against codex-cli 0.179.0 with an isolated home. Codex stops at the repository root
//! and lists same-name skills side by side.

use super::places::Places;
use super::projects::{gone, inside, Project};
use super::sources::{self, document, entries, item, link_target, real, tokens, toml_file};
use super::{
    hooks, AgentContext, ContextItem, Hook, LoadState, Origin, PluginSummary, Reason, Section,
    UnknownReason, UnknownSource,
};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use toml::Value;

const DOC_LIMIT: usize = 32 * 1024;
/// Codex gives the list about 2% of the context window. It stopped near this many characters.
const LIST_LIMIT: usize = 21_000;
const SKILL_DEPTH: usize = 6;
const MANAGED_DIR: &str = "/etc/codex";
/// Plugins installed in the ChatGPT account. Codex keeps the installed ones here and removes the
/// rest, but loads them only while signed in.
const REMOTE_MARKETS: [&str; 6] = [
    "openai-curated-remote",
    "created-by-me-remote",
    "workspace-directory",
    "workspace-shared-with-me",
    "workspace-shared-with-me-private",
    "workspace-shared-with-me-unlisted",
];
/// Bundled plugins Codex leaves out when the account has its own copy.
const REPLACED_BY_REMOTE: [&str; 2] = ["sites", "visualize"];

pub(super) fn inspect(
    home: &Path,
    shared: &Path,
    project: Option<&Project>,
    places: &Places,
) -> AgentContext {
    let mut context = AgentContext::default();
    let config_path = places.at(home.join(".codex/config.toml"));
    let config = toml_file(&config_path).unwrap_or_else(|()| {
        for section in [
            Section::Rules,
            Section::Skills,
            Section::Mcp,
            Section::Hooks,
        ] {
            unreadable(&mut context, section, &config_path);
        }
        None
    });
    let config = config.unwrap_or(Value::Table(Default::default()));
    rules(home, project, &config, places, &mut context);
    let (plugins, unused) = plugins(home, &config, places, &mut context);
    context.hooks = Some(hooks(
        home,
        project,
        &config,
        &config_path,
        &plugins,
        &mut context,
    ));
    skills(
        home,
        shared,
        project,
        &config,
        &plugins,
        places,
        &mut context,
    );
    mcp(
        home,
        project,
        &config,
        (&config, &config_path),
        &plugins,
        &mut context,
    );
    if !unused.is_empty() {
        let mut found = AgentContext::default();
        skills(home, shared, None, &config, &unused, places, &mut found);
        context.add_unused(found);
    }
    // One at a time and without the user's servers, because one name hides another.
    let empty = Value::Table(Default::default());
    for plugin in unused.chunks(1) {
        let mut found = AgentContext::default();
        mcp(
            home,
            None,
            &empty,
            (&empty, &config_path),
            plugin,
            &mut found,
        );
        context.add_unused(found);
    }
    if Path::new(MANAGED_DIR).exists() {
        for section in [
            Section::Rules,
            Section::Skills,
            Section::Mcp,
            Section::Hooks,
        ] {
            context.unsure(section, UnknownReason::ManagedSettings);
        }
    }
    context
}

fn unreadable(context: &mut AgentContext, section: Section, path: &Path) {
    context.unknown.push(UnknownSource {
        section,
        reason: UnknownReason::ConfigUnreadable,
        count: None,
        names: Vec::new(),
        path: Some(path.to_string_lossy().to_string()),
    });
}

fn at<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().try_fold(value, |value, key| value.get(key))
}

fn is(value: &Value, keys: &[&str], expected: bool) -> bool {
    at(value, keys).and_then(Value::as_bool) == Some(expected)
}

// ── Rules ──────────────────────────────────────────────────────────

fn rules(
    home: &Path,
    project: Option<&Project>,
    config: &Value,
    places: &Places,
    context: &mut AgentContext,
) {
    let filled = |path: &Path| sources::text(path).filter(|text| !text.trim().is_empty());
    let mut used = false;
    for name in ["AGENTS.override.md", "AGENTS.md"] {
        let path = places.at(home.join(".codex")).join(name);
        let Some(text) = filled(&path) else { continue };
        let mut entry = item(name, &path, Origin::Personal);
        entry.link_target = link_target(&path);
        if used {
            entry = entry.blocked(Reason::OverridePresent);
        } else {
            entry.tokens = Some(tokens(&text));
        }
        used = true;
        context.rules.push(entry);
    }
    if let Some(path) = &places.rule_file {
        let listed = context.rules.iter().any(|known| Path::new(&known.path) == path);
        if let Some(text) = filled(path).filter(|_| !listed) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let mut entry = item(name, path, Origin::Personal);
            entry.link_target = link_target(path);
            entry.tokens = Some(tokens(&text));
            context.rules.push(entry);
        }
    }

    let Some(project) = project else { return };
    if let Some(root) = &project.git_root {
        let mut above: Vec<&Path> = root
            .ancestors()
            .skip(1)
            .take_while(|dir| *dir != home && dir.parent().is_some())
            .collect();
        above.reverse();
        for dir in above {
            let path = dir.join("AGENTS.md");
            if filled(&path).is_some() {
                context.rules.push(
                    item("AGENTS.md", &path, Origin::Parent).blocked(Reason::AboveRepository),
                );
            }
        }
    }

    let mut names = vec!["AGENTS.override.md".to_string(), "AGENTS.md".to_string()];
    names.extend(
        at(config, &["project_doc_fallback_filenames"])
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|name| name.as_str().map(str::to_string)),
    );
    let mut left = at(config, &["project_doc_max_bytes"])
        .and_then(Value::as_integer)
        .map_or(DOC_LIMIT, |limit| limit.max(0) as usize);
    let mut folders = project.in_repository();
    folders.reverse();
    for dir in folders {
        // The first file that exists speaks for the folder, even when it is empty.
        let mut found = names
            .iter()
            .map(|name| (name, dir.join(name)))
            .filter(|(_, path)| path.is_file());
        let Some((name, path)) = found.next() else {
            continue;
        };
        if let Some(text) = filled(&path) {
            let mut entry = item(name, &path, Origin::Project);
            entry.link_target = link_target(&path);
            if left == 0 {
                entry = entry.blocked(Reason::SizeLimit);
            } else if text.len() > left {
                entry.reason = Some(Reason::Truncated);
                entry.tokens = Some(tokens(&String::from_utf8_lossy(&text.as_bytes()[..left])));
                left = 0;
            } else {
                entry.tokens = Some(tokens(&text));
                left -= text.len();
            }
            context.rules.push(entry);
        }
        if name == "AGENTS.override.md" {
            for (name, path) in found.filter(|(name, _)| *name == "AGENTS.md") {
                context
                    .rules
                    .push(item(name, &path, Origin::Project).blocked(Reason::OverridePresent));
            }
        }
    }
}

// ── Plugins ────────────────────────────────────────────────────────

struct Plugin {
    /// Codex puts this in front of each skill's name.
    id: String,
    name: String,
    root: PathBuf,
    manifest: serde_json::Value,
}

impl Plugin {
    /// Reads the newest version in the plugin's cache folder.
    fn open(id: &str, folder: &Path) -> Option<Self> {
        let root = entries(folder)
            .into_iter()
            .filter(|(version, path)| !version.starts_with('.') && path.is_dir())
            .max_by_key(|(_, path)| fs::metadata(path).and_then(|meta| meta.modified()).ok())?
            .1;
        let manifest = sources::json(&root.join(".codex-plugin/plugin.json"))
            .ok()
            .flatten()
            .unwrap_or_default();
        let name = manifest
            .get("interface")
            .and_then(|interface| interface.get("displayName")?.as_str())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(id);
        let name = hooks::name(name);
        Some(Self {
            id: id.to_string(),
            name,
            root,
            manifest,
        })
    }

    fn summary(&self, market: Option<&str>, enabled: bool) -> PluginSummary {
        let apps = self
            .manifest
            .get("apps")
            .and_then(|path| sources::json(&inside(&self.root, path.as_str()?)?).ok()?)
            .and_then(|file| Some(file.get("apps")?.as_object()?.len()));
        PluginSummary {
            id: market.map(|market| format!("{}@{market}", self.id)),
            name: self.name.clone(),
            path: self.root.to_string_lossy().to_string(),
            enabled: Some(enabled),
            apps: apps.unwrap_or(0),
            own: false,
            missing: None,
        }
    }
}

/// Those in use, then those that are off.
fn plugins(
    home: &Path,
    config: &Value,
    places: &Places,
    context: &mut AgentContext,
) -> (Vec<Plugin>, Vec<Plugin>) {
    let cache = places.at(home.join(".codex/plugins/cache"));
    let remote: Vec<Plugin> = REMOTE_MARKETS
        .iter()
        .flat_map(|market| entries(&cache.join(market)))
        .filter(|(name, _)| !name.starts_with('.'))
        .filter_map(|(name, folder)| Plugin::open(&name, &folder))
        .collect();
    // Only its presence matters. The file holds credentials and is never read.
    let signed_in = places.at(home.join(".codex/auth.json")).is_file();
    let mut plugins = Vec::new();
    let mut unused = Vec::new();
    let mut summaries = Vec::new();
    for (id, plugin) in at(config, &["plugins"])
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
    {
        let Some((name, market)) = id.rsplit_once('@') else {
            continue;
        };
        let replaced = signed_in
            && market == "openai-bundled"
            && REPLACED_BY_REMOTE.contains(&name)
            && remote.iter().any(|plugin| plugin.id == name);
        if replaced || REMOTE_MARKETS.contains(&market) {
            continue;
        }
        let enabled = !is(plugin, &["enabled"], false);
        let folder = cache.join(market).join(name);
        let Some(found) = Plugin::open(name, &folder) else {
            // Codex fills its cache again from a source that is still there.
            let local = at(config, &["marketplaces", market])
                .filter(|market| market.get("source_type").and_then(Value::as_str) == Some("local"));
            let source = local.and_then(|market| market.get("source")?.as_str()).map(Path::new);
            if let Some(source) = source.filter(|source| enabled && gone(home, source) && gone(home, &folder)) {
                let summary = PluginSummary {
                    id: Some(id.clone()),
                    name: hooks::name(name),
                    path: folder.to_string_lossy().to_string(),
                    enabled: Some(true),
                    apps: 0,
                    own: false,
                    missing: None,
                };
                summaries.push(summary.needs(source));
            }
            continue;
        };
        summaries.push(found.summary(Some(market).filter(|market| *market != "openai-bundled"), enabled));
        if enabled {
            plugins.push(found);
        } else {
            unused.push(found);
        }
    }
    if signed_in {
        summaries.extend(remote.iter().map(|plugin| plugin.summary(None, true)));
        plugins.extend(remote);
    } else if !remote.is_empty() {
        context.unknown.push(UnknownSource {
            section: Section::Plugins,
            reason: UnknownReason::AccountPlugins,
            count: Some(remote.len()),
            names: remote.into_iter().map(|plugin| plugin.name).collect(),
            path: None,
        });
    }
    summaries.sort_by_key(|plugin| plugin.name.to_lowercase());
    context.plugins = Some(summaries);
    (plugins, unused)
}

// ── Hooks ──────────────────────────────────────────────────────────

fn hooks(
    home: &Path,
    project: Option<&Project>,
    config: &Value,
    config_path: &Path,
    plugins: &[Plugin],
    context: &mut AgentContext,
) -> Vec<Hook> {
    let turned_off = is(config, &["features", "hooks"], false);
    let state = at(config, &["hooks", "state"]).and_then(Value::as_table);
    let mut found = Vec::new();
    let mut read = |value: serde_json::Value, source: hooks::Source| {
        let mut rows = Vec::new();
        for (event, groups) in value.as_object().into_iter().flatten() {
            for (group_index, group) in groups.as_array().into_iter().flatten().enumerate() {
                let handlers = group.get("hooks").and_then(|value| value.as_array());
                for (index, handler) in handlers.into_iter().flatten().enumerate() {
                    if rows.len() >= hooks::MOST {
                        break;
                    }

                    let matcher = group.get("matcher");
                    let one =
                        serde_json::json!({ event: [{ "matcher": matcher, "hooks": [handler] }] });
                    // Codex asks once for each command, and writes the answer under this name.
                    let place = format!("{}:{group_index}:{index}", snake_case(event));
                    let answer = [source.path.to_path_buf(), real(source.path)]
                        .iter()
                        .find_map(|path| state?.get(&format!("{}:{place}", path.display())));
                    let mut hook = hooks::collect(&one, hooks::Shape::Events, &source);
                    for hook in &mut hook {
                        let place = source.section.as_ref().map(|section| {
                            let group = section.key(event).index(group_index);
                            group.key("hooks").index(index)
                        });
                        hook.written.iter_mut().for_each(|entry| entry.place = place.clone());
                        let off = answer.is_some_and(|answer| is(answer, &["enabled"], false));
                        let approved = answer
                            .and_then(|answer| answer.get("trusted_hash")?.as_str())
                            .is_some_and(|hash| !hash.is_empty());
                        if turned_off || off {
                            hooks::turn_off(hook);
                        } else if hook.state != LoadState::Blocked
                            && source.plugin.is_none()
                            && !approved
                        {
                            hook.state = LoadState::Blocked;
                            hook.reason = Some(Reason::NeedsApproval);
                        }
                    }
                    rows.extend(hook);
                }
            }
        }
        found.extend(rows);
    };

    let own = config_path.parent().unwrap_or(home).to_path_buf();
    let mut dirs = vec![(own, Origin::Personal, None)];
    if let Some(project) = project {
        let root = project.git_root.as_deref().unwrap_or(&project.cwd);
        if root != home {
            let trusted = trusted(project, config);
            let gate = (!trusted).then_some(Reason::Untrusted);
            dirs.push((root.join(".codex"), Origin::Project, gate));
        }
    }
    for (dir, origin, gate) in dirs {
        let source = |path| {
            let source = hooks::Source::new(home, path, origin, project).gate(gate);
            match origin {
                Origin::Personal => source.owned("hooks"),
                _ => source,
            }
        };
        let path = dir.join("hooks.json");
        match sources::json(&path) {
            Ok(Some(value)) => read(
                value.get("hooks").cloned().unwrap_or_default(),
                source(&path),
            ),
            Ok(None) => {}
            Err(()) => unreadable(context, Section::Hooks, &path),
        }
        let path = match origin {
            Origin::Personal => config_path.to_path_buf(),
            _ => dir.join("config.toml"),
        };
        let listed = match toml_file(&path) {
            Ok(Some(file)) => file.get("hooks").cloned(),
            _ => None,
        };
        if let Some(value) = listed.and_then(|value| serde_json::to_value(value).ok()) {
            read(
                value,
                source(&path),
            );
        }
    }
    for plugin in plugins {
        let named = plugin.manifest.get("hooks").and_then(|path| path.as_str());
        let Some(path) = inside(&plugin.root, named.unwrap_or("hooks/hooks.json")) else {
            continue;
        };
        if let Ok(Some(value)) = sources::json(&path) {
            let source = hooks::Source::new(home, &path, Origin::Plugin, project)
                .plugin(&plugin.name, &plugin.root)
                .gate(Some(Reason::AsksFirst));
            read(value.get("hooks").cloned().unwrap_or_default(), source);
        }
    }
    hooks::arranged(found)
}

fn snake_case(event: &str) -> String {
    let mut name = String::new();
    for ch in event.chars() {
        if ch.is_ascii_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(ch.to_ascii_lowercase());
    }
    name
}

fn trusted(project: &Project, config: &Value) -> bool {
    project.keys().iter().any(|key| {
        at(config, &["projects", key, "trust_level"]).and_then(Value::as_str) == Some("trusted")
    })
}

// ── Skills ─────────────────────────────────────────────────────────

struct Skills<'a> {
    switches: Vec<(Option<PathBuf>, Option<String>, bool)>,
    with_descriptions: bool,
    seen: HashSet<PathBuf>,
    characters: usize,
    items: &'a mut Vec<ContextItem>,
}

impl Skills<'_> {
    fn add_directory(&mut self, dir: &Path, origin: Origin, plugin: Option<&Plugin>, depth: usize) {
        for (name, path) in entries(dir) {
            if name.starts_with('.') {
                continue;
            }
            if path.is_symlink() && !path.exists() {
                self.items
                    .push(item(name, &path, origin).blocked(Reason::BrokenLink));
                continue;
            }
            if !path.is_dir() {
                continue;
            }
            self.add(&name, &path, origin, plugin);
            // Codex keeps looking below a folder that is itself a skill.
            if depth > 0 {
                self.add_directory(&path, origin, plugin, depth - 1);
            }
        }
    }

    fn add(&mut self, folder: &str, dir: &Path, origin: Origin, plugin: Option<&Plugin>) {
        let file = dir.join("SKILL.md");
        let Some(text) = sources::text(&file) else {
            return;
        };
        if !self.seen.insert(real(&file)) {
            return;
        }
        let parsed = document(&text);
        let name = parsed.text("name");
        let mut entry = item(if name.is_empty() { folder } else { &name }, &file, origin);
        entry.description = parsed.text("description");
        entry.link_target = link_target(dir);
        entry.plugin = plugin.map(|plugin| plugin.name.clone());
        if entry.description.is_empty() {
            self.items.push(entry.blocked(Reason::MissingHeader));
            return;
        }
        if self.turned_off(&file, &entry.name) {
            self.items.push(entry.blocked(Reason::TurnedOff));
            return;
        }
        if manual(dir) {
            entry.state = LoadState::Manual;
        } else {
            let prefix = plugin
                .map(|plugin| format!("{}:", plugin.id))
                .unwrap_or_default();
            let mut line = format!("- {prefix}{}: (file: {})\n", entry.name, entry.path);
            if self.with_descriptions {
                line.push_str(&entry.description);
            }
            self.characters += line.chars().count();
            entry.tokens = Some(tokens(&line));
        }
        self.items.push(entry);
    }

    /// The last matching entry wins, by file or by name.
    fn turned_off(&self, file: &Path, name: &str) -> bool {
        self.switches
            .iter()
            .rev()
            .find(|(path, by_name, _)| {
                path.as_deref()
                    .is_some_and(|path| path == file || real(path) == real(file))
                    || by_name.as_deref() == Some(name)
            })
            .is_some_and(|(_, _, enabled)| !enabled)
    }
}

fn manual(dir: &Path) -> bool {
    sources::text(&dir.join("agents/openai.yaml"))
        .and_then(|text| serde_yaml::from_str::<serde_yaml::Value>(&text).ok())
        .and_then(|value| {
            value
                .get("policy")?
                .get("allow_implicit_invocation")?
                .as_bool()
        })
        == Some(false)
}

fn skills(
    home: &Path,
    shared: &Path,
    project: Option<&Project>,
    config: &Value,
    plugins: &[Plugin],
    places: &Places,
    context: &mut AgentContext,
) {
    let switches = at(config, &["skills", "config"])
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            Some((
                at(entry, &["path"])
                    .and_then(Value::as_str)
                    .map(PathBuf::from),
                at(entry, &["name"])
                    .and_then(Value::as_str)
                    .map(str::to_string),
                at(entry, &["enabled"])?.as_bool()?,
            ))
        })
        .collect();
    let mut items = Vec::new();
    let mut skills = Skills {
        switches,
        with_descriptions: is(config, &["features", "omit_skill_descriptions"], false),
        seen: HashSet::new(),
        characters: 0,
        items: &mut items,
    };
    if let Some(project) = project {
        for dir in project
            .in_repository()
            .into_iter()
            .filter(|dir| *dir != home)
        {
            for name in [".agents/skills", ".codex/skills"] {
                skills.add_directory(&dir.join(name), project.origin(dir), None, SKILL_DEPTH);
            }
        }
    }
    let own = places.at(home.join(".codex/skills"));
    if places.reads_shared != Some(false) {
        skills.add_directory(shared, Origin::Shared, None, SKILL_DEPTH);
    }
    skills.add_directory(&own, Origin::Personal, None, SKILL_DEPTH);
    for plugin in plugins {
        let dir = plugin
            .manifest
            .get("skills")
            .and_then(|value| value.as_str())
            .unwrap_or("skills");
        if let Some(dir) = inside(&plugin.root, dir) {
            skills.add_directory(&dir, Origin::Plugin, Some(plugin), SKILL_DEPTH);
        }
    }
    if !is(config, &["skills", "bundled", "enabled"], false) {
        skills.add_directory(&own.join(".system"), Origin::Builtin, None, SKILL_DEPTH);
    }
    if places.reads_shared == Some(false) {
        let before = skills.items.len();
        skills.add_directory(shared, Origin::Shared, None, SKILL_DEPTH);
        for entry in skills.items.split_off(before) {
            skills.items.push(entry.blocked(Reason::SharedNotRead));
        }
    }
    context.skill_list_full = skills.characters > LIST_LIMIT;
    context.skills = items;
}

// ── MCP ────────────────────────────────────────────────────────────

fn mcp(
    home: &Path,
    project: Option<&Project>,
    config: &Value,
    (servers, servers_path): (&Value, &Path),
    plugins: &[Plugin],
    context: &mut AgentContext,
) {
    struct Server {
        path: PathBuf,
        origin: Origin,
        plugin: Option<String>,
        enabled: bool,
        definition: serde_json::Value,
    }
    let mut found: BTreeMap<String, Server> = BTreeMap::new();
    for plugin in plugins {
        let declared = plugin.manifest.get("mcpServers");
        let named = declared.and_then(|value| value.as_str());
        let Some(path) = inside(&plugin.root, named.unwrap_or(".mcp.json")) else {
            continue;
        };
        let file = sources::json(&path).ok().flatten().unwrap_or_default();
        let servers = declared
            .and_then(|value| value.as_object())
            .or_else(|| file.get("mcpServers").unwrap_or(&file).as_object());
        for (name, server) in servers.into_iter().flatten() {
            found.entry(name.clone()).or_insert(Server {
                path: path.clone(),
                origin: Origin::Plugin,
                plugin: Some(plugin.name.clone()),
                enabled: true,
                definition: server.clone(),
            });
        }
    }

    // Nearer files change single fields, so a later layer only takes over what it sets.
    let mut layer = |config: &Value, path: &Path, origin: Origin| {
        let servers = at(config, &["mcp_servers"]).and_then(Value::as_table);
        for (name, server) in servers.into_iter().flatten() {
            let enabled = at(server, &["enabled"]).and_then(Value::as_bool);
            let defines = server.get("command").is_some() || server.get("url").is_some();
            match found.get_mut(name) {
                Some(known) if !defines => known.enabled = enabled.unwrap_or(known.enabled),
                _ => {
                    let before = found
                        .get(name)
                        .filter(|known| known.plugin.is_none())
                        .is_none_or(|known| known.enabled);
                    found.insert(
                        name.clone(),
                        Server {
                            path: path.to_path_buf(),
                            origin,
                            plugin: None,
                            enabled: enabled.unwrap_or(before),
                            definition: serde_json::to_value(server).unwrap_or_default(),
                        },
                    );
                }
            }
        }
    };
    layer(servers, servers_path, Origin::Personal);

    let mut untrusted = Vec::new();
    if let Some(project) = project {
        let trusted = trusted(project, config);
        let mut folders = project.in_repository();
        folders.reverse();
        for dir in folders.into_iter().filter(|dir| *dir != home) {
            let path = dir.join(".codex/config.toml");
            match toml_file(&path) {
                Ok(Some(config)) if trusted => layer(&config, &path, Origin::Project),
                Ok(Some(config)) => {
                    let servers = at(&config, &["mcp_servers"]).and_then(Value::as_table);
                    for (name, server) in servers.into_iter().flatten() {
                        let server = serde_json::to_value(server).unwrap_or_default();
                        let entry = item(name, &path, Origin::Project)
                            .defined(&server)
                            .listed_at(["mcp_servers"]);
                        untrusted.push(entry.blocked(Reason::Untrusted));
                    }
                }
                Ok(None) => {}
                Err(()) => unreadable(context, Section::Mcp, &path),
            }
        }
    }
    context.mcp = found
        .into_iter()
        .map(|(name, server)| {
            let mut entry = item(name, &server.path, server.origin)
                .defined(&server.definition)
                .listed_at(["mcp_servers"]);
            entry.plugin = server.plugin;
            if server.enabled {
                entry
            } else {
                entry.blocked(Reason::TurnedOff)
            }
        })
        .chain(untrusted)
        .collect();
    context.unsure(Section::Mcp, UnknownReason::AccountApps);
}
