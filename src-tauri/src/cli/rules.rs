// Purpose: `modus rule`. The global rule, who gets it, and the rule files of each agent.

use std::cell::LazyCell;
use std::rc::Rc;
use super::context::{absolute, input, Agents, Context};
use super::plan::{difference, Plan};
use super::reply::{or_empty, table, Failure, Reply};
use crate::adapters::{DetectedTool, RuleFormat};
use crate::domains::rules::{self, prepare, Operation, Prepared};
use crate::platform::{config::DefaultRule, tool_adapters::members::split_member};
use serde_json::{json, Value};
use std::path::PathBuf;

const GLOBAL: &str = "common_rule";

#[derive(clap::Subcommand)]
pub(super) enum Command {
    /// List the rule files of agents
    List {
        #[command(flatten)]
        agents: Agents,
    },
    /// Show the global rule, or one rule file
    Show { path: Option<String> },
    /// Show which agents get the global rule and whether their files are up to date
    Status,
    /// Show what syncing would change in the files of agents
    Diff {
        #[command(flatten)]
        agents: Agents,
    },
    /// Replace the text of the global rule. Sync afterwards to write it to the agents
    SetGlobal {
        /// Read the text from this file instead of standard input
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Write the global rule to the files of agents that get it
    Sync {
        #[command(flatten)]
        agents: Agents,
    },
    /// Let agents get the global rule. Sync afterwards to write it
    Join {
        #[command(flatten)]
        agents: Agents,
    },
    /// Stop giving agents the global rule
    Leave {
        #[command(flatten)]
        agents: Agents,
        /// Also take the text out of their files
        #[arg(long)]
        remove_text: bool,
    },
    /// Choose the file the global rule of an agent goes to
    Target {
        #[command(flatten)]
        agents: Agents,
        #[arg(required_unless_present = "reset", conflicts_with = "reset")]
        path: Option<String>,
        /// Go back to the usual file
        #[arg(long)]
        reset: bool,
    },
    /// Replace the text of a rule file
    Write {
        path: String,
        #[command(flatten)]
        agents: Agents,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Create a rule file, or a folder with --folder
    Create {
        path: String,
        #[command(flatten)]
        agents: Agents,
        #[arg(long)]
        file: Option<PathBuf>,
        #[arg(long, conflicts_with = "file")]
        folder: bool,
    },
    /// Rename a rule file or folder in place
    Rename {
        path: String,
        name: String,
        #[command(flatten)]
        agents: Agents,
    },
    /// Move a rule file or folder to the backups of Modus
    Delete {
        path: String,
        #[command(flatten)]
        agents: Agents,
    },
    /// Copy the text of a rule file into an existing one of another agent
    Copy {
        from: String,
        to: String,
        #[command(flatten)]
        agents: Agents,
        /// Add the text at the end instead of replacing what is there
        #[arg(long)]
        append: bool,
    },
}

pub(super) fn run(context: &Context, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::List { agents } => list(context, &agents),
        Command::Show { path } => show(context, path),
        Command::Status => status(context),
        Command::Diff { agents } => diff(context, &agents),
        Command::SetGlobal { file } => set_global(context, input(file.as_deref())?),
        Command::Sync { agents } => sync(context, &agents),
        Command::Join { agents } => join(context, &agents),
        Command::Leave { agents, remove_text } => leave(context, &agents, remove_text),
        Command::Target { agents, path, reset: _ } => target(context, &agents, path),
        Command::Write { path, agents, file } => {
            let text = input(file.as_deref())?;
            on_file(context, &path, &agents, Operation::Save, &text)
        }
        Command::Create { path, agents, folder: true, .. } => create_folder(context, &path, &agents),
        Command::Create { path, agents, file, .. } => {
            let text = input(file.as_deref())?;
            on_file(context, &path, &agents, Operation::Create, &text)
        }
        Command::Rename { path, name, agents } => on_file(context, &path, &agents, Operation::Rename, &name),
        Command::Delete { path, agents } => on_file(context, &path, &agents, Operation::Delete, ""),
        Command::Copy { from, to, agents, append } => {
            let text = read(context, &from)?;
            on_file(context, &to, &agents, if append { Operation::Append } else { Operation::Copy }, &text)
        }
    }
}

fn list(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    let mut found = Vec::new();
    for tool in context.everyone(asked)? {
        let global = rules::global_rule_file(&context.registry(), &tool.id);
        for source in &tool.rule_sources {
            found.push(json!({
                "agent": tool.id,
                "path": source.path,
                "label": source.label,
                "folder": matches!(source.format, RuleFormat::Directory),
                "global_rule_goes_here": global.as_ref() == Some(&source.path),
            }));
        }
    }
    let row = |rule: &Value| {
        let kind = if rule["folder"] == true { "folder" } else if rule["global_rule_goes_here"] == true { "global" } else { "" };
        [or_empty(rule["agent"].as_str()), kind.to_string(), or_empty(rule["path"].as_str())]
    };
    let text = if found.is_empty() { "No rule files found.".into() } else { table(&found.iter().map(row).collect::<Vec<_>>()) };
    Ok(Reply::new(json!({ "rules": found }), text))
}

fn global() -> Option<DefaultRule> {
    rules::list_default_rules_domain().into_iter().next()
}

fn read(context: &Context, path: &str) -> Result<String, Failure> {
    let path = absolute(path).to_string_lossy().into_owned();
    let known = context.everyone(&Agents::default())?.iter().any(|tool| tool.rule_sources.iter().any(|source| source.path == path));
    if !known {
        return Err(Failure::usage("not_a_rule", "This is not a rule file of an enabled agent. See `modus rule list`."));
    }
    Ok(rules::read_rule_content_domain(path)?.content)
}

fn show(context: &Context, path: Option<String>) -> Result<Reply, Failure> {
    let content = match &path {
        Some(path) => read(context, path)?,
        None => global().map(|rule| rule.content).unwrap_or_default(),
    };
    let text = if content.is_empty() && path.is_none() { "There is no global rule yet.".into() } else { content.clone() };
    Ok(Reply::new(json!({ "path": path, "content": content }), text))
}

fn status(context: &Context) -> Result<Reply, Failure> {
    let state = rules::get_managed_rules_state_domain(&context.registry());
    let row = |target: &rules::ManagedRuleTargetState| {
        json!({
            "agent": target.tool_id, "path": target.target_path, "issue": target.issue,
            "reason": target.reason, "gets_global_rule": !target.rule_set_ids.is_empty(),
        })
    };
    let targets: Vec<Value> = state.targets.iter().map(row).collect();
    let line = |target: &Value| {
        let state = match target["issue"].as_str() {
            Some("exception") => format!("cannot be written ({})", or_empty(target["reason"].as_str())),
            Some("create") => "file will be created".into(),
            Some(_) => "out of date".into(),
            None if target["gets_global_rule"] == true => "up to date".into(),
            None => "not joined".into(),
        };
        [or_empty(target["agent"].as_str()), state, or_empty(target["path"].as_str())]
    };
    let mut text = table(&targets.iter().map(line).collect::<Vec<_>>());
    if text.is_empty() {
        text = "No agent gets the global rule.".into();
    }
    Ok(Reply::new(json!({ "has_global_rule": global().is_some_and(|rule| !rule.content.trim().is_empty()), "targets": targets }), text))
}

/// Agents that get the rule and whose file needs it. Agents with one file between them come once.
fn due(context: &Context, asked: &Agents) -> Result<Vec<Result<Prepared, (String, Failure)>>, Failure> {
    let state = rules::get_managed_rules_state_domain(&context.registry());
    let mut agents: Vec<String> = context.agents_or_members(asked)?.into_iter().map(|tool| tool.id).collect();
    if asked.is_empty() || asked.all() {
        // The user gave them the global rule one by one, so they belong to all.
        agents.extend(state.targets.iter().map(|target| target.tool_id.clone()).filter(|id| split_member(id).1.is_some()));
    }
    let mut found: Vec<Result<Prepared, (String, Failure)>> = Vec::new();
    for id in &agents {
        let Some(target) = state.targets.iter().find(|target| target.tool_id == *id) else { continue };
        let Some(issue) = target.issue else { continue };
        if issue == rules::RuleIssue::Exception {
            let reason = target.message.clone().unwrap_or_else(|| "read_only".into());
            found.push(Err((id.clone(), Failure::from(reason))));
            continue;
        }
        if found.iter().flatten().any(|prepared| prepared.tools().contains(id)) {
            continue;
        }
        let path = rules::global_rule_file(&context.registry(), id).ok_or("rule_unresolved_target")?;
        found.push(prepare(&context.registry(), id, &path, Operation::Inject, "").map_err(|error| (id.clone(), error.into())));
    }
    Ok(found)
}

fn diff(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    let (mut files, mut lines) = (Vec::new(), Vec::new());
    for due in due(context, asked)? {
        match due {
            Ok(prepared) => {
                let (before, after) = prepared.texts().unwrap_or_default();
                let diff = difference(&before, &after);
                lines.push(format!("{}  ({})\n{diff}", prepared.path, prepared.tools().join(", ")));
                files.push(json!({ "path": prepared.path, "agents": prepared.tools(), "diff": diff }));
            }
            Err((agent, failure)) => {
                lines.push(format!("{agent}: {}", failure.message));
                files.push(json!({ "agents": [agent], "code": failure.code, "message": failure.message }));
            }
        }
    }
    let text = if lines.is_empty() { "Every file is up to date.".into() } else { lines.join("\n\n") };
    Ok(Reply::new(json!({ "files": files }), text))
}

fn set_global(context: &Context, text: String) -> Result<Reply, Failure> {
    context.change(|| {
        let now = global();
        let before = now.as_ref().map(|rule| rule.content.clone()).unwrap_or_default();
        let mut plan = Plan::new("Change the global rule");
        if before == text {
            return Ok(plan);
        }
        plan.note("Files of agents change only with `modus rule sync`.");
        if text.trim().is_empty() {
            plan.note("The rule will be empty.");
        }
        plan.seal.add(&before);
        plan.seal.add(&text);
        let rule = DefaultRule {
            id: GLOBAL.into(),
            name: now.as_ref().map_or_else(|| "Global Rules".into(), |rule| rule.name.clone()),
            content: text.clone(),
            // Only the text changes, not which agents have it.
            inject_to: now.as_ref().map(|rule| rule.inject_to.clone()).unwrap_or_default(),
            managed_targets: now.and_then(|rule| rule.managed_targets),
        };
        plan.step("change", "global rule", &[], difference(&before, &text), move || {
            rules::save_default_rule_domain(rule, Some(&before)).map(|()| None)
        });
        Ok(plan)
    })
}

/// Adds the step for a checked rule file, with everything the user should know about it.
fn add<'a>(context: &'a Context, plan: &mut Plan<'a>, prepared: Prepared) {
    for warning in prepared.warnings() {
        plan.note(match *warning {
            "shared" => format!("{} is used by {}.", prepared.path, prepared.tools().join(", ")),
            "drift" => format!("The Modus section of {} was edited outside Modus. Those edits will be replaced.", prepared.path),
            "agents_existing" => format!("{} already has text of its own. The rule is added, and the rest stays.", prepared.path),
            "overwrite" => format!("The whole text of {} will be replaced. A backup is kept.", prepared.path),
            "deletion_backup" => "What is deleted goes to the backups of Modus.".into(),
            "managed_path" => "The global rule is written to this place. It will have to be synced again.".into(),
            "device_only" => "This file is for this device only, not for the account.".into(),
            "grok_legacy" => "An older rule file of Modus for Grok is still there. Check that the rule does not load twice.".into(),
            other => format!("Check first: {other}"),
        });
    }
    plan.seal.add(prepared.revision());
    let detail = prepared.texts().map(|(before, after)| {
        plan.seal.add(&after);
        difference(&before, &after)
    });
    let action = match prepared.operation {
        Operation::Delete => "delete",
        Operation::Rename => "rename",
        _ if prepared.creates() => "create",
        _ => "change",
    };
    let (path, agents) = (prepared.path.clone(), prepared.tools().to_vec());
    plan.step(action, path, &agents, detail.unwrap_or_default(), move || {
        let to = prepared.write(&context.registry())?;
        Ok(to.map(|to| format!("now at {to}")))
    });
}

fn sync(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    chosen(context, asked)?;
    context.change(|| {
        let mut plan = Plan::new("Sync the global rule");
        for due in due(context, asked)? {
            match due {
                Ok(prepared) => add(context, &mut plan, prepared),
                Err((agent, failure)) if asked.all() => plan.note(format!("{agent} is left out. {}", failure.message)),
                Err((_, failure)) => return Err(failure),
            }
        }
        Ok(plan)
    })
}

/// `all` leaves out the members, because nobody chose them one by one.
fn chosen(context: &Context, asked: &Agents) -> Result<Vec<DetectedTool>, Failure> {
    if asked.is_empty() {
        return context.chosen_agents(asked);
    }
    context.agents_or_members(asked)
}

fn join(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    let agents = chosen(context, asked)?;
    context.change(|| {
        let mut plan = Plan::new("Give agents the global rule");
        if global().is_none() {
            return Err(Failure::usage("no_global_rule", "There is no global rule yet. Write one with `modus rule set-global`."));
        }
        let state = rules::get_managed_rules_state_domain(&context.registry());
        let joined = |tool: &DetectedTool| state.targets.iter().any(|target| target.tool_id == tool.id && !target.rule_set_ids.is_empty());
        for tool in agents.iter().filter(|tool| split_member(&tool.id).1.is_some()) {
            let member = state.members.iter().find(|member| member.tool_id == tool.id).ok_or("rule_member_is_default")?;
            if let Some(problem) = member.with_agent.then_some("rule_member_with_agent").or(member.obstacle) {
                return Err(problem.into());
            }
        }
        let ids: Vec<String> = agents.iter().filter(|tool| !joined(tool)).map(|tool| tool.id.clone()).collect();
        if ids.is_empty() {
            return Ok(plan);
        }
        plan.note("Files change only with `modus rule sync`.");
        at_once(&mut plan, "gets the global rule", ids, |ids| {
            rules::adopt_rule_management_targets_domain(&context.registry(), GLOBAL.into(), ids)
        });
        Ok(plan)
    })
}

/// One step for each agent, and a single change for all of them. Every change looks at all agents
/// again, so doing them one by one takes many times as long.
fn at_once<'a>(
    plan: &mut Plan<'a>,
    target: &str,
    ids: Vec<String>,
    change: impl Fn(Vec<String>) -> Result<rules::ManagedRulesActionResult, String> + 'a,
) {
    let all = ids.clone();
    let failed = Rc::new(LazyCell::new(move || change(all).map(|result| result.failed)));
    for id in ids {
        let failed = failed.clone();
        plan.step("setting", target, &[id.clone()], "", move || {
            let failed = (**failed).as_ref().map_err(String::clone)?;
            failed.iter().find(|failure| failure.tool_id == id).map_or(Ok(None), |failure| Err(failure.message.clone()))
        });
    }
}

fn leave(context: &Context, asked: &Agents, remove_text: bool) -> Result<Reply, Failure> {
    let agents = chosen(context, asked)?;
    context.change(|| {
        let mut plan = Plan::new("Stop giving agents the global rule");
        let state = rules::get_managed_rules_state_domain(&context.registry());
        let mut leaving = Vec::new();
        let others: Vec<_> = state.members.iter().filter(|member| member.chosen).map(|member| member.tool_id.as_str()).collect();
        if asked.all() && !others.is_empty() {
            plan.note(format!("These members still get the global rule, unless you name them: {}.", others.join(", ")));
        }
        for tool in &agents {
            if split_member(&tool.id).1.is_some() {
                let member = state.members.iter().find(|member| member.tool_id == tool.id).ok_or("rule_member_is_default")?;
                if remove_text && member.has_managed_block {
                    add(context, &mut plan, prepare(&context.registry(), &tool.id, &member.target_path, Operation::Remove, "")?);
                    continue;
                }
                if !member.chosen {
                    continue;
                }
                if member.has_managed_block {
                    plan.note("The text already in the files stays. Use --remove-text to take it out as well.");
                }
                leaving.push(tool.id.clone());
                continue;
            }
            let target = state.targets.iter().find(|target| target.tool_id == tool.id && !target.rule_set_ids.is_empty());
            let Some(target) = target else { continue };
            if remove_text && target.has_managed_block {
                let path = rules::global_rule_file(&context.registry(), &tool.id).ok_or("rule_unresolved_target")?;
                let prepared = prepare(&context.registry(), &tool.id, &path, Operation::Remove, "");
                match prepared {
                    Ok(prepared) => add(context, &mut plan, prepared),
                    Err(error) if asked.all() => plan.note(format!("{} is left out. {}", tool.id, Failure::from(error).message)),
                    Err(error) => return Err(error.into()),
                }
                continue;
            }
            if target.has_managed_block {
                plan.note("The text already in the files stays. Use --remove-text to take it out as well.");
            }
            leaving.push(tool.id.clone());
        }
        at_once(&mut plan, "no longer gets the global rule", leaving, |ids| {
            rules::leave_rule_management_targets_domain(&context.registry(), GLOBAL.into(), ids, false, false, None)
        });
        Ok(plan)
    })
}

fn target(context: &Context, asked: &Agents, path: Option<String>) -> Result<Reply, Failure> {
    let tool = context.one_agent(asked)?;
    let path = path.map(|path| absolute(&path).to_string_lossy().into_owned()).unwrap_or_default();
    if !path.is_empty() && !path.ends_with(".md") && !path.ends_with(".mdc") {
        return Err(Failure::usage("not_a_rule", "Rule files end in .md or .mdc."));
    }
    context.change(|| {
        crate::platform::tool_catalog::availability::require_path(std::path::Path::new(&path), false)?;
        let now = rules::global_rule_file(&context.registry(), &tool.id).unwrap_or_default();
        let mut plan = Plan::new(format!("Choose the rule file of {}", tool.name));
        if now == path {
            return Ok(plan);
        }
        plan.note("Files change only with `modus rule sync`. Text in the old file stays there.");
        let (id, path) = (tool.id.clone(), path.clone());
        let shown = if path.is_empty() { "the usual file".into() } else { path.clone() };
        plan.step("setting", shown, &[tool.id.clone()], format!("from {now}"), move || {
            rules::set_injection_target_domain(id, path).map(|()| None)
        });
        Ok(plan)
    })
}

/// The agent a rule file belongs to. A new one has to be told.
fn owner(context: &Context, path: &str, asked: &Agents) -> Result<String, Failure> {
    if !asked.is_empty() {
        return Ok(context.one(asked)?.id);
    }
    let has = |tool: &DetectedTool| tool.rule_sources.iter().any(|source| source.path == path);
    let found = context.everyone(asked)?.into_iter().find(has).map(|tool| tool.id);
    found.ok_or_else(|| Failure::usage("no_agent", "Say which agent this file belongs to with --agent ID."))
}

fn on_file(
    context: &Context,
    path: &str,
    asked: &Agents,
    operation: Operation,
    content: &str,
) -> Result<Reply, Failure> {
    let path = absolute(path).to_string_lossy().into_owned();
    let tool = owner(context, &path, asked)?;
    let title = match operation {
        Operation::Create => "Create a rule file",
        Operation::Delete => "Delete a rule",
        Operation::Rename => "Rename a rule",
        Operation::Append => "Add to a rule file",
        _ => "Change a rule file",
    };
    context.change(|| {
        let mut plan = Plan::new(title);
        let prepared = prepare(&context.registry(), &tool, &path, operation, content).map_err(|error| match (operation, error.as_str()) {
            // Looking at a file that is there, or not there, is no conflict yet.
            (Operation::Create, "configuration_changed") => Failure::usage("rule_exists", "This file already exists. Use `modus rule write`."),
            (_, "configuration_changed") => Failure::usage("no_such_rule", "This file does not exist. Use `modus rule create`."),
            _ => error.into(),
        })?;
        if prepared.texts().is_some_and(|(before, after)| before == after && !prepared.creates()) {
            return Ok(plan);
        }
        if operation == Operation::Rename {
            plan.note(format!("The new name is {content}."));
        }
        add(context, &mut plan, prepared);
        Ok(plan)
    })
}

fn create_folder(context: &Context, path: &str, asked: &Agents) -> Result<Reply, Failure> {
    let path = absolute(path).to_string_lossy().into_owned();
    let tool = owner(context, &path, asked)?;
    context.change(|| {
        if std::path::Path::new(&path).exists() {
            return Err(Failure::usage("rule_exists", "This folder already exists."));
        }
        let mut plan = Plan::new("Create a rule folder");
        let (id, path) = (tool.clone(), path.clone());
        plan.step("create", path.clone(), &[tool.clone()], "", move || {
            let registry = context.registry();
            let seen = registry.of_rule(&id, &path)?;
            rules::create_rule_directory_domain(&seen, seen.agent().into(), path).map(|()| None)
        });
        Ok(plan)
    })
}
