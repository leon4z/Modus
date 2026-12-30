// Purpose: Apply Claude Code's own loading rules to the files on disk.
//! Checked against Claude Code 2.1.355 with an isolated home. Folder names, not display names,
//! identify a skill, and settings are read from the start folder only.

use super::places::Places;
use super::projects::{gone, guarded, inside, Project};
use super::sources::{self, document, entries, files_below, item, json, link_target, real, tokens};
use super::{
    hooks, AgentContext, ContextItem, Hook, LoadState, Origin, PluginSummary, Reason, Section,
    UnknownReason, UnknownSource,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const DESCRIPTION_LIMIT: usize = 1536;
/// Claude Code gives the list about 1% of the context window, 10k tokens on the largest one.
const LIST_LIMIT: usize = 10_000;
const IMPORT_DEPTH: usize = 4;
const AGENTS_MD_PLUGINS: [&str; 2] = ["cc-plugin-agents-md@builtin", "agents-md@builtin"];
const MANAGED_DIR: &str = "/Library/Application Support/ClaudeCode";

pub(super) fn inspect(
    home: &Path,
    shared: &Path,
    project: Option<&Project>,
    places: &Places,
) -> AgentContext {
    let mut context = AgentContext::default();
    let settings = Settings::load(home, project, places, &mut context);
    rules(home, project, &settings, places, &mut context);
    let Plugins {
        used: plugins,
        unused,
        summaries,
    } = plugins(home, project, &settings, places);
    context.plugins = Some(summaries);
    context.hooks = Some(hooks(home, project, &settings, &plugins));
    skills(
        home,
        shared,
        project,
        &settings,
        &plugins,
        places,
        &mut context,
    );
    mcp(project, &settings, &plugins, &mut context);
    if !unused.is_empty() {
        let mut found = AgentContext::default();
        skills(home, shared, None, &settings, &unused, places, &mut found);
        mcp(None, &settings, &unused, &mut found);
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

struct Settings {
    user: Value,
    user_path: PathBuf,
    project: Value,
    local: Value,
    /// The user's own servers, from `~/.claude.json` unless they moved them.
    servers: Value,
    state_path: PathBuf,
    record: Value,
    /// The name `record` has among the projects.
    record_key: String,
}

impl Settings {
    fn load(
        home: &Path,
        project: Option<&Project>,
        places: &Places,
        context: &mut AgentContext,
    ) -> Self {
        let mut read = |path: PathBuf, sections: &[Section]| match json(&path) {
            Ok(value) => value.unwrap_or(Value::Null),
            Err(()) => {
                for section in sections {
                    context.unknown.push(UnknownSource {
                        section: *section,
                        reason: UnknownReason::ConfigUnreadable,
                        count: None,
                        names: Vec::new(),
                        path: Some(path.to_string_lossy().to_string()),
                    });
                }
                Value::Null
            }
        };
        let all = [
            Section::Rules,
            Section::Skills,
            Section::Mcp,
            Section::Hooks,
        ];
        let user_path = places.at(home.join(".claude/settings.json"));
        let user = read(user_path.clone(), &all);
        let mut inside = |name: &str| match project {
            Some(project) if project.cwd != home => read(project.cwd.join(name), &all),
            _ => Value::Null,
        };
        let shared = inside(".claude/settings.json");
        let local = inside(".claude/settings.local.json");
        let state_path = places.at(home.join(".claude.json"));
        let state = read(state_path.clone(), &[Section::Mcp]);
        let (record_key, record) = project
            .into_iter()
            .flat_map(Project::keys)
            .find_map(|key| {
                let record = state.get("projects")?.get(&key)?.clone();
                Some((key, record))
            })
            .unwrap_or_default();
        Self {
            user,
            user_path,
            project: shared,
            local,
            servers: state,
            state_path,
            record,
            record_key,
        }
    }

    /// Later layers win.
    fn layers(&self) -> [&Value; 3] {
        [&self.user, &self.project, &self.local]
    }

    fn merged(&self, field: &str) -> HashMap<String, Value> {
        self.layers()
            .into_iter()
            .filter_map(|layer| layer.get(field)?.as_object())
            .flatten()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }

    fn list(&self, field: &str) -> Vec<String> {
        self.layers()
            .into_iter()
            .flat_map(|layer| strings(layer.get(field)))
            .collect()
    }

    fn trusted(&self) -> bool {
        flag(&self.record, "hasTrustDialogAccepted")
    }
}

fn strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(text)) => vec![text.clone()],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => vec![],
    }
}

fn flag(value: &Value, field: &str) -> bool {
    value.get(field).and_then(Value::as_bool) == Some(true)
}

// ── Rules ──────────────────────────────────────────────────────────

struct RuleReader<'a> {
    home: &'a Path,
    cwd: Option<&'a Path>,
    imports_approved: bool,
    excludes: Vec<glob::Pattern>,
    seen: HashSet<PathBuf>,
    items: Vec<ContextItem>,
}

impl RuleReader<'_> {
    fn excluded(&self, path: &Path) -> bool {
        self.excludes
            .iter()
            .any(|pattern| pattern.matches_path(path) || pattern.matches_path(&real(path)))
    }

    /// Files a project brings from outside its folder wait for the user's approval.
    fn needs_approval(&self, path: &Path, origin: Origin) -> bool {
        origin != Origin::Personal
            && !self.imports_approved
            && self.cwd.is_some_and(|cwd| !real(path).starts_with(cwd))
    }

    fn add(&mut self, path: &Path, origin: Origin, imports: usize) {
        let Some(text) = sources::text(path) else {
            return;
        };
        if text.trim().is_empty() || self.seen.contains(&real(path)) {
            return;
        }
        let mut entry = item(file_name(path), path, origin);
        entry.link_target = link_target(path);
        if self.excluded(path) {
            self.items.push(entry.blocked(Reason::Excluded));
            return;
        }
        self.seen.insert(real(path));
        entry.tokens = Some(tokens(&text));
        self.items.push(entry);
        if imports == 0 {
            return;
        }
        for target in imported(&text) {
            let target = match target.strip_prefix("~/") {
                Some(rest) => self.home.join(rest),
                None => real(path).parent().unwrap_or(Path::new("/")).join(target),
            };
            if !target.is_file() || self.seen.contains(&real(&target)) {
                continue;
            }
            let target = real(&target);
            let before = self.items.len();
            if self.needs_approval(&target, origin) {
                self.seen.insert(target.clone());
                self.items
                    .push(item(file_name(&target), &target, origin).blocked(Reason::NeedsApproval));
            } else {
                self.add(&target, origin, imports - 1);
            }
            for item in &mut self.items[before..] {
                item.imported = true;
            }
        }
    }

    fn add_directory(&mut self, dir: &Path, origin: Origin) {
        for path in files_below(dir, 6, &|name| name.ends_with(".md")) {
            if self.seen.contains(&real(&path)) {
                continue;
            }
            let Some(text) = sources::text(&path) else {
                continue;
            };
            let linked_away = !real(&path).starts_with(real(dir));
            if linked_away && self.needs_approval(&path, origin) {
                let mut entry = item(file_name(&path), &path, origin);
                entry.link_target = link_target(&path);
                self.items.push(entry.blocked(Reason::NeedsApproval));
                continue;
            }
            let conditional = document(&text).has("paths");
            let before = self.items.len();
            self.add(&path, origin, if conditional { 0 } else { IMPORT_DEPTH });
            if let Some(entry) = self.items.get_mut(before) {
                if conditional && entry.state == LoadState::Active {
                    entry.state = LoadState::Conditional;
                    entry.tokens = None;
                }
            }
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

/// `@path` mentions outside code.
fn imported(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        for (index, part) in line.split('`').enumerate() {
            if index % 2 == 1 {
                continue;
            }
            found.extend(part.split_whitespace().filter_map(|word| {
                word.strip_prefix('@')
                    .filter(|path| !path.is_empty())
                    .map(str::to_string)
            }));
        }
    }
    found
}

fn agents_md_mode(settings: &Settings) -> String {
    let enabled = settings.merged("enabledPlugins");
    if AGENTS_MD_PLUGINS
        .iter()
        .any(|id| enabled.get(*id) == Some(&Value::Bool(false)))
    {
        return "claude-md".into();
    }
    AGENTS_MD_PLUGINS
        .iter()
        .find_map(|id| {
            settings
                .user
                .get("pluginConfigs")?
                .get(id)?
                .get("options")?
                .get("instructionFiles")?
                .as_str()
        })
        .unwrap_or("claude-md-or-agents-md")
        .to_string()
}

fn rules(
    home: &Path,
    project: Option<&Project>,
    settings: &Settings,
    places: &Places,
    context: &mut AgentContext,
) {
    let mode = agents_md_mode(settings);
    if mode == "managed-only" {
        return;
    }
    let mut reader = RuleReader {
        home,
        cwd: project.map(|project| project.cwd.as_path()),
        imports_approved: flag(&settings.record, "hasClaudeMdExternalIncludesApproved"),
        excludes: settings
            .list("claudeMdExcludes")
            .iter()
            .filter_map(|pattern| glob::Pattern::new(pattern).ok())
            .collect(),
        seen: HashSet::new(),
        items: vec![],
    };
    let personal = places.at(home.join(".claude"));
    reader.add(&personal.join("CLAUDE.md"), Origin::Personal, IMPORT_DEPTH);
    if let Some(file) = &places.rule_file {
        reader.add(file, Origin::Personal, IMPORT_DEPTH);
    }
    reader.add_directory(&personal.join("rules"), Origin::Personal);

    if let Some(project) = project {
        let mut folders = project.upward();
        folders.reverse();
        let mut own_file = false;
        for dir in &folders {
            let origin = project.origin(dir);
            let mut names = vec!["CLAUDE.md"];
            if *dir != home {
                names.push(".claude/CLAUDE.md");
            }
            for name in names {
                own_file |= dir.join(name).is_file();
                reader.add(&dir.join(name), origin, IMPORT_DEPTH);
            }
            if *dir != home {
                reader.add_directory(&dir.join(".claude/rules"), origin);
            }
            own_file |= dir.join("CLAUDE.local.md").is_file();
            reader.add(&dir.join("CLAUDE.local.md"), origin, IMPORT_DEPTH);
        }
        let skipped = match mode.as_str() {
            "claude-md-and-agents-md" => None,
            "claude-md" => Some(Reason::AgentsMdOff),
            _ if own_file => Some(Reason::ClaudeMdPresent),
            _ => None,
        };
        for dir in &folders {
            let mut names = vec!["AGENTS.md"];
            if *dir != home {
                names.push(".claude/AGENTS.md");
            }
            for name in names {
                let path = dir.join(name);
                match skipped {
                    None => reader.add(&path, project.origin(dir), IMPORT_DEPTH),
                    Some(reason) if path.is_file() && !reader.seen.contains(&real(&path)) => {
                        let mut entry = item("AGENTS.md", &path, project.origin(dir));
                        entry.link_target = link_target(&path);
                        reader.items.push(entry.blocked(reason));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    context.rules = reader.items;
}

// ── Plugins ────────────────────────────────────────────────────────

struct Plugin {
    name: String,
    root: PathBuf,
    manifest: Value,
}

struct Plugins {
    used: Vec<Plugin>,
    unused: Vec<Plugin>,
    summaries: Vec<PluginSummary>,
}

fn plugins(
    home: &Path,
    project: Option<&Project>,
    settings: &Settings,
    places: &Places,
) -> Plugins {
    let installed = json(&places.at(home.join(".claude/plugins/installed_plugins.json")))
        .ok()
        .flatten()
        .unwrap_or(Value::Null);
    let markets = json(&places.at(home.join(".claude/plugins/known_marketplaces.json")))
        .ok()
        .flatten()
        .unwrap_or(Value::Null);
    // Claude Code downloads the others again by itself.
    let lost_source = |id: &str| {
        let source = markets.get(id.rsplit_once('@')?.1)?.get("source")?;
        let local = source.get("source").and_then(Value::as_str) == Some("directory");
        let folder = PathBuf::from(source.get("path").filter(|_| local)?.as_str()?);
        gone(home, &folder).then_some(folder)
    };
    let keys = project.map(Project::keys).unwrap_or_default();
    let mut chosen: Vec<(String, bool)> = settings
        .merged("enabledPlugins")
        .into_iter()
        .filter_map(|(id, on)| Some((id, on.as_bool()?)))
        .collect();
    chosen.sort();
    let mut summaries = Vec::new();
    let mut unused = Vec::new();
    let used = chosen
        .into_iter()
        .filter_map(|(id, enabled)| {
            let installs = installed.get("plugins")?.get(&id)?.as_array()?;
            let (install, root) = installs.iter().find_map(|install| {
                let applies = match install.get("projectPath").and_then(Value::as_str) {
                    Some(path) => keys.iter().any(|key| key == path),
                    None => true,
                };
                applies.then(|| Some((install, install.get("installPath")?.as_str()?)))?
            })?;
            let name = hooks::name(id.split('@').next().unwrap_or(&id));
            // One added to a project is removed there.
            let everywhere = install.get("scope").and_then(Value::as_str) == Some("user");
            let summary = PluginSummary {
                id: everywhere.then(|| id.clone()),
                name: name.clone(),
                path: root.to_string(),
                enabled: Some(enabled),
                apps: 0,
                own: false,
                missing: None,
            };
            // It does not load then, even while the installed copy is still there.
            if let Some(folder) = lost_source(&id).filter(|_| enabled) {
                summaries.push(summary.needs(&folder));
                return None;
            }
            summaries.push(summary);
            let root = PathBuf::from(root);
            // Reading a folder macOS guards would raise a permission prompt.
            let chosen = project.is_some_and(|project| root.starts_with(&project.cwd));
            if !chosen && guarded(home, &root) {
                return None;
            }
            let manifest = json(&root.join(".claude-plugin/plugin.json"))
                .ok()
                .flatten()
                .unwrap_or(Value::Null);
            let plugin = Plugin {
                name,
                root,
                manifest,
            };
            if !enabled {
                unused.push(plugin);
                return None;
            }
            Some(plugin)
        })
        .collect();
    Plugins {
        used,
        unused,
        summaries,
    }
}

// ── Hooks ──────────────────────────────────────────────────────────

fn hooks(
    home: &Path,
    project: Option<&Project>,
    settings: &Settings,
    plugins: &[Plugin],
) -> Vec<Hook> {
    let mut found = Vec::new();
    let mut read = |value: &Value, source: hooks::Source| {
        let listed = value.get("hooks").unwrap_or(&Value::Null);
        found.extend(hooks::collect(listed, hooks::Shape::Events, &source));
    };
    read(
        &settings.user,
        hooks::Source::new(home, &settings.user_path, Origin::Personal, project).owned("hooks"),
    );
    if let Some(project) = project {
        let layers = [
            (&settings.project, ".claude/settings.json"),
            (&settings.local, ".claude/settings.local.json"),
        ];
        for (value, name) in layers {
            let path = project.cwd.join(name);
            // A folder above may be the trusted one, so a missing record settles nothing.
            let gate = (!settings.trusted()).then_some(Reason::AsksFirst);
            read(
                value,
                hooks::Source::new(home, &path, Origin::Project, Some(project)).gate(gate),
            );
        }
    }
    for plugin in plugins {
        let mut files = vec![plugin.root.join("hooks/hooks.json")];
        match plugin.manifest.get("hooks") {
            Some(Value::Object(_)) => {
                let path = plugin.root.join(".claude-plugin/plugin.json");
                let source = hooks::Source::new(home, &path, Origin::Plugin, project)
                    .plugin(&plugin.name, &plugin.root);
                read(&plugin.manifest, source);
            }
            other => files.extend(
                strings(other)
                    .iter()
                    .filter_map(|file| inside(&plugin.root, file)),
            ),
        }
        let mut seen = HashSet::new();
        for path in files.iter().filter(|path| seen.insert(real(path))) {
            let value = json(path).ok().flatten().unwrap_or(Value::Null);
            let source = hooks::Source::new(home, path, Origin::Plugin, project)
                .plugin(&plugin.name, &plugin.root);
            read(&value, source);
        }
    }
    let off = settings
        .layers()
        .iter()
        .any(|layer| flag(layer, "disableAllHooks"));
    if off {
        found.iter_mut().for_each(hooks::turn_off);
    }
    hooks::arranged(found)
}

// ── Skills ─────────────────────────────────────────────────────────

struct Skills<'a> {
    overrides: HashMap<String, Value>,
    keys: HashSet<String>,
    seen: HashSet<PathBuf>,
    items: &'a mut Vec<ContextItem>,
}

impl Skills<'_> {
    /// `key` is the folder or command name. The same file reached twice is one skill.
    fn add(&mut self, key: &str, entry_path: &Path, file: &Path, origin: Origin) {
        let Some(text) = sources::text(file) else {
            return;
        };
        if self.seen.contains(&real(file)) {
            return;
        }
        let mut entry = describe(key, file, &text, origin);
        entry.link_target = link_target(entry_path);
        if !self.keys.insert(key.to_string()) {
            self.items.push(entry.blocked(Reason::Overridden));
            return;
        }
        self.seen.insert(real(file));
        match self.overrides.get(key).and_then(Value::as_str) {
            Some("off") => entry = entry.blocked(Reason::TurnedOff),
            Some("user-invocable-only") => {
                entry.state = LoadState::Manual;
                entry.tokens = None;
            }
            Some("name-only") if entry.tokens.is_some() => {
                entry.tokens = Some(tokens(&entry.name));
            }
            _ => {}
        }
        self.items.push(entry);
    }

    fn add_directory(&mut self, dir: &Path, origin: Origin) {
        for (name, path) in entries(dir) {
            if name.eq_ignore_ascii_case("synced") && origin != Origin::Plugin {
                continue;
            }
            let file = path.join("SKILL.md");
            if file.is_file() {
                self.add(&name, &path, &file, origin);
            } else if path.is_symlink() && !path.exists() {
                self.items
                    .push(item(name, &path, origin).blocked(Reason::BrokenLink));
            } else if path.is_dir() && !name.starts_with('.') {
                // Claude Code does not look inside grouping folders.
                for nested in files_below(&path, 2, &|name| name == "SKILL.md") {
                    let folder = nested.parent().map(file_name).unwrap_or_default();
                    self.items
                        .push(item(folder, &nested, origin).blocked(Reason::Nested));
                }
            }
        }
    }

    fn add_commands(&mut self, dir: &Path, origin: Origin) {
        for path in files_below(dir, 4, &|name| name.ends_with(".md")) {
            let Ok(relative) = path.strip_prefix(dir) else {
                continue;
            };
            let key = relative
                .with_extension("")
                .to_string_lossy()
                .replace('/', ":");
            self.add(&key, &path, &path, origin);
        }
    }
}

fn describe(key: &str, file: &Path, text: &str, origin: Origin) -> ContextItem {
    let parsed = document(text);
    let name = parsed.text("name");
    let mut entry = item(if name.is_empty() { key } else { &name }, file, origin);
    let mut listed = parsed.text("description");
    if listed.is_empty() {
        listed = parsed
            .body
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .to_string();
    }
    entry.description = listed.clone();
    let hint = parsed.text("when_to_use");
    if !hint.is_empty() {
        listed = format!("{listed} {hint}");
    }
    if parsed.is_true("disable-model-invocation") {
        entry.state = LoadState::Manual;
    } else if parsed.has("paths") {
        entry.state = LoadState::Conditional;
    } else {
        let listed: String = listed.chars().take(DESCRIPTION_LIMIT).collect();
        entry.tokens = Some(tokens(&format!("- {}: {listed}\n", entry.name)));
    }
    entry
}

fn skills(
    home: &Path,
    shared: &Path,
    project: Option<&Project>,
    settings: &Settings,
    plugins: &[Plugin],
    places: &Places,
    context: &mut AgentContext,
) {
    let mut items = Vec::new();
    let mut skills = Skills {
        overrides: settings.merged("skillOverrides"),
        keys: HashSet::new(),
        seen: HashSet::new(),
        items: &mut items,
    };
    // Outside a repository Claude Code keeps looking in every folder above.
    let folders: Vec<&Path> = match project {
        Some(project) if project.git_root.is_some() => project.in_repository(),
        Some(project) => project.upward(),
        None => vec![],
    };
    let folders: Vec<&Path> = folders.into_iter().filter(|dir| *dir != home).collect();
    let origin = |dir: &Path| project.map_or(Origin::Project, |project| project.origin(dir));

    let own = places.at(home.join(".claude/skills"));
    skills.add_directory(&own, Origin::Personal);
    for dir in &folders {
        skills.add_directory(&dir.join(".claude/skills"), origin(dir));
    }
    // A skill wins over a command file with the same name.
    skills.add_commands(&places.at(home.join(".claude/commands")), Origin::Personal);
    for dir in &folders {
        skills.add_commands(&dir.join(".claude/commands"), origin(dir));
    }

    // Skills kept for other agents, which Claude Code does not read unless the user says so.
    let reads_shared = places.reads_shared == Some(true);
    if reads_shared {
        skills.add_directory(shared, Origin::Shared);
    }
    let unread = (!reads_shared).then(|| (shared.to_path_buf(), Origin::Shared));
    let shared_folders = unread.into_iter().chain(
        folders
            .iter()
            .map(|dir| (dir.join(".agents/skills"), origin(dir))),
    );
    for (dir, origin) in shared_folders {
        for (name, path) in entries(&dir) {
            let file = path.join("SKILL.md");
            if name.starts_with('.') || !file.is_file() || skills.seen.contains(&real(&file)) {
                continue;
            }
            let Some(text) = sources::text(&file) else {
                continue;
            };
            if skills.keys.contains(&name) {
                // Another copy with this name already works here.
                continue;
            }
            let mut entry = describe(&name, &file, &text, origin);
            entry.link_target = link_target(&path);
            skills.items.push(entry.blocked(Reason::SharedNotRead));
        }
    }

    for plugin in plugins {
        // Plugin skills carry the plugin's name, so they never clash with the ones above,
        // and `skillOverrides` does not reach them.
        let mut own = Vec::new();
        let mut skills = Skills {
            overrides: HashMap::new(),
            keys: HashSet::new(),
            seen: HashSet::new(),
            items: &mut own,
        };
        let mut dirs = vec!["skills".to_string()];
        dirs.extend(strings(plugin.manifest.get("skills")));
        for dir in dirs {
            let Some(dir) = inside(&plugin.root, &dir) else {
                continue;
            };
            let file = dir.join("SKILL.md");
            if file.is_file() {
                skills.add(&file_name(&real(&dir)), &dir, &file, Origin::Plugin);
            } else {
                skills.add_directory(&dir, Origin::Plugin);
            }
        }
        let mut dirs = strings(plugin.manifest.get("commands"));
        if dirs.is_empty() {
            dirs.push("commands".into());
        }
        for dir in dirs {
            if let Some(dir) = inside(&plugin.root, &dir) {
                skills.add_commands(&dir, Origin::Plugin);
            }
        }
        for entry in &mut own {
            entry.plugin = Some(plugin.name.clone());
        }
        items.extend(own);
    }

    let listed: usize = items.iter().filter_map(|entry| entry.tokens).sum();
    context.skill_list_full = listed > LIST_LIMIT;
    context.skills = items;

    let synced = entries(&own.join("synced"))
        .into_iter()
        .filter(|(name, _)| !name.starts_with('.'))
        .flat_map(|(_, account)| entries(&account))
        .filter(|(_, path)| path.join("SKILL.md").is_file())
        .count();
    if synced > 0 && settings.user.get("syncClaudeAiSkills") != Some(&Value::Bool(false)) {
        context.unknown.push(UnknownSource {
            section: Section::Skills,
            reason: UnknownReason::AccountSkills,
            count: Some(synced),
            names: Vec::new(),
            path: None,
        });
    }
}

// ── MCP ────────────────────────────────────────────────────────────

fn servers(value: Option<&Value>) -> BTreeMap<String, Value> {
    value
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, server)| (name.clone(), server.clone()))
        .collect()
}

/// Two entries that reach the same program or address.
fn endpoint(server: &Value) -> Option<String> {
    if let Some(url) = server.get("url").and_then(Value::as_str) {
        return Some(url.trim_end_matches('/').to_string());
    }
    let command = server.get("command").and_then(Value::as_str)?;
    Some(format!("{command} {:?}", strings(server.get("args"))))
}

fn mcp(
    project: Option<&Project>,
    settings: &Settings,
    plugins: &[Plugin],
    context: &mut AgentContext,
) {
    let state_path = &settings.state_path;
    let turned_off = strings(settings.record.get("disabledMcpServers"));
    let mut names = HashSet::new();
    let mut endpoints = HashSet::new();
    let mut items = Vec::new();
    let mut add =
        |name: &str, server: &Value, path: &Path, origin: Origin, gate: Option<Reason>| {
            let entry = item(name, path, origin).defined(server);
            let entry = if origin == Origin::Project && path == state_path.as_path() {
                entry.listed_at(["projects", &settings.record_key, "mcpServers"])
            } else {
                entry.listed_at(["mcpServers"])
            };
            items.push(if !names.insert(name.to_string()) {
                entry.blocked(Reason::Overridden)
            } else if turned_off.iter().any(|off| off == name) {
                entry.blocked(Reason::TurnedOff)
            } else if let Some(reason) = gate {
                entry.blocked(reason)
            } else {
                endpoints.extend(endpoint(server));
                entry
            });
        };

    for (name, server) in servers(settings.record.get("mcpServers")) {
        add(&name, &server, state_path, Origin::Project, None);
    }
    if let Some(project) = project {
        let approvals = Approvals::new(settings);
        for dir in project.upward() {
            let path = dir.join(".mcp.json");
            let config = match json(&path) {
                Ok(config) => config.unwrap_or(Value::Null),
                Err(()) => {
                    context.unknown.push(UnknownSource {
                        section: Section::Mcp,
                        reason: UnknownReason::ConfigUnreadable,
                        count: None,
                        names: Vec::new(),
                        path: Some(path.to_string_lossy().to_string()),
                    });
                    continue;
                }
            };
            for (name, server) in servers(config.get("mcpServers")) {
                add(
                    &name,
                    &server,
                    &path,
                    project.origin(dir),
                    approvals.gate(&name),
                );
            }
        }
    }
    for (name, server) in servers(settings.servers.get("mcpServers")) {
        add(
            &name,
            &server,
            &settings.state_path,
            Origin::Personal,
            None,
        );
    }
    for plugin in plugins {
        for (name, server, path) in plugin_servers(plugin) {
            let mut entry = item(&name, &path, Origin::Plugin).defined(&server);
            entry.plugin = Some(plugin.name.clone());
            let id = format!("plugin:{}:{name}", plugin.name);
            items.push(if turned_off.contains(&id) {
                entry.blocked(Reason::TurnedOff)
            } else if endpoint(&server).is_some_and(|value| !endpoints.insert(value)) {
                entry.blocked(Reason::SameServer)
            } else {
                entry
            });
        }
    }
    context.mcp = items;
    context.unsure(Section::Mcp, UnknownReason::AccountMcp);
}

fn plugin_servers(plugin: &Plugin) -> Vec<(String, Value, PathBuf)> {
    let default = plugin.root.join(".mcp.json");
    let mut found = Vec::new();
    let mut read = |path: PathBuf| {
        let config = json(&path).ok().flatten().unwrap_or(Value::Null);
        for (name, server) in servers(config.get("mcpServers").or(Some(&config))) {
            found.push((name, server, path.clone()));
        }
    };
    if inside(&plugin.root, ".mcp.json").is_some() {
        read(default.clone());
    }
    match plugin.manifest.get("mcpServers") {
        Some(Value::Object(inline)) => {
            let path = plugin.root.join(".claude-plugin/plugin.json");
            for (name, server) in inline {
                found.push((name.clone(), server.clone(), path.clone()));
            }
        }
        other => {
            for file in strings(other) {
                let Some(path) = inside(&plugin.root, &file) else {
                    continue;
                };
                if real(&path) != real(&default) {
                    read(path);
                }
            }
        }
    }
    let mut names = HashSet::new();
    found.retain(|(name, _, _)| names.insert(name.clone()));
    found
}

struct Approvals {
    all: bool,
    approved: Vec<String>,
    rejected: Vec<String>,
}

impl Approvals {
    /// A repository cannot approve its own servers until the user trusts the folder.
    fn new(settings: &Settings) -> Self {
        let mut layers = vec![&settings.record, &settings.user];
        if settings.trusted() {
            layers.extend([&settings.project, &settings.local]);
        }
        let mut rejected = settings.list("disabledMcpjsonServers");
        rejected.extend(strings(settings.record.get("disabledMcpjsonServers")));
        Self {
            all: layers
                .iter()
                .any(|layer| flag(layer, "enableAllProjectMcpServers")),
            approved: layers
                .iter()
                .flat_map(|layer| strings(layer.get("enabledMcpjsonServers")))
                .collect(),
            rejected,
        }
    }

    fn gate(&self, name: &str) -> Option<Reason> {
        let listed = |names: &[String]| names.iter().any(|item| item == name);
        if listed(&self.rejected) {
            Some(Reason::Rejected)
        } else if self.all || listed(&self.approved) {
            None
        } else {
            Some(Reason::NeedsApproval)
        }
    }
}
