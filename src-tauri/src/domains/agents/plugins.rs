// Purpose: Find the plugins an agent has, whether each one is on, and what it brings.

use super::general::{at, config, listed_servers, skill, skills_in, strings, Scene};
use crate::platform::config_writeback::Snapshot;
use super::hooks::{Shape, Source};
use super::profiles::Plugins;
use super::projects::{gone, tidy, Project};
use super::sources::{self, document, entries, item, json};
use super::{AgentContext, ContextItem, Hook, Origin, PluginSummary, Reason, Section};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MANIFESTS: [&str; 9] = [
    ".claude-plugin",
    ".codebuddy-plugin",
    ".workbuddy-plugin",
    ".qoder-plugin",
    ".zcode-plugin",
    ".grok-plugin",
    ".kimi-plugin",
    ".minimax-plugin",
    ".codex-plugin",
];
/// The plugins ZCode switches on by itself.
const ZCODE_DEFAULTS: [&str; 11] = [
    "browser-use",
    "image-search",
    "documents",
    "pdf",
    "presentations",
    "spreadsheets",
    "node-repl-host",
    "skill-creator",
    "plugin-creator",
    "zcode-guide",
    "zcode-site",
];
const ZCODE_MARKET: &str = "zcode-plugins-official";

pub(super) struct Plugin {
    pub summary: PluginSummary,
    /// Empty when the plugin is a program that says at run time what it adds.
    manifest: Value,
    named_hooks: bool,
    /// In a folder macOS guards, so nothing inside is read.
    closed: bool,
}

impl Plugin {
    fn new(name: impl Into<String>, path: &Path, enabled: Option<bool>) -> Self {
        Self {
            summary: PluginSummary {
                id: None,
                name: super::hooks::name(&name.into()),
                path: path.to_string_lossy().to_string(),
                enabled,
                apps: 0,
                own: false,
                missing: None,
            },
            manifest: Value::Null,
            named_hooks: false,
            closed: false,
        }
    }


    /// What the agent's command calls it.
    fn known_as(mut self, id: impl Into<String>) -> Self {
        self.summary.id = Some(id.into());
        self
    }

    /// No command knows it, so Modus moves it to the Trash.
    fn put_by_hand(mut self) -> Self {
        // Behind a link, it may belong to a project or another agent.
        self.summary.own = Snapshot::is_direct(self.root());
        self
    }

    fn folder(scene: &Scene, name: impl Into<String>, root: &Path, enabled: Option<bool>) -> Self {
        let mut plugin = Self::new(name, root, enabled);
        if !scene.may_read(root) {
            plugin.closed = true;
            return plugin;
        }
        plugin.manifest = MANIFESTS
            .iter()
            .map(|dir| root.join(dir).join("plugin.json"))
            .chain([root.join("plugin.json"), root.join("kimi.plugin.json")])
            .find_map(|path| json(&path).ok().flatten())
            .unwrap_or_default();
        plugin
    }

    /// Lists what a plugin that is off would bring.
    pub fn list_unused(&self, context: &mut AgentContext) {
        let of_plugin = |mut entry: ContextItem| {
            entry.plugin = Some(self.summary.name.clone());
            entry
        };
        let folders = self.skill_folders().into_iter().flat_map(skills_in);
        let skills = folders.filter_map(|dir| skill(&dir, Origin::Plugin, false));
        let (path, listed) = self.servers();
        let servers = listed_servers(&listed).into_iter();
        context.add_unused(AgentContext {
            skills: skills.map(of_plugin).collect(),
            mcp: servers
                .map(|(name, server, _)| {
                    of_plugin(item(name, &path, Origin::Plugin).defined(server))
                })
                .collect(),
            ..AgentContext::default()
        });
    }

    /// An unknown switch counts as on, because the plugin is installed.
    pub fn works(&self) -> bool {
        self.summary.enabled != Some(false) && self.summary.missing.is_none()
    }

    /// Turned off, it does no harm that the folder is gone.
    fn needs(mut self, folder: &Path) -> Self {
        if self.works() {
            self.summary = self.summary.needs(folder);
        }
        self
    }

    pub fn root(&self) -> &Path {
        Path::new(&self.summary.path)
    }

    /// A path from the plugin's own description. It cannot point outside the plugin.
    fn inside(&self, path: &str) -> Option<PathBuf> {
        if self.closed {
            return None;
        }
        super::projects::inside(self.root(), path)
    }

    pub fn skill_folders(&self) -> Vec<PathBuf> {
        let mut names = vec!["skills".to_string()];
        names.extend(strings(self.manifest.get("skills")));
        let mut found: Vec<PathBuf> = Vec::new();
        for path in names.iter().filter_map(|name| self.inside(name)) {
            if !found.contains(&path) {
                found.push(path);
            }
        }
        found
    }

    pub fn servers(&self) -> (PathBuf, Value) {
        if let Some(inline @ Value::Object(_)) = self.manifest.get("mcpServers") {
            return (self.root().to_path_buf(), inline.clone());
        }
        let mut names = strings(self.manifest.get("mcpServers"));
        names.extend([".mcp.json", "mcp.json", "mcp_config.json"].map(String::from));
        names
            .iter()
            .filter_map(|name| self.inside(name))
            .find_map(|path| {
                let file = json(&path).ok().flatten()?;
                let servers = file.get("mcpServers").unwrap_or(&file).clone();
                Some((path, servers))
            })
            .unwrap_or_default()
    }

    pub fn hooks(&self) -> Vec<(PathBuf, Value)> {
        let mut found = Vec::new();
        let mut names = vec!["hooks/hooks.json".to_string(), "hooks.json".to_string()];
        match self.manifest.get("hooks") {
            Some(inline @ Value::Object(_)) => {
                found.push((self.root().to_path_buf(), inline.clone()));
            }
            other => names.extend(strings(other)),
        }
        let mut seen = Vec::new();
        for path in names.iter().filter_map(|name| self.inside(name)) {
            if !seen.contains(&path) {
                found.extend(
                    json(&path)
                        .ok()
                        .flatten()
                        .map(|value| (path.clone(), value)),
                );
                seen.push(path);
            }
        }
        found
    }

    pub fn hook_shape(&self) -> Shape {
        if self.named_hooks {
            Shape::Named
        } else {
            Shape::Events
        }
    }
}

/// `None` when the agent has no plugins to show.
pub(super) fn installed(scene: &Scene, context: &mut AgentContext) -> Option<Vec<Plugin>> {
    let home = scene.home;
    let mut read = |path: &Path| match config(path) {
        Ok(value) => value.unwrap_or_default(),
        Err(()) => {
            context.unreadable(Section::Plugins, path);
            Value::Null
        }
    };
    let mut found = match scene.profile.plugins {
        Plugins::None => return None,
        Plugins::Listed {
            installed,
            settings,
        } => {
            let list = read(&scene.own(installed));
            let mut layers = vec![read(&scene.own(settings))];
            if let Some(project) = scene.project {
                let dir = if settings.starts_with(".qoder") {
                    settings.split('/').next().unwrap_or(settings)
                } else {
                    ".codebuddy"
                };
                for name in ["settings.json", "settings.local.json"] {
                    layers.push(read(&project.cwd.join(dir).join(name)));
                }
            }
            listed(scene, &list, &switches(&layers))
        }
        Plugins::Antigravity => {
            let state = read(&scene.own(".gemini/config/config.json"));
            let on = |name: &str| {
                let entry = state.get("plugins").and_then(|plugins| plugins.get(name));
                entry.and_then(|entry| entry.get("enabled")) != Some(&Value::Bool(false))
            };
            let mut found: Vec<Plugin> = folders(&scene.own(".gemini/config/plugins"))
                .into_iter()
                .map(|(name, path)| Plugin::folder(scene, &name, &path, Some(on(&name))).known_as(name))
                .collect();
            for plugin in &mut found {
                plugin.named_hooks = true;
            }
            found
        }
        Plugins::Copilot => {
            let settings = read(&scene.own(".copilot/settings.json"));
            copilot(scene, &settings)
        }
        Plugins::DeepSeek => {
            let mut found = Vec::new();
            for (profile, dir) in folders(&scene.own(".dsh/profiles")) {
                let path = dir.join("package.json");
                let file = read(&path);
                let added = at(&file, "dependencies").and_then(Value::as_object);
                // The rest of the bundles come with the app.
                for name in strings(at(&file, "dsh.profile.bundles")) {
                    if added.is_some_and(|added| added.contains_key(&name)) {
                        let shown = format!("{name} · {profile}");
                        let mut plugin = Plugin::new(shown, &path, Some(true)).known_as(format!("{profile}/{name}"));
                        // A program that says at run time what it adds.
                        plugin.closed = true;
                        found.push(plugin);
                    }
                }
            }
            found
        }
        Plugins::Grok => {
            let registry = read(&scene.own(".grok/installed-plugins/registry.json"));
            let settings = read(&scene.own(".grok/config.toml"));
            grok(scene, &registry, &settings)
        }
        Plugins::Hermes => {
            let settings = read(&scene.own(".hermes/config.yaml"));
            let on = strings(at(&settings, "plugins.enabled"));
            let off = strings(at(&settings, "plugins.disabled"));
            folders(&scene.own(".hermes/plugins"))
                .into_iter()
                .filter(|(_, path)| path.join("plugin.yaml").is_file())
                .map(|(name, path)| {
                    let enabled = on.contains(&name) && !off.contains(&name);
                    Plugin::new(&name, &path, Some(enabled)).known_as(name)
                })
                .collect()
        }
        Plugins::Kimi => {
            let list = read(&scene.own(".kimi-code/plugins/installed.json"));
            let mut found = Vec::new();
            for entry in array(&list, "plugins") {
                if let (Some(id), Some(root)) = (text(&entry, "id"), text(&entry, "root")) {
                    let enabled = entry.get("enabled") != Some(&Value::Bool(false));
                    found.push(Plugin::folder(scene, id, Path::new(root), Some(enabled)));
                }
            }
            found
        }
        Plugins::Kiro => {
            let list = read(&scene.own(".kiro/powers/installed.json"));
            array(&list, "installedPowers")
                .iter()
                .filter_map(|entry| text(entry, "name"))
                .filter(|name| !name.contains('/') && !name.starts_with('.'))
                .map(|name| (name, scene.own(".kiro/powers/installed").join(name)))
                .filter(|(_, root)| root.is_dir())
                .map(|(name, root)| Plugin::folder(scene, name, &root, Some(true)).known_as(name))
                .collect()
        }
        // The switch lives in the app's own database.
        Plugins::MiniMax => folders(&scene.own(".minimax/plugins"))
            .into_iter()
            .map(|(name, path)| Plugin::folder(scene, name, &path, None))
            .collect(),
        Plugins::OpenClaw => {
            let settings = read(&scene.own(".openclaw/openclaw.json"));
            openclaw(scene, &settings)
        }
        Plugins::OpenCode => {
            let mut found = Vec::new();
            let mut dirs = vec![(scene.own(".config/opencode"), true)];
            for dir in scene.project.map(Project::upward).unwrap_or_default() {
                if dir != home {
                    dirs.extend([(dir.join(".opencode"), true), (dir.to_path_buf(), false)]);
                }
            }
            for (dir, has_folder) in dirs {
                for name in ["opencode.jsonc", "opencode.json"] {
                    let path = dir.join(name);
                    let file = read(&path);
                    // The first key is the older one, which `opencode plugin` still writes.
                    for entry in ["plugin", "plugins"].iter().flat_map(|key| array(&file, key)) {
                        let first = entry.get(0).and_then(Value::as_str);
                        let name = entry.as_str().or(first).or_else(|| text(&entry, "package"));
                        found.extend(name.and_then(|name| package(scene, name, &path)));
                    }
                }
                if has_folder {
                    let files = programs(&dir.join("plugins"), &[]).into_iter();
                    let own = dir == scene.own(".config/opencode");
                    found.extend(files.map(|plugin| if own { plugin.put_by_hand() } else { plugin }));
                }
            }
            found
        }
        Plugins::Pi => {
            let mut dirs = vec![scene.own(".pi/agent")];
            // Without trust Pi leaves the project's own files alone.
            if scene.gate(Section::Plugins).is_none() {
                dirs.extend(scene.project.map(|project| project.cwd.join(".pi")));
            }
            let mut found = Vec::new();
            for dir in dirs {
                let path = dir.join("settings.json");
                for entry in array(&read(&path), "packages") {
                    let name = entry.as_str().or_else(|| text(&entry, "source"));
                    let Some((name, plugin)) = name.and_then(|name| Some((name, package(scene, name, &path)?))) else {
                        continue;
                    };
                    // What a project adds is removed there.
                    let removable = path.starts_with(scene.own(".pi/agent")) && plugin.summary.enabled != Some(false);
                    let id = match name.starts_with(['.', '/']) {
                        // The command takes a short path from the folder it runs in.
                        true => plugin.summary.path.clone(),
                        false => name.to_string(),
                    };
                    found.push(if removable { plugin.known_as(id) } else { plugin });
                }
                let files = programs(&dir.join("extensions"), &["index.ts", "index.js"]).into_iter();
                let own = dir == scene.own(".pi/agent");
                found.extend(files.map(|plugin| if own { plugin.put_by_hand() } else { plugin }));
            }
            found
        }
        Plugins::ZCode => {
            let settings = read(&scene.own(".zcode/cli/config.json"));
            let list = read(&scene.own(".zcode/cli/plugins/installed_plugins.json"));
            zcode(scene, &settings, &list)
        }
    };
    found.sort_by_key(|plugin| plugin.summary.name.to_lowercase());
    // The page looks plugins up by name, so two markets with the same plugin need two names.
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    for plugin in &mut found {
        let count = names.entry(plugin.summary.name.clone()).or_default();
        *count += 1;
        if *count > 1 {
            plugin.summary.name = format!("{} ({count})", plugin.summary.name);
        }
    }
    Some(found)
}

fn text<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value.get(field)?.as_str()
}

fn array(value: &Value, field: &str) -> Vec<Value> {
    value
        .get(field)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn folders(dir: &Path) -> Vec<(String, PathBuf)> {
    entries(dir)
        .into_iter()
        .filter(|(name, path)| !name.starts_with('.') && path.is_dir())
        .collect()
}

/// `enabledPlugins` from every settings file. Later files win.
fn switches(layers: &[Value]) -> BTreeMap<String, bool> {
    layers
        .iter()
        .filter_map(|layer| layer.get("enabledPlugins")?.as_object())
        .flatten()
        .filter_map(|(id, on)| Some((id.clone(), on.as_bool()?)))
        .collect()
}

fn short(id: &str) -> &str {
    id.split('@').next().unwrap_or(id)
}

fn listed(scene: &Scene, list: &Value, on: &BTreeMap<String, bool>) -> Vec<Plugin> {
    let keys = scene.project.map(Project::keys).unwrap_or_default();
    let mut found = Vec::new();
    for (id, installs) in list
        .get("plugins")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let chosen = installs.as_array().into_iter().flatten().find_map(|entry| {
            let elsewhere =
                text(entry, "projectPath").is_some_and(|path| !keys.iter().any(|key| key == path));
            Some((entry, text(entry, "installPath").filter(|_| !elsewhere)?))
        });
        if let Some((entry, root)) = chosen {
            let enabled = on.get(id) == Some(&true);
            let mut plugin = Plugin::folder(scene, short(id), Path::new(root), Some(enabled));
            // One added to a project is removed there.
            if text(entry, "projectPath").is_none() {
                plugin = plugin.known_as(id);
            }
            found.push(plugin);
        }
    }
    found
}

fn copilot(scene: &Scene, settings: &Value) -> Vec<Plugin> {
    let installed = scene.own(".copilot/installed-plugins");
    let root = |id: &str| {
        let Some((name, market)) = id.rsplit_once('@') else {
            return Some(installed.join("_direct").join(id));
        };
        let copy = installed.join(market).join(name);
        if copy.is_dir() {
            return Some(copy);
        }
        // A marketplace on this Mac is used where it is.
        let source = settings.get("extraKnownMarketplaces")?.get(market)?;
        let base = PathBuf::from(text(source.get("source")?, "path")?);
        if !scene.may_read(&base) {
            return None;
        }
        let list = [".claude-plugin", ".github/plugin", ".plugin", ""]
            .iter()
            .find_map(|dir| json(&base.join(dir).join("marketplace.json")).ok()?)?;
        let entry = array(&list, "plugins")
            .into_iter()
            .find(|entry| text(entry, "name") == Some(name))?;
        // Drops the `./` such lists start with.
        Some(base.join(text(&entry, "source")?).components().collect())
    };
    switches(std::slice::from_ref(settings))
        .into_iter()
        .filter_map(|(id, on)| {
            let root = root(&id).filter(|root| scene.may_read(root) && root.is_dir())?;
            Some(Plugin::folder(scene, short(&id), &root, Some(on)).known_as(id))
        })
        .collect()
}

fn grok(scene: &Scene, registry: &Value, settings: &Value) -> Vec<Plugin> {
    let on = strings(at(settings, "plugins.enabled"));
    let off = strings(at(settings, "plugins.disabled"));
    let enabled = |name: &str, id: &str| {
        let has = |list: &[String]| {
            list.iter()
                .any(|entry| entry == id || entry == name || short(entry) == name)
        };
        Some(has(&on) && !has(&off))
    };
    let mut found = Vec::new();
    for (id, repo) in registry
        .get("repos")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let Some(root) = text(repo, "path").map(Path::new) else {
            continue;
        };
        let names: Vec<&String> = repo
            .get("plugins")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|plugins| plugins.keys())
            .collect();
        for name in &names {
            let nested = root.join("plugins").join(name);
            let root = if names.len() > 1 && scene.may_read(&nested) && nested.is_dir() {
                nested
            } else {
                root.to_path_buf()
            };
            let plugin = Plugin::folder(scene, *name, &root, enabled(name, id)).known_as(*name);
            // Grok copies a local plugin again as long as its source is there.
            let source = at(repo, "kind.source_path").and_then(Value::as_str).map(Path::new);
            let lost = source.filter(|source| gone(scene.home, source) && gone(scene.home, &root));
            found.push(match lost {
                Some(source) => plugin.needs(source),
                None => plugin,
            });
        }
    }
    let mut dirs = vec![scene.own(".grok/plugins")];
    if scene.gate(Section::Plugins).is_none() {
        let project = scene.project.map(Project::in_repository);
        dirs.extend(
            project
                .into_iter()
                .flatten()
                .map(|dir| dir.join(".grok/plugins")),
        );
    }
    for (name, path) in dirs.iter().flat_map(|dir| folders(dir)) {
        let on = enabled(&name, &name);
        let plugin = Plugin::folder(scene, name, &path, on);
        let own = path.starts_with(&dirs[0]);
        found.push(if own { plugin.put_by_hand() } else { plugin });
    }
    found
}

fn openclaw(scene: &Scene, settings: &Value) -> Vec<Plugin> {
    let home = scene.home;
    let on = |id: &str| {
        let allowed = strings(at(settings, "plugins.allow"));
        let denied = strings(at(settings, "plugins.deny"));
        let entry = at(settings, "plugins.entries").and_then(|entries| entries.get(id));
        at(settings, "plugins.enabled") != Some(&Value::Bool(false))
            && entry.and_then(|entry| entry.get("enabled")) != Some(&Value::Bool(false))
            && (allowed.is_empty() || allowed.iter().any(|name| name == id))
            && !denied.iter().any(|name| name == id)
    };
    let extra = strings(at(settings, "plugins.load.paths"))
        .into_iter()
        .map(|path| match path.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(path),
        })
        .filter(|path| scene.may_read(path));
    let own = scene.own(".openclaw/extensions");
    let mut roots: Vec<PathBuf> = folders(&own)
        .into_iter()
        .map(|(_, path)| path)
        .collect();
    for path in extra {
        if path.join("openclaw.plugin.json").is_file() {
            roots.push(path);
        } else {
            roots.extend(folders(&path).into_iter().map(|(_, path)| path));
        }
    }
    roots
        .into_iter()
        .filter_map(|root| {
            let manifest = json(&root.join("openclaw.plugin.json")).ok().flatten()?;
            let id = text(&manifest, "id")?.to_string();
            let mut plugin = Plugin::new(&id, &root, Some(on(&id)));
            plugin.manifest = manifest;
            // Others stay where the user keeps them, and the agent has no record of installing them.
            Some(if root.starts_with(&own) { plugin.known_as(id) } else { plugin })
        })
        .collect()
}

fn zcode(scene: &Scene, settings: &Value, list: &Value) -> Vec<Plugin> {
    let on = switches(&[settings.get("plugins").cloned().unwrap_or_default()]);
    let hidden = strings(at(settings, "plugins.suppressedBuiltins"));
    let all_off = at(settings, "plugins.enabled") == Some(&Value::Bool(false));
    let mut found = Vec::new();
    let mut known = Vec::new();
    for entry in array(list, "plugins") {
        if let (Some(id), Some(root)) = (text(&entry, "id"), text(&entry, "installPath")) {
            let enabled = on.get(id) == Some(&true) && !all_off;
            let name = text(&entry, "name").unwrap_or(short(id));
            found.push(Plugin::folder(scene, name, Path::new(root), Some(enabled)).known_as(id));
            known.push(id.to_string());
        }
    }
    let cache = scene.own(".zcode/cli/plugins/cache").join(ZCODE_MARKET);
    for (name, folder) in folders(&cache) {
        let id = format!("{name}@{ZCODE_MARKET}");
        let chosen = on.get(&id).copied();
        let default = ZCODE_DEFAULTS.contains(&name.as_str());
        // The rest are only downloads waiting to be switched on.
        if known.contains(&id) || hidden.contains(&id) || !(default || chosen.is_some()) {
            continue;
        }
        if let Some((_, root)) = folders(&folder).pop() {
            let enabled = chosen.unwrap_or(default) && !all_off;
            found.push(Plugin::folder(scene, name, &root, Some(enabled)).known_as(id));
        }
    }
    found
}

/// A package or folder named in a settings file. A leading `-` switches one off.
fn package(scene: &Scene, name: &str, settings: &Path) -> Option<Plugin> {
    let (name, enabled) = match name.strip_prefix('-') {
        Some(name) => (name, false),
        None => (name, true),
    };
    if name.is_empty() || name.contains('*') {
        return None;
    }
    let local = name.strip_prefix("file://").unwrap_or(name);
    if local.starts_with(['.', '/']) {
        let root = tidy(&settings.parent()?.join(local));
        let shown = root.file_name()?.to_string_lossy().to_string();
        let mut plugin = Plugin::new(shown, &root, Some(enabled));
        plugin.closed = !scene.may_read(&root);
        // The ending of a script may be left out.
        let is_script = ["ts", "js", "mjs"].iter().any(|end| root.with_extension(end).exists());
        let lost = gone(scene.home, &root) && !is_script;
        return Some(if lost { plugin.needs(&root) } else { plugin });
    }
    // An address may carry a key, so only the last part is shown.
    let shown = match name.split_once("://") {
        Some((_, rest)) => rest.split(['?', '#']).next()?.rsplit('/').next()?,
        None => name.trim_start_matches("npm:"),
    };
    Some(Plugin::new(shown, settings, Some(enabled)))
}

/// Script files, and folders that hold one.
fn programs(dir: &Path, inside: &[&str]) -> Vec<Plugin> {
    entries(dir)
        .into_iter()
        .filter(|(name, _)| !name.starts_with('.') && name != "node_modules")
        .filter(|(name, path)| {
            if path.is_dir() {
                inside.is_empty()
                    || inside.iter().any(|name| path.join(name).is_file())
                    || path.join("package.json").is_file()
            } else {
                [".ts", ".js", ".mjs"].iter().any(|end| name.ends_with(end))
                    && !name.ends_with(".d.ts")
            }
        })
        .map(|(name, path)| Plugin::new(name, &path, Some(true)))
        .collect()
}

// ── Hooks kept as folders ──────────────────────────────────────────

pub(super) fn hermes_hooks(scene: &Scene, found: &mut Vec<Hook>, context: &mut AgentContext) {
    let path = scene.own(".hermes/config.yaml");
    let settings = match config(&path) {
        Ok(settings) => settings.unwrap_or_default(),
        Err(()) => {
            context.unreadable(Section::Hooks, &path);
            Value::Null
        }
    };
    let source = Source::new(scene.home, &path, Origin::Personal, scene.project).owned("hooks");
    if let Some(listed) = settings.get("hooks") {
        found.extend(super::hooks::collect(listed, Shape::Events, &source));
    }
    for (name, dir) in folders(&scene.own(".hermes/hooks")) {
        let file = dir.join("HOOK.yaml");
        let Ok(Some(description)) = config(&file) else {
            continue;
        };
        if !dir.join("handler.py").is_file() {
            continue;
        }
        let source = Source::new(scene.home, &file, Origin::Personal, scene.project);
        for event in strings(description.get("events")) {
            found.push(source.named(&event, &name));
        }
    }
}

pub(super) fn openclaw_hooks(scene: &Scene, found: &mut Vec<Hook>, context: &mut AgentContext) {
    let path = scene.own(".openclaw/openclaw.json");
    let settings = match config(&path) {
        Ok(settings) => settings.unwrap_or_default(),
        Err(()) => {
            context.unreadable(Section::Hooks, &path);
            Value::Null
        }
    };
    let internal = at(&settings, "hooks.internal").cloned().unwrap_or_default();
    let all_off = internal.get("enabled") == Some(&Value::Bool(false));
    let switch = |name: &str| {
        internal
            .get("entries")
            .and_then(|entries| entries.get(name)?.get("enabled")?.as_bool())
    };
    let own = scene.own(".openclaw");
    // Hooks in the workspace stay off until the user names them.
    let workspace = scene.places.workspace.clone().unwrap_or_else(|| own.join("workspace"));
    // An agent can work in the very folder of OpenClaw, where both are the same.
    let same = workspace.canonicalize().is_ok_and(|workspace| own.canonicalize().is_ok_and(|own| workspace == own));
    for (dir, default) in [
        Some((own.join("hooks"), true)),
        (!same).then(|| (workspace.join("hooks"), false)),
    ].into_iter().flatten() {
        for (name, dir) in folders(&dir) {
            let file = dir.join("HOOK.md");
            let Some(text) = sources::text(&file) else {
                continue;
            };
            let header = document(&text).header.unwrap_or_default();
            let header = serde_json::to_value(header).unwrap_or_default();
            let on = switch(&name).unwrap_or(default) && !all_off;
            let source = Source::new(scene.home, &file, Origin::Personal, scene.project)
                .gate((!on).then_some(Reason::TurnedOff));
            let events = strings(at(&header, "metadata.openclaw.events"));
            for event in events {
                found.push(source.named(&event, &name));
            }
        }
    }
}
