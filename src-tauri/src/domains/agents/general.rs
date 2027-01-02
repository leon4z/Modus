// Purpose: Work out what an agent loads from its profile, for every agent without its own file.

use super::hooks::{self, Shape, Source};
use super::places::Places;
use super::plugins::{self, Plugin};
use super::profiles::{Folders, HookFolders, Place, Profile, RuleFile, SameName, Trust};
use super::projects::{guarded, tidy, Project};
use super::sources::{self, document, entries, files_below, item, link_target, real, tokens};
use super::{
    AgentContext, ContextItem, Hook, LoadState, Origin, Reason, Section, UnknownReason,
    UnknownSource,
};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What the tool registry already knows about the user's own setup.
#[derive(Default)]
pub(super) struct Personal {
    pub rules: Vec<PathBuf>,
    /// The folder of each skill, and whether it is the shared copy.
    pub skills: Vec<(PathBuf, Origin)>,
    pub reads_shared: bool,
    /// Of skills with one name, it loads the first.
    pub only_first: bool,
    /// The only skills the settings let it use.
    pub only_skills: Option<Vec<String>>,
    /// Name, file and whether it is on.
    pub servers: Vec<(String, PathBuf, bool)>,
    pub unreadable: Vec<PathBuf>,
}

pub(super) struct Scene<'a> {
    pub home: &'a Path,
    pub profile: &'a Profile,
    pub project: Option<&'a Project>,
    pub places: &'a Places,
    gate: Option<Reason>,
}

impl<'a> Scene<'a> {
    pub fn new(
        home: &'a Path,
        profile: &'a Profile,
        project: Option<&'a Project>,
        places: &'a Places,
    ) -> Self {
        let gate = project.and_then(|project| gate(home, profile.trust, project, places));
        Self {
            home,
            profile,
            project,
            places,
            gate,
        }
    }

    /// A file or folder of the user, wherever they keep the folder of the agent.
    pub fn own(&self, path: &str) -> PathBuf {
        self.places.at(self.home.join(path))
    }

    /// Why content of this kind from the project may not load yet.
    pub fn gate(&self, section: Section) -> Option<Reason> {
        self.gate.filter(|_| self.profile.waits.contains(&section))
    }

    /// A settings file may name any path. Those macOS guards would raise a permission prompt.
    pub fn may_read(&self, path: &Path) -> bool {
        !guarded(self.home, path)
            || self
                .project
                .is_some_and(|project| tidy(path).starts_with(&project.cwd))
    }

    /// Nearest first. The home folder is personal, never part of a project.
    fn folders(&self, folders: Folders) -> Vec<&'a Path> {
        let Some(project) = self.project else {
            return vec![];
        };
        let start = project.cwd.as_path();
        let root = project.git_root.as_deref().unwrap_or(start);
        let mut found = match folders {
            Folders::Start => vec![start],
            Folders::Root => vec![root],
            Folders::Ends if root == start => vec![start],
            Folders::Ends => vec![start, root],
            Folders::Repository | Folders::Nearest => project.in_repository(),
            Folders::Upward => project.upward(),
        };
        found.retain(|dir| *dir != self.home);
        found
    }

    fn origin(&self, dir: &Path) -> Origin {
        self.project
            .map_or(Origin::Project, |project| project.origin(dir))
    }
}

/// `None` once the project is trusted or never had to be.
fn gate(home: &Path, trust: Trust, project: &Project, places: &Places) -> Option<Reason> {
    let trusted = |known: &dyn Fn(&str) -> bool| {
        let known = project
            .cwd
            .ancestors()
            .any(|dir| known(&dir.to_string_lossy()));
        (!known).then_some(Reason::Untrusted)
    };
    let json = |path: &str| {
        sources::json(&places.at(home.join(path)))
            .ok()
            .flatten()
    };
    match trust {
        Trust::Open => None,
        Trust::Asks => Some(Reason::AsksFirst),
        Trust::Copilot => {
            let folders = strings(at(
                &json(".copilot/config.json").unwrap_or_default(),
                "trustedFolders",
            ));
            trusted(&|dir| folders.iter().any(|folder| folder == dir))
        }
        Trust::Grok => {
            let file = sources::toml_file(&places.at(home.join(".grok/trusted_folders.toml")));
            let file = file.ok().flatten();
            trusted(&|dir| {
                file.as_ref()
                    .and_then(|file| file.get("folders")?.get(dir)?.get("trusted")?.as_bool())
                    == Some(true)
            })
        }
        Trust::Pi => {
            let settings = json(".pi/agent/settings.json").unwrap_or_default();
            if at(&settings, "defaultProjectTrust").and_then(Value::as_str) == Some("always") {
                return None;
            }
            let file = json(".pi/agent/trust.json").unwrap_or_default();
            trusted(&|dir| file.get(dir).and_then(Value::as_bool) == Some(true))
        }
    }
}

pub(super) fn inspect(scene: &Scene, shared: &Path, personal: Personal) -> AgentContext {
    let mut context = AgentContext::default();
    let plugins = plugins::installed(scene, &mut context);
    context.rules = rules(scene, &personal);
    context.skills = skills(scene, shared, &personal, plugins.as_deref().unwrap_or(&[]));
    servers(
        scene,
        &personal,
        plugins.as_deref().unwrap_or(&[]),
        &mut context,
    );
    for plugin in plugins.iter().flatten().filter(|plugin| !plugin.works()) {
        plugin.list_unused(&mut context);
    }
    context.hooks = hooks(scene, plugins.as_deref().unwrap_or(&[]), &mut context);
    context.plugins =
        plugins.map(|plugins| plugins.into_iter().map(|plugin| plugin.summary).collect());
    context
}

impl AgentContext {
    pub(super) fn unreadable(&mut self, section: Section, path: &Path) {
        self.unknown.push(UnknownSource {
            section,
            reason: UnknownReason::ConfigUnreadable,
            count: None,
            names: Vec::new(),
            path: Some(path.to_string_lossy().to_string()),
        });
    }
}

/// Follows keys written with dots.
pub(super) fn at<'a>(value: &'a Value, keys: &str) -> Option<&'a Value> {
    keys.split('.')
        .filter(|key| !key.is_empty())
        .try_fold(value, |value, key| value.get(key))
}

pub(super) fn strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(text)) => vec![text.clone()],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => vec![],
    }
}

/// Reads JSON, TOML and YAML into one form.
pub(super) fn config(path: &Path) -> Result<Option<Value>, ()> {
    match path.extension().and_then(|ending| ending.to_str()) {
        Some("toml") => sources::toml_file(path)?
            .map(|value| serde_json::to_value(value).map_err(|_| ()))
            .transpose(),
        Some("yaml" | "yml") => sources::text(path)
            .map(|text| serde_yaml::from_str(&text).map_err(|_| ()))
            .transpose(),
        _ => sources::json(path),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

// ── Rules ──────────────────────────────────────────────────────────

/// What a rule file's header says about when it loads.
fn when(text: &str) -> (LoadState, Option<Reason>) {
    let parsed = document(text);
    let Some(header) = &parsed.header else {
        return (LoadState::Active, None);
    };
    let field = |name: &str| parsed.text(name);
    let no = |name: &str| header.get(name).and_then(serde_yaml::Value::as_bool) == Some(false);
    if no("enabled") {
        return (LoadState::Blocked, Some(Reason::TurnedOff));
    }
    let named = field("inclusion") + &field("trigger");
    match named.as_str() {
        "manual" => return (LoadState::Manual, None),
        "always" | "always_on" => return (LoadState::Active, None),
        "" => {}
        _ => return (LoadState::Conditional, None),
    }
    if parsed.is_true("alwaysApply") {
        return (LoadState::Active, None);
    }
    let everywhere = |name: &str| ["**", "**/*"].contains(&field(name).as_str());
    let limited = ["paths", "globs", "applyTo"]
        .iter()
        .any(|name| parsed.has(name) && !everywhere(name));
    if limited || no("alwaysApply") {
        (LoadState::Conditional, None)
    } else {
        (LoadState::Active, None)
    }
}

fn rules(scene: &Scene, personal: &Personal) -> Vec<ContextItem> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |path: &Path, origin: Origin| {
        let text = sources::text(path)?;
        if text.trim().is_empty() || !seen.insert(real(path)) {
            return None;
        }
        let mut entry = item(file_name(path), path, origin);
        entry.link_target = link_target(path);
        (entry.state, entry.reason) = when(&text);
        if entry.state == LoadState::Active {
            entry.tokens = Some(tokens(&text));
        }
        if origin != Origin::Personal {
            entry = gated(entry, scene.gate(Section::Rules));
        }
        found.push(entry);
        Some(text)
    };
    for path in &personal.rules {
        add(path, Origin::Personal);
    }

    // Outermost first, in the order the agent reads them.
    let mut folders = scene.folders(Folders::Upward);
    folders.reverse();
    let mut later = Vec::new();
    for dir in folders {
        let origin = scene.origin(dir);
        let applies = |folders: Folders| scene.folders(folders).contains(&dir);
        let mut texts = Vec::new();
        for RuleFile { folders, names } in scene.profile.rules {
            if !applies(*folders) {
                continue;
            }
            let mut files = names.iter().map(|name| dir.join(name)).filter(filled);
            let Some(path) = files.next() else { continue };
            let covered = *folders == Folders::Nearest
                && scene.folders(*folders).into_iter().any(|nearer| {
                    nearer.starts_with(dir)
                        && nearer != dir
                        && names.iter().any(|name| filled(&nearer.join(name)))
                });
            if covered {
                later.push((path, origin));
                continue;
            }
            let equal = scene.profile.drops_equal_rules
                && sources::text(&path).is_some_and(|text| texts.contains(&text));
            if equal {
                later.push((path, origin));
                continue;
            }
            texts.extend(add(&path, origin));
            later.extend(files.map(|path| (path, origin)));
        }
        for folder in scene.profile.rule_folders {
            if applies(folder.folders) {
                let keep = |name: &str| folder.endings.iter().any(|end| name.ends_with(end));
                for path in files_below(&dir.join(folder.path), folder.depth, &keep) {
                    add(&path, origin);
                }
            }
        }
    }
    for (path, origin) in later {
        if !seen.contains(&real(&path)) {
            found.push(item(file_name(&path), &path, origin).blocked(Reason::OtherFileFirst));
        }
    }
    found
}

fn filled(path: &PathBuf) -> bool {
    sources::text(path).is_some_and(|text| !text.trim().is_empty())
}

/// Holds an item back, or adds a note when the user may still have to agree.
fn gated(mut entry: ContextItem, reason: Option<Reason>) -> ContextItem {
    match reason {
        Some(Reason::AsksFirst) if entry.reason.is_none() => {
            if entry.state == LoadState::Active {
                entry.reason = Some(Reason::AsksFirst);
            }
            entry
        }
        Some(reason) if reason != Reason::AsksFirst && entry.state != LoadState::Blocked => {
            entry.blocked(reason)
        }
        _ => entry,
    }
}

// ── Skills ─────────────────────────────────────────────────────────

pub(super) fn skill(dir: &Path, origin: Origin, manual: bool) -> Option<ContextItem> {
    let folder = file_name(dir);
    if dir.is_symlink() && !dir.exists() {
        return Some(item(folder, dir, origin).blocked(Reason::BrokenLink));
    }
    let file = dir.join("SKILL.md");
    let parsed = document(&sources::text(&file)?);
    let name = parsed.text("name");
    let mut entry = item(if name.is_empty() { folder } else { name }, &file, origin);
    entry.description = parsed.text("description");
    entry.link_target = link_target(dir);
    if manual && parsed.is_true("disable-model-invocation") {
        entry.state = LoadState::Manual;
    } else {
        let line = format!("- {}: {}\n", entry.name, entry.description);
        entry.tokens = Some(tokens(&line));
    }
    Some(entry)
}

pub(super) fn skill_folders(dir: &Path) -> Vec<PathBuf> {
    entries(dir)
        .into_iter()
        .filter(|(name, _)| !name.starts_with('.'))
        .map(|(_, path)| path)
        .collect()
}

/// A plugin may name one skill or a folder of them.
pub(super) fn skills_in(dir: PathBuf) -> Vec<PathBuf> {
    if dir.join("SKILL.md").is_file() {
        vec![dir]
    } else {
        skill_folders(&dir)
    }
}

fn skills(
    scene: &Scene,
    shared: &Path,
    personal: &Personal,
    plugins: &[Plugin],
) -> Vec<ContextItem> {
    let manual = scene.profile.manual_skills;
    let mut found: Vec<ContextItem> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |dir: &Path, origin: Origin| {
        let entry = skill(dir, origin, manual)?;
        (entry.state == LoadState::Blocked || seen.insert(real(Path::new(&entry.path))))
            .then_some(entry)
    };

    let mut own = Vec::new();
    for (dir, origin) in &personal.skills {
        own.extend(add(dir, *origin));
    }
    let mut project = Vec::new();
    let sources = scene.profile.skills.iter().flat_map(|(folders, path)| {
        scene
            .folders(*folders)
            .into_iter()
            .map(move |dir| (dir.join(path), scene.origin(dir)))
    });
    for (dir, origin) in sources {
        for dir in skill_folders(&dir) {
            let entry = add(&dir, origin);
            project.extend(entry.map(|entry| gated(entry, scene.gate(Section::Skills))));
        }
    }
    let order = match personal.only_first {
        true => SameName::UserWins,
        false => scene.profile.same_skill,
    };
    let (first, second) = match order {
        SameName::ProjectWins => (project, own),
        _ => (own, project),
    };
    let mut names = HashSet::new();
    for entry in first.into_iter().chain(second) {
        let usable = entry.state != LoadState::Blocked;
        let repeated = usable && !names.insert(entry.name.clone());
        found.push(if repeated && order != SameName::Both {
            entry.blocked(Reason::Overridden)
        } else {
            entry
        });
    }
    if !personal.reads_shared {
        for dir in skill_folders(shared) {
            if let Some(entry) = add(&dir, Origin::Shared) {
                if entry.state != LoadState::Blocked && !names.contains(&entry.name) {
                    found.push(entry.blocked(Reason::SharedNotRead));
                }
            }
        }
    }
    for plugin in plugins.iter().filter(|plugin| plugin.works()) {
        for dir in plugin.skill_folders() {
            for dir in skills_in(dir) {
                if let Some(mut entry) = add(&dir, Origin::Plugin) {
                    entry.plugin = Some(plugin.summary.name.clone());
                    found.push(entry);
                }
            }
        }
    }
    let Some(only) = &personal.only_skills else {
        return found;
    };
    let allow = |entry: ContextItem| {
        let usable = entry.state == LoadState::Blocked || only.contains(&entry.name);
        if usable { entry } else { entry.blocked(Reason::NotAllowed) }
    };
    found.into_iter().map(allow).collect()
}

// ── MCP ────────────────────────────────────────────────────────────

/// Name, definition and whether it is on.
pub(super) fn listed_servers(value: &Value) -> Vec<(&String, &Value, bool)> {
    let on = |server: &Value| {
        server.get("enabled") != Some(&Value::Bool(false))
            && server.get("disabled") != Some(&Value::Bool(true))
    };
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, server)| server.is_object())
        .map(|(name, server)| (name, server, on(server)))
        .collect()
}

fn servers(scene: &Scene, personal: &Personal, plugins: &[Plugin], context: &mut AgentContext) {
    let mut own = Vec::new();
    for (name, path, on) in &personal.servers {
        let entry = item(name, path, Origin::Personal);
        own.push(if *on {
            entry
        } else {
            entry.blocked(Reason::TurnedOff)
        });
    }
    if scene.profile.servers_in_layers {
        own.reverse();
    }
    for path in &personal.unreadable {
        context.unreadable(Section::Mcp, path);
    }

    let mut project = Vec::new();
    for source in scene.profile.servers {
        for dir in scene.folders(source.folders) {
            for name in source.names {
                let path = dir.join(name);
                let file = match config(&path) {
                    Ok(Some(file)) => file,
                    Ok(None) => continue,
                    Err(()) => {
                        context.unreadable(Section::Mcp, &path);
                        break;
                    }
                };
                let listed = source
                    .keys
                    .iter()
                    .find_map(|key| Some((key, at(&file, key)?)));
                let Some((key, listed)) = listed else {
                    continue;
                };
                for (name, server, on) in listed_servers(listed) {
                    let entry = item(name, &path, scene.origin(dir))
                        .defined(server)
                        .listed_at(key.split('.'));
                    project.push(if on {
                        gated(entry, scene.gate(Section::Mcp))
                    } else {
                        entry.blocked(Reason::TurnedOff)
                    });
                }
                break;
            }
        }
    }
    let (first, second) = match scene.profile.same_server {
        SameName::UserWins => (own, project),
        _ => (project, own),
    };
    let mut found: Vec<ContextItem> = Vec::new();
    for entry in first.into_iter().chain(second) {
        let held_back = |entry: &ContextItem| entry.reason == Some(Reason::Untrusted);
        // Such as the app and the IDE of one agent, which each read a file of their own.
        let apart = |other: &ContextItem| {
            let own = other.origin == Origin::Personal && entry.origin == Origin::Personal;
            own && other.path != entry.path && !scene.profile.servers_in_layers
        };
        let hidden = !held_back(&entry)
            && found
                .iter()
                .any(|other| other.name == entry.name && !held_back(other) && !apart(other));
        found.push(if hidden {
            entry.blocked(Reason::Overridden)
        } else {
            entry
        });
    }
    for plugin in plugins.iter().filter(|plugin| plugin.works()) {
        let (path, listed) = plugin.servers();
        for (name, server, on) in listed_servers(&listed) {
            let mut entry = item(name, &path, Origin::Plugin).defined(server);
            entry.plugin = Some(plugin.summary.name.clone());
            found.push(if on {
                entry
            } else {
                entry.blocked(Reason::TurnedOff)
            });
        }
    }
    context.mcp = found;
}

// ── Hooks ──────────────────────────────────────────────────────────

fn hooks(scene: &Scene, plugins: &[Plugin], context: &mut AgentContext) -> Option<Vec<Hook>> {
    let files = scene.profile.hooks?;
    let mut found = Vec::new();
    let mut all_off = false;
    let mut read = HashSet::new();
    for file in files {
        let folders = match file.place {
            Place::Home => vec![scene.home],
            Place::Project(folders) => scene.folders(folders),
        };
        for dir in folders {
            let path = match file.place {
                Place::Home => scene.own(file.path),
                Place::Project(_) => dir.join(file.path),
            };
            let paths = if file.path.ends_with('/') {
                files_below(&path, 0, &|name| name.ends_with(".json"))
            } else {
                vec![path]
            };
            for path in paths {
                if !read.insert(path.clone()) {
                    continue;
                }
                let value = match config(&path) {
                    Ok(Some(value)) => value,
                    Ok(None) => continue,
                    Err(()) => {
                        context.unreadable(Section::Hooks, &path);
                        continue;
                    }
                };
                let personal = matches!(file.place, Place::Home);
                let (origin, gate) = if personal {
                    (Origin::Personal, None)
                } else {
                    (scene.origin(dir), scene.gate(Section::Hooks))
                };
                // A project the agent ignores cannot switch off the user's own hooks.
                all_off |= gate != Some(Reason::Untrusted)
                    && value.get("disableAllHooks") == Some(&Value::Bool(true));
                let mut source = Source::new(scene.home, &path, origin, scene.project).gate(gate);
                // What another agent keeps for itself is deleted there.
                if personal && !file.path.starts_with(".claude/") {
                    source = source.owned(file.key);
                }
                let listed = at(&value, file.key).unwrap_or(&Value::Null);
                let mut rows = hooks::collect(listed, file.shape, &source);
                if switched_off(file.key, &value) {
                    rows.iter_mut().for_each(hooks::turn_off);
                }
                found.extend(rows);
            }
        }
    }
    match scene.profile.hook_folders {
        HookFolders::None => {}
        HookFolders::Hermes => plugins::hermes_hooks(scene, &mut found, context),
        HookFolders::OpenClaw => plugins::openclaw_hooks(scene, &mut found, context),
    }
    if all_off {
        found.iter_mut().for_each(hooks::turn_off);
    }
    for plugin in plugins {
        let off = !plugin.works();
        for (path, value) in plugin.hooks() {
            let source = Source::new(scene.home, &path, Origin::Plugin, scene.project)
                .plugin(&plugin.summary.name, plugin.root())
                .gate(off.then_some(Reason::PluginOff));
            let listed = value.get("hooks").unwrap_or(&value);
            let shape = if listed.is_array() {
                Shape::List
            } else {
                plugin.hook_shape()
            };
            let mut rows = hooks::collect(listed, shape, &source);
            if all_off {
                rows.iter_mut().for_each(hooks::turn_off);
            }
            found.extend(rows);
        }
    }
    Some(hooks::arranged(found))
}

/// ZCode runs a file's hooks only when the file says so. Others run them unless it says no.
fn switched_off(key: &str, value: &Value) -> bool {
    match key {
        "hooks.events" => at(value, "hooks.enabled") != Some(&Value::Bool(true)),
        "hooks" => value.get("enabled") == Some(&Value::Bool(false)),
        _ => false,
    }
}
