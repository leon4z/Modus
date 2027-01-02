// Purpose: `modus hook` and `modus config`. Hooks can be read and deleted, configuration files read and replaced.

use super::context::{absolute, input, Agents, Context};
use super::mask;
use super::plan::{difference, Plan};
use super::reply::{or_empty, table, Failure, Reply};
use crate::domains::{agents, tools};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(clap::Subcommand)]
pub(super) enum HookCommand {
    /// List the commands agents run on their own
    List {
        #[command(flatten)]
        at: At,
    },
    /// Show one hook as it is written, with keys covered
    Show {
        id: String,
        #[command(flatten)]
        at: At,
    },
    /// Delete one hook
    Delete {
        id: String,
        #[command(flatten)]
        at: At,
    },
}

#[derive(clap::Args)]
pub(super) struct At {
    #[command(flatten)]
    agents: Agents,
    /// Look from inside this project folder
    #[arg(long)]
    project: Option<String>,
}

impl At {
    fn project(&self) -> Option<String> {
        self.project.as_deref().map(|path| absolute(path).to_string_lossy().into_owned())
    }
}

pub(super) fn hook(context: &Context, command: HookCommand) -> Result<Reply, Failure> {
    match command {
        HookCommand::List { at } => hooks(context, &at),
        HookCommand::Show { id, at } => {
            let agent = context.one(&at.agents)?.id;
            let text = mask::output(&agents::hook_text(&context.registry, &agent, at.project(), &id)?);
            Ok(Reply::new(json!({ "id": id, "agent": agent, "content": text }), text))
        }
        HookCommand::Delete { id, at } => delete_hook(context, &id, &at),
    }
}

fn hooks(context: &Context, at: &At) -> Result<Reply, Failure> {
    let mut found = Vec::new();
    for tool in context.everyone(&at.agents)? {
        let look = match agents::look(&context.registry, &tool.id, at.project()) {
            Err(error) if error == "unsupported_agent" && (at.agents.is_empty() || at.agents.all()) => continue,
            look => look?,
        };
        for hook in look.hooks.iter().flatten() {
            let mut hook = mask::value(&serde_json::to_value(hook).map_err(|_| Failure::from("unreadable"))?);
            hook["agent"] = json!(tool.id);
            found.push(hook);
        }
    }
    let row = |hook: &Value| {
        let events: Vec<_> = hook["events"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let state = hook["reason"].as_str().or(hook["state"].as_str());
        [or_empty(hook["id"].as_str()), or_empty(hook["agent"].as_str()), events.join(","), or_empty(state), or_empty(hook["command"].as_str())]
    };
    let text = if found.is_empty() { "No hooks found.".into() } else { table(&found.iter().map(row).collect::<Vec<_>>()) };
    Ok(Reply::new(json!({ "hooks": found }), text))
}

fn delete_hook(context: &Context, id: &str, at: &At) -> Result<Reply, Failure> {
    let agent = context.one(&at.agents)?.id;
    context.change(|| {
        let hook = agents::hook_to_delete(&context.registry, &agent, at.project(), id)?;
        let removable = hook.removable.ok_or("read_only")?;
        let mut plan = Plan::new("Delete a hook");
        // The id already stands for the content, and this covers it once more.
        plan.seal.add(agents::hook_text(&context.registry, &agent, at.project(), id)?);
        let (target, how) = match removable {
            agents::Removable::Entry => (hook.path.clone(), "taken out of the file, with a backup"),
            agents::Removable::Folder => {
                let folder = Path::new(&hook.path).parent().ok_or("read_only")?;
                plan.seal.add_path(folder)?;
                (folder.display().to_string(), "the folder goes to the Trash, with everything in it")
            }
        };
        let detail = format!("{} on {}\n{how}", mask::output(&hook.command), hook.events.join(", "));
        let owner = agent.clone();
        plan.step("delete", target, &[agent.clone()], detail, move || {
            let backup = agents::delete_hook(&context.registry, &owner, at.project(), id)?;
            Ok(backup.map(|path| format!("backup: {}", path.display())))
        });
        Ok(plan)
    })
}

#[derive(clap::Subcommand)]
pub(super) enum ConfigCommand {
    /// List the configuration files of agents
    List {
        #[command(flatten)]
        agents: Agents,
    },
    /// Show a configuration file with keys covered and without comments
    Read {
        /// The id from `modus config list`
        id: String,
        #[command(flatten)]
        agents: Agents,
        /// The file as it is, keys included
        #[arg(long)]
        raw: bool,
    },
    /// Replace the text of a configuration file. Start from `modus config read --raw`
    Write {
        id: String,
        #[command(flatten)]
        agents: Agents,
        #[arg(long)]
        file: Option<PathBuf>,
    },
}

pub(super) fn config(context: &Context, command: ConfigCommand) -> Result<Reply, Failure> {
    match command {
        ConfigCommand::List { agents } => configs(context, &agents),
        ConfigCommand::Read { id, agents, raw } => {
            let agent = context.one_with_settings(&agents)?.id;
            let file = tools::config_file_of(&context.registry(), &agent, id)?;
            let content = if raw { file.content } else { mask::document(&file.format, &file.content)? };
            let json = json!({ "agent": agent, "id": file.id, "path": file.path, "editable": file.editable, "raw": raw, "content": content });
            Ok(Reply::new(json, content))
        }
        ConfigCommand::Write { id, agents, file } => write(context, &id, &agents, &input(file.as_deref())?),
    }
}

fn configs(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    let mut found = Vec::new();
    for tool in context.with_settings(context.everyone(asked)?)? {
        for file in tools::config_files_of(&context.registry(), &tool.id)? {
            found.push(json!({
                "agent": tool.id, "id": file.id, "label": file.label, "path": file.path, "exists": file.exists,
                "editable": file.editable, "unreadable": tools::is_unreadable_config_file(&file),
            }));
        }
    }
    let row = |file: &Value| {
        let state = match (file["exists"] == true, file["unreadable"] == true, file["editable"] == true) {
            (false, ..) => "missing",
            (_, true, _) => "syntax error",
            (_, _, false) => "read only",
            _ => "",
        };
        [or_empty(file["agent"].as_str()), or_empty(file["id"].as_str()), state.into(), or_empty(file["path"].as_str())]
    };
    let text = table(&found.iter().map(row).collect::<Vec<_>>());
    Ok(Reply::new(json!({ "files": found }), text))
}

/// Reading a file with keys covered leaves comments out, so a text made from that has lost them.
fn lost_comments(before: &str, after: &str) -> usize {
    let comments = |text: &str| {
        let lines = text.lines().map(str::trim).filter(|line| ["#", "//", "/*"].iter().any(|start| line.starts_with(start)));
        lines.map(String::from).collect::<Vec<_>>()
    };
    let kept = comments(after);
    comments(before).iter().filter(|line| !kept.contains(line)).count()
}

fn write(context: &Context, id: &str, asked: &Agents, content: &str) -> Result<Reply, Failure> {
    let agent = context.one_with_settings(asked)?.id;
    context.change(|| {
        let file = tools::config_file_of(&context.registry(), &agent, id.into())?;
        if mask::is_covered(&file.format, content) {
            return Err(Failure::usage("covered_text", "This text has covered values in it, which would replace the real ones. Start from `modus config read --raw`."));
        }
        {
            let registry = context.registry();
            let seen = registry.settings_of(&agent)?;
            tools::check_config_file_domain(&seen, seen.agent(), id, content, &context.config())?;
        }
        let mut plan = Plan::new(format!("Change a configuration file of {agent}"));
        if file.content == content {
            return Ok(plan);
        }
        plan.seal.add(&file.content);
        plan.seal.add(content);
        // A file with a syntax error can be repaired this way, but not shown.
        let before = mask::document(&file.format, &file.content).unwrap_or_default();
        let after = mask::document(&file.format, content)?;
        if before == after {
            plan.note("Only comments, the layout or covered values differ, so there is nothing to show.");
        } else {
            plan.note("Keys are covered. Changes to them and to comments are not shown.");
        }
        let lost = lost_comments(&file.content, content);
        if lost > 0 {
            plan.note(format!("{lost} lines with comments go away or change."));
        }
        let (owner, revision) = (agent.clone(), file.revision);
        plan.step("change", file.path, &[agent.clone()], difference(&before, &after), move || {
            let registry = context.registry();
            let seen = registry.settings_of(&owner)?;
            let saved = tools::save_config_file_domain(&seen, seen.agent().into(), id.into(), content.into(), revision, &context.config())?;
            Ok(Some(format!("backup: {}", saved.backup_path)))
        });
        Ok(plan)
    })
}
