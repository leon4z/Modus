// Purpose: `modus plugin`. The command of each agent installs and removes, Modus shows what that means first.

use super::context::{Agents, Context};
use super::mask;
use super::plan::Plan;
use super::reply::{or_empty, table, Failure, Reply};
use crate::domains::{agents, discover};
use crate::platform::tool_adapters::members::split_member;
use serde_json::{json, Value};
use std::path::Path;
use tauri::async_runtime::block_on;

#[derive(clap::Subcommand)]
pub(super) enum Command {
    /// List the plugins agents have
    List {
        #[command(flatten)]
        agents: Agents,
    },
    /// Search the plugins the maker of an agent offers. Without words, list them all
    Search {
        words: Vec<String>,
        #[command(flatten)]
        agents: Agents,
    },
    /// Show what a plugin adds, or one of its files
    Show {
        /// The id from `modus plugin search`
        id: String,
        #[command(flatten)]
        agents: Agents,
        #[arg(long)]
        file: Option<String>,
    },
    /// Install a plugin with the command of the agent
    Install {
        id: String,
        #[command(flatten)]
        agents: Agents,
    },
    /// Remove a plugin with the command of the agent
    Uninstall {
        id: String,
        #[command(flatten)]
        agents: Agents,
    },
    /// Move a plugin that was put there by hand to the Trash
    Delete {
        /// The path from `modus plugin list`
        path: String,
        #[command(flatten)]
        agents: Agents,
    },
}

pub(super) fn run(context: &Context, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::List { agents } => list(context, &agents),
        Command::Search { words, agents } => search(context, &words, &agents),
        Command::Show { id, agents, file } => show(context, &id, &agents, file),
        Command::Install { id, agents } => change(context, &id, &agents, true),
        Command::Uninstall { id, agents } => change(context, &id, &agents, false),
        Command::Delete { path, agents } => delete(context, &path, &agents),
    }
}

fn value(found: impl serde::Serialize) -> Result<Value, Failure> {
    serde_json::to_value(found).map_err(|_| "unreadable".into())
}

fn list(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    let mut found = Vec::new();
    for tool in context.with_settings(context.everyone(asked)?)? {
        let look = match agents::look(&context.registry, &tool.id, None) {
            Err(_) if asked.is_empty() || asked.all() => continue,
            look => look?,
        };
        for plugin in look.plugins.into_iter().flatten() {
            found.push(json!({
                "agent": tool.id, "id": plugin.id, "name": plugin.name, "path": plugin.path, "enabled": plugin.enabled, "missing": plugin.missing,
                "remove_with": if plugin.id.is_some() { Some("uninstall") } else { plugin.own.then_some("delete") },
            }));
        }
    }
    let row = |plugin: &Value| [
        or_empty(plugin["agent"].as_str()),
        or_empty(plugin["id"].as_str().or(plugin["name"].as_str())),
        if plugin["enabled"] == false { "off".into() } else if plugin["missing"].is_string() { "source folder is gone".into() } else { String::new() },
        or_empty(plugin["missing"].as_str().or(plugin["path"].as_str())),
    ];
    let text = if found.is_empty() { "No plugins found.".into() } else { table(&found.iter().map(row).collect::<Vec<_>>()) };
    Ok(Reply::new(json!({ "plugins": found }), text))
}

fn search(context: &Context, words: &[String], asked: &Agents) -> Result<Reply, Failure> {
    let agent = context.one_agent(asked)?.id;
    let found = value(block_on(discover::discover_plugins(agent.clone()))?)?;
    let words: Vec<String> = words.iter().flat_map(|words| words.split_whitespace()).map(str::to_lowercase).collect();
    let fits = |plugin: &&Value| {
        let text = ["id", "title", "description", "category"].map(|key| or_empty(plugin[key].as_str())).join(" ").to_lowercase();
        words.iter().all(|word| text.contains(word))
    };
    let plugins: Vec<Value> = found["plugins"].as_array().into_iter().flatten().filter(fits).map(|plugin| json!({
        "id": plugin["id"], "title": plugin["title"], "description": plugin["description"], "category": plugin["category"],
        "author": plugin["author"], "homepage": plugin["homepage"], "installed": plugin["state"] != "no",
    })).collect();
    let row = |plugin: &Value| [
        or_empty(plugin["id"].as_str()),
        if plugin["installed"] == true { "installed".into() } else { String::new() },
        or_empty(plugin["description"].as_str()).lines().next().unwrap_or_default().chars().take(100).collect(),
    ];
    let mut text = if plugins.is_empty() { "Nothing found.".into() } else { table(&plugins.iter().map(row).collect::<Vec<_>>()) };
    if found["read_only"] == true {
        text.push_str("\n\nOnly the agent itself can install these.");
    } else if found["program"] == false {
        text.push_str("\n\nThe command line of this agent is not installed, so nothing can be added.");
    }
    Ok(Reply::new(json!({ "agent": agent, "can_install": found["program"] == true && found["read_only"] != true, "plugins": plugins }), text))
}

/// What a plugin brings, in words.
fn brings(parts: &Value) -> Vec<String> {
    let names = |key: &str| parts[key].as_array().into_iter().flatten().filter_map(|part| part["name"].as_str()).collect::<Vec<_>>().join(", ");
    let sections = [("skills", "Skills"), ("commands", "Commands"), ("agents", "Agents"), ("mcp", "MCP servers"), ("lsp", "Language servers"), ("rules", "Rules")];
    let mut lines: Vec<String> = sections.iter().filter(|(key, _)| !names(key).is_empty()).map(|(key, title)| format!("{title}: {}", names(key))).collect();
    if parts["hooks"] == true {
        lines.push("Hooks: yes. They run commands on their own".into());
    }
    if parts["apps"] == true {
        lines.push("App connections: yes".into());
    }
    lines
}

fn show(context: &Context, id: &str, asked: &Agents, file: Option<String>) -> Result<Reply, Failure> {
    let agent = context.one_agent(asked)?.id;
    let parts = value(block_on(discover::discover_plugin_parts(agent.clone(), id.into()))?)?;
    if let Some(file) = file {
        let content = block_on(discover::discover_plugin_read(agent, id.into(), file.clone()))?;
        return Ok(Reply::new(json!({ "id": id, "file": file, "content": content }), content));
    }
    let mut lines = vec![id.to_string()];
    lines.extend(brings(&parts));
    let keys = ["skills", "commands", "agents", "rules"];
    let files = keys.iter().flat_map(|key| parts[*key].as_array().into_iter().flatten()).flat_map(|part| {
        let folder = or_empty(part["folder"].as_str());
        let files = part["files"].as_array().into_iter().flatten().filter_map(Value::as_str);
        files.map(|file| if folder.is_empty() { file.to_string() } else { format!("{folder}/{file}") }).collect::<Vec<_>>()
    });
    let files: Vec<String> = files.collect();
    if !files.is_empty() {
        lines.push(format!("\nRead one with --file:\n{}", files.join("\n")));
    }
    Ok(Reply::new(json!({ "id": id, "agent": agent, "parts": parts, "files": files }), lines.join("\n")))
}

fn change(context: &Context, id: &str, asked: &Agents, add: bool) -> Result<Reply, Failure> {
    let title = if add { format!("Install the plugin {id}") } else { format!("Remove the plugin {id}") };
    // Downloads and runs programs, so nothing is locked. The domain compares the command again.
    context.change_unlocked(|| {
        let mut plan = Plan::new(title.clone());
        for tool in &context.chosen_settings(asked)? {
            let agent = tool.id.clone();
            match one(&mut plan, context, &agent, id, add) {
                Err(failure) if asked.all() && matches!(failure.code.as_str(), "not_found" | "not_installed" | "unsupported_agent") => {}
                Err(failure) if asked.all() => plan.note(format!("{agent} is left out. {}", failure.message)),
                other => other?,
            }
        }
        if asked.all() && plan.is_empty() {
            return Err(if add { "not_found" } else { "not_installed" }.into());
        }
        Ok(plan)
    })
}

fn one<'a>(plan: &mut Plan<'a>, context: &'a Context, agent: &str, id: &str, add: bool) -> Result<(), Failure> {
    let mut detail = Vec::new();
    if add {
        let targets = value(block_on(discover::discover_plugin_targets(agent.into(), id.into()))?)?;
        let own = targets.as_array().into_iter().flatten().find(|target| target["agent"] == agent);
        let own = own.ok_or("not_found")?;
        if let Some(problem) = own["problem"].as_str() {
            return Err(problem.into());
        }
        if own["state"] != "no" {
            plan.note(format!("{agent} already has this plugin, or another one with its name."));
            return Ok(());
        }
        let parts = block_on(discover::discover_plugin_parts(agent.into(), id.into()));
        match parts {
            Ok(parts) => {
                let parts = value(parts)?;
                // Should the plugin bring something else by the time of the second run, the code no longer fits.
                plan.seal.add(parts.to_string());
                detail = brings(&parts);
                if parts["hooks"] == true {
                    plan.note("This plugin has hooks. They run commands on your Mac without asking.");
                }
            }
            Err(_) => plan.note("Modus could not look inside the plugin."),
        }
        plan.note("Plugins come from their makers, and Modus does not check them. The maker may publish a new version right before the command runs.");
    } else {
        let has = agents::look(&context.registry, agent, None)?.plugins;
        let plugin = has.into_iter().flatten().find(|plugin| plugin.id.as_deref() == Some(id)).ok_or("not_installed")?;
        // The commands of these agents delete the folder, also one the user wrote.
        if matches!(split_member(agent).0, "openclaw" | "hermes-agent" | "antigravity-2") {
            plan.seal.add_path(Path::new(&plugin.path))?;
            detail.push(format!("deletes {}", plugin.path));
            plan.note("Its files are deleted for good and cannot be restored.");
        }
        if agent == "openclaw" {
            plan.note("If it connects a chat app, its account settings and allowlists go too.");
        }
    }
    let line = block_on(discover::discover_plugin_command(agent.into(), id.into(), add))?;
    let (owner, id) = (agent.to_string(), id.to_string());
    plan.step("run", line.clone(), &[agent.into()], detail.join("\n"), move || {
        // An earlier command can take minutes, and the agent may be turned off by then.
        if !context.enabled().iter().any(|tool| tool.id == split_member(&owner).0) {
            return Err("agent_disabled".into());
        }
        let result = block_on(discover::discover_plugin_change(owner, id, add, line))?;
        let result = serde_json::to_value(result).unwrap_or_default();
        let output = mask::output(result["output"].as_str().unwrap_or_default().trim());
        let end = output.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
        if result["ok"] == true {
            Ok(Some(end).filter(|end| !end.is_empty()))
        } else {
            Err(format!("The command of the agent did not finish. {}", end.replace('\n', " ")))
        }
    });
    Ok(())
}

fn delete(context: &Context, path: &str, asked: &Agents) -> Result<Reply, Failure> {
    let agent = context.one_with_settings(asked)?.id;
    let path = super::context::absolute(path).to_string_lossy().into_owned();
    context.change(|| {
        let plugins = agents::look(&context.registry, &agent, None)?.plugins;
        let plugin = plugins.into_iter().flatten().find(|plugin| plugin.path == path).ok_or("item_gone")?;
        if !plugin.own {
            return Err(Failure::usage("read_only", "This plugin was installed with a command. Use `modus plugin uninstall`."));
        }
        let mut plan = Plan::new(format!("Delete the plugin {}", plugin.name));
        plan.seal.add_path(Path::new(&path))?;
        let (agent, path) = (agent.clone(), path.clone());
        plan.step("delete", path.clone(), &[agent.clone()], "to the Trash", move || {
            agents::delete_own_plugin(&context.registry, &agent, &path).map(|()| None)
        });
        Ok(plan)
    })
}
