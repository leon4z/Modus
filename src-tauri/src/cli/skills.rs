// Purpose: `modus skill`. Skills on this Mac, where each one is, and those found on GitHub.

use super::agents::FromPlugins;
use crate::platform::config::compute_skill_hash;
use super::context::{absolute, input, Agents, Context};
use super::plan::{difference, Plan};
use super::reply::{hint, or_empty, table, Failure, Reply};
use crate::domains::discover;
use crate::domains::skills::creation::{self, EntryAction, NewFile};
use crate::domains::skills::repositories::trash_skill_path;
use crate::domains::skills::{self, OperationPreview, SkillEntry, SkillSourceEntry, SkillStatus};
use crate::platform::tool_adapters::members::split_member;
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use tauri::async_runtime::block_on;

/// How the domains name the folder every agent can share.
const SHARED: &str = "generic";
const FEATURED: &str = include_str!("../../../src/lib/features/discover/domain/skillCatalog.json");

#[derive(clap::Subcommand)]
pub(super) enum Command {
    /// List the Skills on this Mac and which agents have them
    List {
        #[command(flatten)]
        agents: Agents,
    },
    /// Show one Skill: every place it is in, its files and one of them, SKILL.md by default
    Show {
        name: String,
        #[command(flatten)]
        from: From,
        /// Another file of the Skill
        #[arg(long)]
        file: Option<String>,
    },
    /// Show how the copies of a Skill differ
    Diff { name: String },
    /// Search skills.sh
    Search { words: Vec<String> },
    /// List the Skills Modus recommends
    Featured,
    /// Look at Skills on GitHub before installing them
    Preview {
        /// `owner/repo`, or an address on github.com or skills.sh
        address: String,
        #[arg(long)]
        skill: Option<String>,
        #[arg(long, requires = "skill")]
        file: Option<String>,
    },
    /// Install a Skill from GitHub
    Install {
        /// `owner/repo`, or an address on github.com or skills.sh
        address: String,
        /// Which Skill, when there are several
        #[arg(long)]
        skill: Option<String>,
        #[command(flatten)]
        to: To,
    },
    /// Create a Skill from a SKILL.md
    Create {
        name: String,
        #[command(flatten)]
        to: To,
        /// Read SKILL.md from this file instead of standard input
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Copy a Skill of one agent to the shared folder, which many agents read
    Share {
        name: String,
        #[command(flatten)]
        from: From,
    },
    /// Link agents to a Skill in the shared folder
    Link {
        name: String,
        #[command(flatten)]
        agents: Agents,
    },
    /// Copy a Skill of one agent to others
    Copy {
        name: String,
        #[command(flatten)]
        from: From,
        #[command(flatten)]
        agents: Agents,
    },
    /// Rename a Skill an agent has for itself
    Rename {
        name: String,
        new_name: String,
        #[command(flatten)]
        from: From,
    },
    /// Take a Skill away from agents. Links are removed, copies go to the Trash
    Remove {
        name: String,
        #[command(flatten)]
        agents: Agents,
    },
    /// Delete a Skill everywhere. Links are removed, copies go to the Trash
    Delete { name: String },
    /// Keep one of several copies the same agent has, and move the others to the Trash
    Dedupe {
        name: String,
        /// The path of the copy to keep
        #[arg(long)]
        keep: String,
    },
    /// Show or set your note about a Skill. An empty text removes it
    Note { name: String, text: Option<String> },
    /// Write a file of a Skill, new or existing
    WriteFile {
        name: String,
        /// The path inside the Skill, such as `references/api.md`
        path: String,
        #[command(flatten)]
        from: From,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Rename a file or folder inside a Skill
    RenameFile {
        name: String,
        path: String,
        new_name: String,
        #[command(flatten)]
        from: From,
    },
    /// Move a file or folder inside a Skill to the Trash
    DeleteFile {
        name: String,
        path: String,
        #[command(flatten)]
        from: From,
    },
}

#[derive(clap::Args)]
pub(super) struct From {
    /// Which copy, when there are several: an agent id, `shared`, or its path
    #[arg(long, value_name = "AGENT|shared|PATH")]
    from: Option<String>,
}

#[derive(clap::Args)]
pub(super) struct To {
    /// Into the shared folder, which many agents read
    #[arg(long)]
    shared: bool,
    #[command(flatten)]
    agents: Agents,
}

pub(super) fn run(context: &Context, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::List { agents } => list(context, &agents),
        Command::Show { name, from, file } => show(context, &name, &from, file),
        Command::Diff { name } => diff(context, &name),
        Command::Search { words } => search(&words.join(" ")),
        Command::Featured => Ok(featured()),
        Command::Preview { address, skill, file } => preview(&address, skill.as_deref(), file.as_deref()),
        Command::Install { address, skill, to } => install(context, &address, skill.as_deref(), &to),
        Command::Create { name, to, file } => create(context, &name, &to, &input(file.as_deref())?),
        Command::Share { name, from } => share(context, &name, &from),
        Command::Link { name, agents } => link(context, &name, &agents),
        Command::Copy { name, from, agents } => copy(context, &name, &from, &agents),
        Command::Rename { name, new_name, from } => rename(context, &name, &new_name, &from),
        Command::Remove { name, agents } => remove(context, &name, &agents),
        Command::Delete { name } => delete(context, &name),
        Command::Dedupe { name, keep } => dedupe(context, &name, &keep),
        Command::Note { name, text } => note(context, &name, text),
        Command::WriteFile { name, path, from, file } => {
            write_file(context, &name, &path, &from, &input(file.as_deref())?)
        }
        Command::RenameFile { name, path, new_name, from } => rename_file(context, &name, &path, &new_name, &from),
        Command::DeleteFile { name, path, from } => delete_file(context, &name, &path, &from),
    }
}

/// One folder or link on disk, with everyone who finds the Skill there.
#[derive(Clone)]
struct Place {
    path: PathBuf,
    shared: bool,
    kind: &'static str,
    agents: Vec<String>,
    hash: Option<String>,
    leads_to: Option<String>,
}

impl Place {
    fn is_link(&self) -> bool {
        matches!(self.kind, "link" | "broken link")
    }

    /// Only members with an address of their own have it here.
    fn of_members(&self) -> bool {
        !self.shared && !self.agents.is_empty() && self.agents.iter().all(|agent| split_member(agent).1.is_some())
    }

    fn json(&self) -> Value {
        json!({
            "path": self.path, "shared": self.shared, "kind": self.kind, "agents": self.agents,
            "version": self.hash.as_deref().map(|hash| &hash[..hash.len().min(12)]), "links_to": self.leads_to,
        })
    }

    fn row(&self) -> [String; 4] {
        let version = self.hash.as_deref().map(|hash| hash[..hash.len().min(8)].to_string()).unwrap_or_default();
        let place = if self.shared { "shared" } else { "" };
        [self.path.display().to_string(), format!("{place} {}", self.kind).trim().into(), version, self.agents.join(", ")]
    }
}

/// Copies that agents could do without, because they read the same one from the shared folder.
pub(super) fn spare_copies(entry: &SkillEntry) -> Vec<Value> {
    let places = places(entry);
    let reads_same = |agent: &String, hash: &Option<String>| {
        places.iter().any(|place| place.shared && place.hash == *hash && place.agents.contains(agent))
    };
    // `skill remove` takes every copy of an agent, so one that differs keeps the others as well.
    let only = |agent: &String, hash: &Option<String>| {
        places.iter().filter(|place| !place.shared && place.agents.contains(agent)).all(|place| place.hash == *hash)
    };
    let spare = |place: &&Place| {
        let agents = &place.agents;
        place.kind == "copy" && !place.shared && place.hash.is_some() && !agents.is_empty()
            && agents.iter().all(|agent| reads_same(agent, &place.hash) && only(agent, &place.hash))
    };
    let shown = |place: &Place| json!({ "kind": "same_as_shared", "skill": entry.name, "toolIds": place.agents, "path": place.path });
    places.iter().filter(spare).map(shown).collect()
}

/// Skills only this agent has, of which it gets the same one from a plugin.
pub(super) fn same_as_plugin(entries: &[SkillEntry], agent: &str, from: &FromPlugins) -> Vec<Value> {
    let mut found = Vec::new();
    for item in &from.skills {
        let Some(folder) = Path::new(&item.path).parent().filter(|_| item.path.ends_with("/SKILL.md")) else { continue };
        let Some(entry) = entries.iter().find(|entry| folder.file_name().is_some_and(|name| name == entry.name.as_str())) else { continue };
        let has: Vec<Place> = places(entry).into_iter().filter(|place| place.agents.iter().any(|id| id == agent)).collect();
        let hash = compute_skill_hash(folder).ok();
        // `skill remove` takes all of them, and others may read the same folder.
        let spare = hash.is_some() && has.iter().all(|place| {
            !place.shared && place.agents.len() == 1 && compute_skill_hash(&place.path).ok() == hash
        });
        if let (true, Some(place)) = (spare, has.first()) {
            found.push(json!({ "kind": "same_as_plugin", "skill": entry.name, "toolIds": [agent], "path": place.path, "plugin": item.plugin }));
        }
    }
    found
}

/// Where the agents have it. Members with an address of their own are left out, so that a command
/// which does not name one cannot change their files.
fn places(entry: &SkillEntry) -> Vec<Place> {
    places_of(entry, &entry.tool_statuses)
}

/// The same, with the members as well.
fn all_places(entry: &SkillEntry) -> Vec<Place> {
    let everyone: Vec<_> = entry.tool_statuses.iter().chain(&entry.member_statuses).cloned().collect();
    places_of(entry, &everyone)
}

fn places_of(entry: &SkillEntry, tools: &[skills::ToolSkillStatus]) -> Vec<Place> {
    let mut found: Vec<Place> = Vec::new();
    let mut add = |agent: Option<&str>, source: &SkillSourceEntry| {
        if source.path.is_empty() || matches!(source.status, SkillStatus::NoVariant | SkillStatus::VariantNotInstalled) {
            return;
        }
        let path = PathBuf::from(&source.path);
        if !found.iter().any(|place| place.path == path) {
            let link = path.is_symlink();
            found.push(Place {
                kind: match source.status {
                    SkillStatus::BrokenSymlink => "broken link",
                    _ if link => "link",
                    _ => "copy",
                },
                leads_to: link.then(|| std::fs::read_link(&path).ok()).flatten().map(|to| to.display().to_string()),
                shared: source.path_origin == SHARED,
                hash: source.content_hash.clone(),
                agents: vec![],
                path: path.clone(),
            });
        }
        if let (Some(agent), Some(place)) = (agent, found.iter_mut().find(|place| place.path == path)) {
            if !place.agents.iter().any(|known| known == agent) {
                place.agents.push(agent.into());
            }
        }
    };
    for source in &entry.shared_sources {
        add(None, source);
    }
    for tool in tools {
        for source in &tool.sources {
            add(Some(&tool.tool_id), source);
        }
        if let (true, Some(path)) = (tool.sources.is_empty(), &tool.path) {
            let source = SkillSourceEntry {
                tool_id: tool.tool_id.clone(),
                tool_name: tool.tool_name.clone(),
                status: tool.status.clone(),
                path: path.clone(),
                path_origin: tool.path_origin.clone(),
                updated_at: None,
                content_hash: tool.content_hash.clone(),
                symlink_target: None,
                raw_link_target: None,
            };
            add(Some(&tool.tool_id), &source);
        }
    }
    found
}

fn find(context: &Context, name: &str) -> Result<(SkillEntry, Vec<Place>), Failure> {
    let entries = skills::scan_skill_inventory_domain(&context.registry())?.skills;
    let entry = entries.into_iter().find(|entry| entry.name == name).ok_or_else(|| {
        Failure::usage("unknown_skill", format!("There is no Skill `{name}`. See `modus skill list`."))
    })?;
    let places = all_places(&entry);
    Ok((entry, places))
}

/// The members that have it in a place of their own.
fn owners(places: &[Place]) -> Vec<String> {
    places.iter().filter(|place| place.of_members()).flat_map(|place| place.agents.clone()).collect()
}

/// The real folder that was asked for, never a link to it.
fn choose(places: &[Place], from: &From, wanted: impl Fn(&Place) -> bool) -> Result<Place, Failure> {
    let real = || places.iter().filter(|place| !place.is_link());
    let behind = |place: &Place| {
        let to = place.path.canonicalize().ok()?;
        real().find(|real| real.path.canonicalize().is_ok_and(|path| path == to)).cloned()
    };
    let asked = |place: &&Place| match from.from.as_deref() {
        None => !place.of_members(),
        Some("shared") => place.shared,
        Some(from) => place.agents.iter().any(|agent| agent == from) || place.path == absolute(from),
    };
    let mut found: Vec<Place> = Vec::new();
    for place in places.iter().filter(asked) {
        let place = if place.is_link() { behind(place) } else { Some(place.clone()) };
        found.extend(place.filter(|place| wanted(place) && !found.iter().any(|known| known.path == place.path)));
    }
    match &found[..] {
        [one] => Ok(one.clone()),
        [] if from.from.is_none() && places.iter().any(Place::of_members) => Err(Failure::usage(
            "no_such_copy",
            format!("Only members of an agent have this Skill. Choose one with --from: {}", owners(places).join(", ")),
        )),
        [] => Err(Failure::usage("no_such_copy", "There is no such copy that this can be done with. See `modus skill show`.")),
        several => {
            let paths: Vec<_> = several.iter().map(|place| place.path.display().to_string()).collect();
            Err(Failure::usage("which_copy", format!("There are several copies. Choose one with --from: {}", paths.join(", "))))
        }
    }
}

/// The copy to change. A member whose folder is that of others is only changed there.
fn choose_to_change(context: &Context, places: &[Place], from: &From, wanted: impl Fn(&Place) -> bool) -> Result<Place, Failure> {
    let linked = |address: &str| context.registry().members().iter().any(|member| member.linked && member.address == address);
    if from.from.as_deref().is_some_and(linked) {
        return Err("member_linked".into());
    }
    choose(places, from, wanted)
}

/// What the domain would do, or why it does not.
fn allowed(result: Result<OperationPreview, String>) -> Result<OperationPreview, Failure> {
    let preview = result?;
    match preview.blocked.first() {
        Some(blocked) => Err(blocked.reason.raw.clone().unwrap_or_else(|| blocked.reason.code.clone()).into()),
        None => Ok(preview),
    }
}

fn target(preview: &OperationPreview) -> String {
    preview.changes.last().map(|change| change.path.clone()).unwrap_or_default()
}

fn list(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    let agents: Vec<String> = context.agents_or_members(asked)?.into_iter().map(|tool| tool.id).collect();
    let notes = skills::get_all_skill_notes();
    let (mut found, mut rows) = (Vec::new(), Vec::new());
    for entry in skills::scan_skill_inventory_domain(&context.registry())?.skills {
        let places = all_places(&entry);
        let mut has: Vec<&str> = Vec::new();
        for agent in places.iter().flat_map(|place| &place.agents) {
            if !has.contains(&agent.as_str()) {
                has.push(agent);
            }
        }
        if !asked.is_empty() && !has.iter().any(|agent| agents.iter().any(|asked| asked == agent)) {
            continue;
        }
        let shared = places.iter().any(|place| place.shared);
        let problems: Vec<_> = entry.problems.iter().map(|problem| problem.kind).collect();
        rows.push([entry.name.clone(), if shared { "shared".into() } else { String::new() }, has.join(", "), problems.join(", ")]);
        found.push(json!({
            "name": entry.name, "description": entry.description, "shared": shared, "agents": has,
            "problems": problems, "note": notes.get(&entry.name),
        }));
    }
    let text = if rows.is_empty() { "No Skills found.".into() } else { table(&rows) };
    Ok(Reply::new(json!({ "skills": found }), text))
}

/// A path inside a Skill and nowhere else.
fn inside(path: &str) -> Result<String, Failure> {
    let path = path.trim_end_matches('/');
    let plain = !path.is_empty() && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)));
    if plain { Ok(path.into()) } else { Err(Failure::usage("unsafe_path", "Use a path inside the Skill, such as `references/api.md`.")) }
}

/// Links inside a Skill can lead anywhere on this Mac, also to things that are not for agents.
fn stays_inside(folder: &Path, path: &str) -> Result<(), Failure> {
    let full = folder.join(path);
    let real = full.ancestors().find_map(|part| part.canonicalize().ok());
    let folder = folder.canonicalize().map_err(|_| Failure::from("unreadable"))?;
    let broken = full.is_symlink() && !full.exists();
    if real.is_some_and(|real| real.starts_with(folder)) && !broken { Ok(()) } else { Err("unsafe_path".into()) }
}

fn show(context: &Context, name: &str, from: &From, file: Option<String>) -> Result<Reply, Failure> {
    let (entry, places) = find(context, name)?;
    let shown = match choose(&places, from, |_| true) {
        // Any of them will do as long as they are the same.
        Err(failure) if failure.code == "which_copy" && !entry.problems.iter().any(|problem| problem.kind == "different_copies") => {
            places.iter().find(|place| !place.is_link()).cloned().ok_or(failure)?
        }
        // Nothing but broken links.
        Err(failure) if failure.code == "no_such_copy" && from.from.is_none() => {
            let rows = table(&places.iter().map(Place::row).collect::<Vec<_>>());
            let places: Vec<_> = places.iter().map(Place::json).collect();
            return Ok(Reply::new(json!({ "name": entry.name, "places": places, "content": null }), rows));
        }
        other => other?,
    };
    let path = shown.path.to_string_lossy().into_owned();
    let files: Vec<String> = skills::list_skill_files_domain(path.clone()).into_iter().filter(|file| !file.is_dir).map(|file| file.relative_path).collect();
    let file = inside(file.as_deref().unwrap_or("SKILL.md"))?;
    if file != "SKILL.md" {
        stays_inside(&shown.path, &file)?;
    }
    let content = skills::read_skill_file_domain(path.clone(), file.clone())?;
    let note = skills::get_skill_note(entry.name.clone());
    let mut text = table(&places.iter().map(Place::row).collect::<Vec<_>>());
    if !note.is_empty() {
        text.push_str(&format!("\n\nNote: {note}"));
    }
    text.push_str(&format!("\n\nFiles: {}\n\n--- {path}/{file}\n{content}", files.join(", ")));
    let json = json!({
        "name": entry.name, "description": entry.description, "note": note, "problems": entry.problems.iter().map(|problem| problem.kind).collect::<Vec<_>>(),
        "places": places.iter().map(Place::json).collect::<Vec<_>>(), "path": path, "files": files, "file": file, "content": content,
    });
    Ok(Reply::new(json, text))
}

fn texts(folder: &Path) -> BTreeMap<String, String> {
    let files = skills::list_skill_files_domain(folder.to_string_lossy().into_owned());
    let read = |path: String| {
        let text = std::fs::read(folder.join(&path)).ok().map(|data| discover::readable(&data).unwrap_or_else(|_| format!("({} bytes, not shown)", data.len())));
        (path, text.unwrap_or_default())
    };
    files.into_iter().filter(|file| !file.is_dir).map(|file| read(file.relative_path)).collect()
}

fn diff(context: &Context, name: &str) -> Result<Reply, Failure> {
    let (_, places) = find(context, name)?;
    let real: Vec<&Place> = places.iter().filter(|place| !place.is_link()).collect();
    let mut versions: Vec<Vec<&Place>> = Vec::new();
    for place in real {
        match versions.iter_mut().find(|version| version[0].hash == place.hash) {
            Some(version) => version.push(place),
            None => versions.push(vec![place]),
        }
    }
    let Some((first, others)) = versions.split_first() else {
        return Err("no_such_copy".into());
    };
    let named = |version: &[&Place]| version.iter().map(|place| place.path.display().to_string()).collect::<Vec<_>>();
    if others.is_empty() {
        return Ok(Reply::new(json!({ "versions": [{ "paths": named(first) }] }), "Every copy is the same."));
    }
    let base = texts(&first[0].path);
    let mut found = vec![json!({ "paths": named(first) })];
    let mut text = format!("Compared with {}\n", named(first).join(", "));
    for version in others {
        let own = texts(&version[0].path);
        let names: std::collections::BTreeSet<_> = base.keys().chain(own.keys()).collect();
        let mut files = Vec::new();
        text.push_str(&format!("\n=== {}\n", named(version).join(", ")));
        for name in names {
            let (before, after) = (base.get(name), own.get(name));
            if before == after {
                continue;
            }
            let change = match (before, after) {
                (None, _) => "only here",
                (_, None) => "missing here",
                _ => "different",
            };
            let changed = difference(before.map_or("", |text| text), after.map_or("", |text| text));
            text.push_str(&format!("--- {name} ({change})\n{changed}\n"));
            files.push(json!({ "file": name, "change": change, "diff": changed }));
        }
        found.push(json!({ "paths": named(version), "files": files }));
    }
    Ok(Reply::new(json!({ "versions": found }), text.trim_end()))
}

fn search(words: &str) -> Result<Reply, Failure> {
    if words.trim().len() < 2 {
        return Err(Failure::usage("no_words", "Say what to search for."));
    }
    let found = block_on(discover::find_skills(words))?;
    let row = |skill: &discover::Match| [format!("{}/{}", skill.repo, skill.skill), format!("{} installs", skill.installs)];
    let text = if found.is_empty() { "Nothing found.".into() } else { table(&found.iter().map(row).collect::<Vec<_>>()) };
    let text = format!("{text}\n\nLook first: modus skill preview OWNER/REPO --skill NAME");
    Ok(Reply::new(json!({ "skills": found }), text))
}

fn featured() -> Reply {
    let all: Vec<Value> = serde_json::from_str(FEATURED).unwrap_or_default();
    let shown: Vec<Value> = all.iter().map(|skill| json!({
        "repo": skill["repo"], "skill": skill["skill"], "category": skill["category"], "description": skill["en"],
    })).collect();
    let row = |skill: &Value| [
        format!("{} --skill {}", or_empty(skill["repo"].as_str()), or_empty(skill["skill"].as_str())),
        or_empty(skill["description"].as_str()),
    ];
    let text = table(&shown.iter().map(row).collect::<Vec<_>>());
    Reply::new(json!({ "skills": shown }), text)
}

/// The Skill an address and `--skill` mean, and all that were found there.
fn remote(address: &str, name: Option<&str>) -> Result<(discover::Remote, Option<usize>), Failure> {
    let found = block_on(discover::current(address))?;
    let at = |fits: &dyn Fn(&discover::Skill) -> bool| found.skills.iter().position(|skill| fits(skill));
    let picked = match name {
        Some(name) => {
            let known = at(&|skill| skill.name == name).or_else(|| at(&|skill| skill.folder.rsplit('/').next() == Some(name)));
            Some(known.ok_or("not_found")?)
        }
        None => match &found.picked {
            Some(folder) => at(&|skill| skill.folder == *folder),
            None => (found.skills.len() == 1).then_some(0),
        },
    };
    Ok((found, picked))
}

fn about(skill: &discover::Skill) -> Vec<String> {
    let mut notes = vec!["Skills are instructions your agents follow. Read this one before you trust it.".to_string()];
    let scripts = discover::scripts(skill);
    if !scripts.is_empty() {
        notes.push(format!("It has scripts your agents may run: {}", scripts.join(", ")));
    }
    if discover::starts_commands(skill) {
        notes.push("It runs commands as soon as an agent loads it.".into());
    }
    if !skill.skipped.is_empty() {
        notes.push(format!("Left out, because they are links or too large: {}", skill.skipped.join(", ")));
    }
    notes
}

fn preview(address: &str, name: Option<&str>, file: Option<&str>) -> Result<Reply, Failure> {
    let (found, picked) = remote(address, name)?;
    let Some(skill) = picked.map(|at| &found.skills[at]) else {
        let rows: Vec<_> = found.skills.iter().map(|skill| [skill.name.clone(), skill.description.chars().take(100).collect()]).collect();
        let skills: Vec<_> = found.skills.iter().map(|skill| json!({ "name": skill.name, "folder": skill.folder, "description": skill.description })).collect();
        return Ok(Reply::new(json!({ "repo": found.repo, "branch": found.branch, "skills": skills }), table(&rows)));
    };
    let file = file.unwrap_or("SKILL.md");
    let content = discover::readable(&skill.files.get(file).ok_or("not_found")?.data)?;
    let (notes, files) = (about(skill), skill.files.keys().cloned().collect::<Vec<_>>());
    let text = format!("{} from {}\n{}\n\nFiles: {}\n\n--- {file}\n{content}", skill.name, found.repo, notes.join("\n"), files.join(", "));
    let json = json!({
        "repo": found.repo, "branch": found.branch, "name": skill.name, "description": skill.description,
        "files": files, "scripts": discover::scripts(skill), "runs_commands_on_load": discover::starts_commands(skill),
        "file": file, "content": content,
    });
    Ok(Reply::new(json, text))
}

/// OpenClaw can be set to let an agent use certain Skills only.
fn note_if_not_allowed(context: &Context, id: &str, name: &str, plan: &mut Plan) {
    let only = context.registry().members().into_iter().find(|member| member.address == id).and_then(|member| member.only_skills);
    if only.is_some_and(|only| !only.iter().any(|known| known == name)) {
        plan.note(format!("{id} only uses the Skills its settings name, and {name} is not one of them. Modus does not change that list."));
    }
}

/// The folders to write to, one for each place that was asked for.
fn destinations(context: &Context, name: &str, to: &To, plan: &mut Plan, same: impl Fn(&Path) -> bool) -> Result<Vec<(String, PathBuf)>, Failure> {
    if !to.shared && to.agents.is_empty() {
        return Err(Failure::usage("no_agent", "Say where: --shared for the folder many agents read, or --agent ID."));
    }
    let mut asked: Vec<String> = if to.agents.is_empty() { vec![] } else { context.chosen_members(&to.agents)?.into_iter().map(|tool| tool.id).collect() };
    if to.shared {
        asked.insert(0, SHARED.into());
    }
    let (places, readers) = creation::places(&context.registry(), name);
    if to.shared {
        plan.note(format!("Agents that read the shared folder on their own: {}. Others need `modus skill link`.", if readers.is_empty() { "none".into() } else { readers.join(", ") }));
    }
    let mut found = Vec::new();
    for id in asked {
        note_if_not_allowed(context, &id, name, plan);
        let label = if id == SHARED { "The shared folder" } else { &id };
        let Some(place) = places.iter().find(|place| place.id == id) else {
            if to.agents.all() {
                plan.note(format!("{label} is left out. Modus cannot add Skills there."));
                continue;
            }
            return Err(Failure::usage("read_only", format!("{label}: Modus cannot add Skills there.")));
        };
        match place.existing.first() {
            None => found.push((id, place.root.clone())),
            Some(path) if same(path) => plan.note(format!("{label} already has this Skill.")),
            Some(path) if to.agents.all() => plan.note(format!("{label} is left out. It has another Skill with this name at {}.", path.display())),
            Some(path) => {
                return Err(Failure { code: "skill_exists".into(), message: format!("{label} already has a Skill with this name at {}. Modus never replaces one.", path.display()), exit: super::reply::FAILED })
            }
        }
    }
    Ok(found)
}

fn agents_of(id: &str) -> Vec<String> {
    if id == SHARED { vec![] } else { vec![id.into()] }
}

fn install(context: &Context, address: &str, name: Option<&str>, to: &To) -> Result<Reply, Failure> {
    // Downloaded before anything is locked. The code covers every byte of it.
    let (found, picked) = remote(address, name)?;
    let Some(skill) = picked.map(|at| &found.skills[at]) else {
        let names: Vec<_> = found.skills.iter().map(|skill| skill.name.as_str()).collect();
        return Err(Failure::usage("which_skill", format!("Choose one with --skill: {}", names.join(", "))));
    };
    context.change(|| {
        let mut plan = Plan::new(format!("Install the Skill {} from {}", skill.name, found.repo));
        for note in about(skill) {
            plan.note(note);
        }
        for (path, file) in &skill.files {
            plan.seal.add(path);
            plan.seal.add([u8::from(file.runs)]);
            plan.seal.add(&file.data);
        }
        for (id, root) in destinations(context, &skill.name, to, &mut plan, |path| discover::is_same(skill, path))? {
            let detail = hint(&format!("{} files. Read them with `modus skill preview {address} --skill {}`", skill.files.len(), skill.name));
            plan.step("create", root.join(&skill.name).display().to_string(), &agents_of(&id), detail, move || {
                let files: Vec<NewFile> = skill.files.iter().map(|(path, file)| NewFile { path, data: &file.data, runs: file.runs }).collect();
                context.on(&id, |registry, agent| creation::add(registry, agent, &root, &skill.name, &files)).map(|_| None)
            });
        }
        Ok(plan)
    })
}

fn create(context: &Context, name: &str, to: &To, content: &str) -> Result<Reply, Failure> {
    creation::check_new(name, content)?;
    context.change(|| {
        let mut plan = Plan::new(format!("Create the Skill {name}"));
        plan.seal.add(content);
        for (id, root) in destinations(context, name, to, &mut plan, |_| false)? {
            let target = root.join(name).join("SKILL.md").display().to_string();
            plan.step("create", target, &agents_of(&id), difference("", content), move || {
                context.on(&id, |registry, agent| creation::save(registry, agent.into(), root, name.into(), content.into())).map(|_| None)
            });
        }
        Ok(plan)
    })
}

fn share(context: &Context, name: &str, from: &From) -> Result<Reply, Failure> {
    context.change(|| {
        let (_, places) = find(context, name)?;
        if places.iter().any(|place| place.shared) {
            return Err(Failure::usage("skill_exists", "The shared folder already has this Skill. Use `modus skill link` to give it to more agents."));
        }
        let source = choose(&places, from, |place| !place.shared)?;
        let mut plan = Plan::new(format!("Copy {name} to the shared folder"));
        let (preview, revision) = shared_change(context, name, &source.path, false, None)?;
        plan.seal.add_path(&source.path)?;
        plan.note(format!("The original stays at {}. To keep one copy only, remove it and link to the shared one.", source.path.display()));
        plan.step("create", target(&preview), &[], format!("copy of {}", source.path.display()), move || {
            shared_change(context, name, &source.path, false, Some(revision)).map(|_| None)
        });
        Ok(plan)
    })
}

fn shared_change(context: &Context, name: &str, path: &Path, remove: bool, expected: Option<String>) -> Result<(OperationPreview, String), String> {
    context.on_skill(path, |registry| creation::shared_change(registry, name.into(), path.into(), remove, expected, &trash_skill_path))
}

/// Runs `check` for every agent. With `all`, an agent it does not work for is only mentioned.
fn for_agents<'a>(context: &Context, asked: &Agents, plan: &mut Plan<'a>, mut check: impl FnMut(&mut Plan<'a>, &str) -> Result<(), Failure>) -> Result<(), Failure> {
    for tool in context.chosen_members(asked)? {
        match check(plan, &tool.id) {
            Err(failure) if asked.all() => plan.note(format!("{} is left out. {}", tool.id, failure.message)),
            other => other?,
        }
    }
    Ok(())
}

fn link(context: &Context, name: &str, asked: &Agents) -> Result<Reply, Failure> {
    context.change(|| {
        let (_, places) = find(context, name)?;
        let mut plan = Plan::new(format!("Link agents to the shared Skill {name}"));
        for_agents(context, asked, &mut plan, |plan, id| {
            let has = |place: &&Place| place.agents.iter().any(|agent| agent == id);
            if let Some(place) = places.iter().find(|place| has(place) && (place.shared || place.kind == "link")) {
                let how = if place.shared { "reads the shared folder" } else { "is linked" };
                plan.note(format!("{id} already {how}."));
                return Ok(());
            }
            let link = |dry| context.on(id, |registry, agent| skills::link_shared_skill_to_tool_domain(registry, name.into(), agent.into(), dry));
            let path = target(&allowed(link(true))?);
            note_if_not_allowed(context, id, name, plan);
            let owner = id.to_string();
            let shared = places.iter().find(|place| place.shared).ok_or("no_such_copy")?;
            plan.seal.add_path(&shared.path)?;
            // It can be a link itself, and then what agents load is somewhere else.
            plan.seal.add_path(&shared.path.canonicalize().map_err(|_| Failure::from("unreadable"))?)?;
            let shared = shared.path.display();
            plan.step("link", path, &[id.into()], format!("to {shared}"), move || {
                context.on(&owner, |registry, agent| skills::link_shared_skill_to_tool_domain(registry, name.into(), agent.into(), false)).map(|_| None)
            });
            Ok(())
        })?;
        Ok(plan)
    })
}

fn copy(context: &Context, name: &str, from: &From, asked: &Agents) -> Result<Reply, Failure> {
    context.change(|| {
        let (_, places) = find(context, name)?;
        let source = choose(&places, from, |place| !place.shared).map_err(|failure| {
            if failure.code == "no_such_copy" && places.iter().any(|place| place.shared) {
                return Failure::usage("only_shared", "This Skill is in the shared folder. Use `modus skill link` instead.");
            }
            failure
        })?;
        let mut plan = Plan::new(format!("Copy the Skill {name}"));
        plan.seal.add_path(&source.path)?;
        let path = source.path.to_string_lossy().into_owned();
        for_agents(context, asked, &mut plan, |plan, id| {
            if source.agents.iter().any(|agent| agent == id) {
                plan.note(format!("{id} already has this copy."));
                return Ok(());
            }
            let preview = allowed(context.on(id, |registry, agent| skills::copy_skill_to_tool_domain(registry, name.into(), agent.into(), path.clone(), true)))?;
            note_if_not_allowed(context, id, name, plan);
            let (owner, path) = (id.to_string(), path.clone());
            plan.step("create", target(&preview), &[id.into()], format!("copy of {path}"), move || {
                context.on(&owner, |registry, agent| skills::copy_skill_to_tool_domain(registry, name.into(), agent.into(), path, false)).map(|_| None)
            });
            Ok(())
        })?;
        Ok(plan)
    })
}

fn rename(context: &Context, name: &str, new_name: &str, from: &From) -> Result<Reply, Failure> {
    context.change(|| {
        let (_, places) = find(context, name)?;
        let source = choose_to_change(context, &places, from, |place| !place.shared)?;
        let path = source.path.to_string_lossy().into_owned();
        allowed(context.on_skill(&source.path, |registry| skills::rename_skill_source_domain(registry, name.into(), path.clone(), new_name.into(), true)))?;
        let mut plan = Plan::new(format!("Rename the Skill {name}"));
        plan.seal.add_path(&source.path)?;
        plan.note("Links other agents have to this folder will break.");
        plan.note("The name inside SKILL.md stays. Change it with `modus skill write-file`.");
        plan.step("rename", path.clone(), &source.agents, format!("to {new_name}"), move || {
            context.on_skill(&source.path, |registry| skills::rename_skill_source_domain(registry, name.into(), path, new_name.into(), false)).map(|_| None)
        });
        Ok(plan)
    })
}

/// Takes one place away from an agent. A link never touches what it leads to.
fn take<'a>(context: &'a Context, plan: &mut Plan<'a>, name: &'a str, place: &Place, agent: &str, failed: Rc<Cell<bool>>) -> Result<(), Failure> {
    let path = place.path.to_string_lossy().into_owned();
    let is_link = place.is_link();
    let act = move |agent: String, path: String, dry: bool| {
        context.on(&agent, |registry, agent| {
            if is_link {
                skills::uninstall_skill_v2_domain(registry, name.into(), agent.into(), Some(path), dry)
            } else {
                skills::delete_skill_from_tool_v2_domain(registry, name.into(), agent.into(), Some(path), dry, &trash_skill_path)
            }
        })
    };
    allowed(act(agent.into(), path.clone(), true))?;
    plan.seal.add_path(&place.path)?;
    let detail = match &place.leads_to {
        Some(to) => format!("link to {to}"),
        None => "to the Trash".into(),
    };
    let agent = agent.to_string();
    plan.step("delete", path.clone(), &place.agents, detail, move || {
        let done = act(agent, path, false);
        failed.set(failed.get() || done.is_err());
        done.map(|_| None)
    });
    Ok(())
}

fn remove(context: &Context, name: &str, asked: &Agents) -> Result<Reply, Failure> {
    context.change(|| {
        let (_, places) = find(context, name)?;
        let mut plan = Plan::new(format!("Take the Skill {name} away from agents"));
        let mut taken: Vec<PathBuf> = Vec::new();
        let chosen: Vec<String> = context.chosen_members(asked)?.into_iter().map(|tool| tool.id).collect();
        for_agents(context, asked, &mut plan, |plan, id| {
            let has: Vec<&Place> = places.iter().filter(|place| place.agents.iter().any(|agent| agent == id)).collect();
            let own: Vec<&&Place> = has.iter().filter(|place| !place.shared).collect();
            match (&own[..], &has[..]) {
                ([], []) => {
                    let members: Vec<_> = owners(&places).into_iter().filter(|member| split_member(member).0 == id).collect();
                    let hint = if members.is_empty() { String::new() } else { format!(" Name a member to take it from: {}.", members.join(", ")) };
                    plan.note(format!("{id} does not have this Skill.{hint}"));
                }
                ([], _) => return Err("direct_shared_reader_without_tool_link".into()),
                (_, has) if has.iter().any(|place| place.shared) => plan.note(format!("{id} also reads the shared folder, so it still has the Skill from there.")),
                _ => {}
            }
            for place in own {
                if taken.contains(&place.path) {
                    continue;
                }
                taken.push(place.path.clone());
                let others: Vec<_> = place.agents.iter().filter(|agent| !chosen.contains(agent)).cloned().collect();
                if !others.is_empty() {
                    plan.note(format!("{} use the same folder and lose the Skill too.", others.join(", ")));
                }
                take(context, plan, name, place, id, Rc::default())?;
            }
            Ok(())
        })?;
        Ok(plan)
    })
}

fn delete(context: &Context, name: &str) -> Result<Reply, Failure> {
    context.change(|| {
        let (_, places) = find(context, name)?;
        let mut plan = Plan::new(format!("Delete the Skill {name} everywhere"));
        let (kept, places): (Vec<Place>, Vec<Place>) = places.into_iter().partition(Place::of_members);
        let (broken, kept): (Vec<Place>, Vec<Place>) = kept.into_iter().partition(|place| {
            place.is_link() && places.iter().any(|gone| gone.shared && gone.path.canonicalize().ok() == place.path.canonicalize().ok())
        });
        if !broken.is_empty() {
            plan.note(format!("The links of {} will lead nowhere.", owners(&broken).join(", ")));
        }
        if !kept.is_empty() {
            if places.is_empty() {
                let members = owners(&kept).join(",");
                return Err(Failure::usage("no_such_copy", format!("Only members of an agent have this Skill. Use `modus skill remove {name} --agent {members}`.")));
            }
            plan.note(format!("Stays with {}. Take it away there with `modus skill remove {name} --agent ID`.", owners(&kept).join(", ")));
        }
        let failed = Rc::new(Cell::new(false));
        let shared: Vec<&Place> = places.iter().filter(|place| place.shared).collect();
        let mut own: Vec<&Place> = places.iter().filter(|place| !place.shared).collect();
        // Links first, so that none is left broken when a later step fails.
        own.sort_by_key(|place| !place.is_link());
        let mut paths = Vec::new();
        for place in own {
            let Some(agent) = place.agents.first() else { continue };
            // A folder of this agent that is itself a link to the shared one goes with it.
            let same = |shared: &&&Place| shared.path.canonicalize().ok() == place.path.canonicalize().ok();
            if !place.is_link() && shared.iter().find(same).is_some() {
                continue;
            }
            match take(context, &mut plan, name, place, agent, failed.clone()) {
                Ok(()) => paths.push(place.path.clone()),
                Err(failure) => {
                    failed.set(true);
                    plan.note(format!("{} stays. {}", place.path.display(), failure.message));
                }
            }
        }
        for place in shared {
            let (preview, _) = shared_change(context, name, &place.path, true, None)?;
            let users = preview.message.unwrap_or_default();
            if !users.is_empty() {
                plan.note(format!("Used from the shared folder by: {}", users.lines().collect::<Vec<_>>().join(", ")));
            }
            plan.seal.add_path(&place.path)?;
            paths.push(place.path.clone());
            let (path, failed) = (place.path.clone(), failed.clone());
            let detail = if place.is_link() { "link, kept with the backups of Modus" } else { "to the Trash" };
            plan.step("delete", path.display().to_string(), &[], detail, move || {
                // The links are gone by now, so the domain has to look again.
                let done = shared_change(context, name, &path, true, None)
                    .and_then(|(_, revision)| shared_change(context, name, &path, true, Some(revision)));
                failed.set(failed.get() || done.is_err());
                done.map(|_| None)
            });
        }
        if paths.is_empty() {
            return Err("read_only".into());
        }
        let note = skills::get_skill_note(name.into());
        if !failed.get() && kept.is_empty() && !note.is_empty() {
            plan.seal.add(&note);
            plan.step("delete", "your note", &[], "", move || {
                if failed.get() {
                    return Ok(Some("kept, because the Skill is still there".into()));
                }
                crate::platform::config::update_config(|config| {
                    if config.skill_notes.get(name) != Some(&note) {
                        return Err(crate::platform::config_writeback::STALE_EDIT.into());
                    }
                    skills::maybe_cleanup_deleted_skill_metadata(config, name, &paths);
                    Ok(())
                })
                .map(|_| None)
            });
        }
        Ok(plan)
    })
}

fn dedupe(context: &Context, name: &str, keep: &str) -> Result<Reply, Failure> {
    let keep = absolute(keep);
    context.change(|| {
        let (_, places) = find(context, name)?;
        let kept = places.iter().find(|place| place.path == keep && !place.is_link() && !place.shared);
        let kept = kept.ok_or_else(|| Failure::usage("no_such_copy", "The path to keep is not a copy an agent has. See `modus skill show`."))?;
        let twin = |place: &&Place| {
            place.path != keep && !place.is_link() && !place.shared && place.agents.iter().any(|agent| kept.agents.contains(agent))
        };
        let mut plan = Plan::new(format!("Keep one copy of {name}"));
        plan.note(format!("{} stays.", keep.display()));
        plan.seal.add_path(&keep)?;
        for place in places.iter().filter(twin) {
            let act = {
                let (keep, path) = (keep.to_string_lossy().into_owned(), place.path.to_string_lossy().into_owned());
                move |dry| context.on_skill(Path::new(&keep), |registry| {
                    skills::cleanup_duplicate_skill_sources_domain(registry, name.into(), keep.clone(), vec![path.clone()], dry, &trash_skill_path)
                })
            };
            allowed(act(true))?;
            plan.seal.add_path(&place.path)?;
            plan.step("delete", place.path.display().to_string(), &place.agents, "to the Trash", move || act(false).map(|_| None));
        }
        Ok(plan)
    })
}

fn note(context: &Context, name: &str, text: Option<String>) -> Result<Reply, Failure> {
    let Some(text) = text else {
        find(context, name)?;
        let note = skills::get_skill_note(name.into());
        let shown = if note.is_empty() { "No note.".into() } else { note.clone() };
        return Ok(Reply::new(json!({ "name": name, "note": note }), shown));
    };
    context.change(|| {
        find(context, name)?;
        let mut plan = Plan::new(format!("Change your note about {name}"));
        let before = skills::get_skill_note(name.into());
        if before != text {
            let text = text.clone();
            plan.seal.add(&before);
            plan.seal.add(&text);
            plan.step("setting", "note", &[], difference(&before, &text), move || {
                skills::set_skill_note(name.into(), text, Some(&before)).map(|()| None)
            });
        }
        Ok(plan)
    })
}

/// Says who is affected by a change inside a copy.
fn mention_users(plan: &mut Plan, source: &Place, places: &[Place]) {
    let at = source.path.canonicalize().ok();
    let mut agents: Vec<&str> = Vec::new();
    for place in places.iter().filter(|place| place.path.canonicalize().ok() == at) {
        for agent in &place.agents {
            if !agents.contains(&agent.as_str()) {
                agents.push(agent);
            }
        }
    }
    if agents.len() > 1 {
        plan.note(format!("Used by {}.", agents.join(", ")));
    }
}

fn write_file(context: &Context, name: &str, path: &str, from: &From, content: &str) -> Result<Reply, Failure> {
    let path = inside(path)?;
    context.change(|| {
        let (_, places) = find(context, name)?;
        let source = choose_to_change(context, &places, from, |_| true)?;
        let (full, folder) = (source.path.join(&path), source.path.to_string_lossy().into_owned());
        stays_inside(&source.path, &path)?;
        let is_new = full.symlink_metadata().is_err();
        if is_new {
            context.on_skill(&source.path, |registry| creation::check_new_file(registry, &source.path, &path))?;
        } else {
            context.on_skill(&source.path, |registry| skills::writable_skill_file(registry, &folder, &path))?;
        }
        let before = match is_new {
            false => Some(discover::readable(&std::fs::read(&full).map_err(|_| Failure::from("unreadable"))?)?),
            true => None,
        };
        let mut plan = Plan::new(format!("Write a file of the Skill {name}"));
        if before.as_deref() == Some(content) {
            return Ok(plan);
        }
        mention_users(&mut plan, &source, &places);
        plan.seal.add(before.as_deref().unwrap_or_default());
        plan.seal.add(content);
        let detail = difference(before.as_deref().unwrap_or_default(), content);
        let path = path.clone();
        plan.step(if before.is_some() { "change" } else { "create" }, full.display().to_string(), &source.agents, detail, move || {
            context.on_skill(&source.path, |registry| match before {
                None => creation::add_file(registry, &source.path, &path, content),
                Some(before) => skills::write_skill_file_domain(registry, folder, path, content.into(), before),
            })
            .map(|()| None)
        });
        Ok(plan)
    })
}

/// A file or folder inside a Skill that can be renamed or deleted.
fn item(context: &Context, name: &str, path: &str, from: &From) -> Result<(Place, Vec<Place>, PathBuf), Failure> {
    let (_, places) = find(context, name)?;
    let source = choose_to_change(context, &places, from, |_| true)?;
    let full = source.path.join(path);
    if full.symlink_metadata().is_err() {
        return Err("item_gone".into());
    }
    if path.eq_ignore_ascii_case("SKILL.md") {
        return Err(Failure::usage("read_only", "SKILL.md is what makes this a Skill, so it stays where it is."));
    }
    Ok((source, places, full))
}

fn rename_file(context: &Context, name: &str, path: &str, new_name: &str, from: &From) -> Result<Reply, Failure> {
    let path = inside(path)?;
    if inside(new_name)?.contains('/') {
        return Err(Failure::usage("unsafe_path", "Give the new name only, without folders."));
    }
    context.change(|| {
        let (source, places, full) = item(context, name, &path, from)?;
        if full.with_file_name(new_name).symlink_metadata().is_ok() {
            return Err(Failure::usage("name_in_use", "There already is a file with this name."));
        }
        let mut plan = Plan::new(format!("Rename a file of the Skill {name}"));
        mention_users(&mut plan, &source, &places);
        plan.seal.add_path(&full)?;
        let path = path.clone();
        plan.step("rename", full.display().to_string(), &source.agents, format!("to {new_name}"), move || {
            context.on_skill(&source.path, |registry| creation::change_entry(registry, &source.path, &path, EntryAction::Rename(new_name.into()))).map(|()| None)
        });
        Ok(plan)
    })
}

fn delete_file(context: &Context, name: &str, path: &str, from: &From) -> Result<Reply, Failure> {
    let path = inside(path)?;
    context.change(|| {
        let (source, places, full) = item(context, name, &path, from)?;
        let mut plan = Plan::new(format!("Delete a file of the Skill {name}"));
        mention_users(&mut plan, &source, &places);
        plan.seal.add_path(&full)?;
        let (path, folder) = (path.clone(), full.is_dir());
        plan.step("delete", full.display().to_string(), &source.agents, "to the Trash", move || {
            context.on_skill(&source.path, |registry| creation::change_entry(registry, &source.path, &path, EntryAction::Trash { folder })).map(|()| None)
        });
        Ok(plan)
    })
}
