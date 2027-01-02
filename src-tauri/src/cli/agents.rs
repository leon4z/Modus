// Purpose: `modus agent`, `modus check`, `modus projects`. Who is on this Mac, what each one loads, and what is wrong.

use super::context::{absolute, Agents, Context};
use super::plan::Plan;
use super::reply::{hint, or_empty, table, Failure, Reply};
use super::mask;
use crate::domains::agents::{AgentContext, ContextItem, LoadState, Reason};
use crate::domains::{agents, discover, rules, skills, tools};
use crate::platform::{config::CustomTool, env, tool_catalog::normalization::canonical_tool_id};
use serde_json::{json, Value};
use tauri::async_runtime::block_on;

#[derive(clap::Subcommand)]
pub(super) enum Command {
    /// List every agent Modus knows, whether it is on this Mac and whether it is enabled
    List,
    /// Show the rules, Skills, MCP servers, hooks and plugins an agent loads, and why some do not load
    Show {
        id: String,
        /// Look from inside this project folder
        #[arg(long)]
        project: Option<String>,
    },
    /// Let Modus manage agents. `all` means every agent found on this Mac
    Enable {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Stop managing agents. Their files stay as they are
    Disable {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Tell Modus that an agent keeps its files in another folder
    SetFolder {
        id: String,
        /// The folder now in use. Leave it out together with --reset
        #[arg(required_unless_present = "reset", conflicts_with = "reset")]
        folder: Option<String>,
        /// Which of the agent's usual folders this replaces, when it has several
        #[arg(long)]
        replaces: Option<String>,
        /// Go back to the usual folder
        #[arg(long)]
        reset: bool,
    },
    /// Add an agent Modus does not know. With --folder, the usual file names are looked up
    Add(Box<NewAgent>),
    /// Remove an agent that was added by hand. Its files stay as they are
    Remove { id: String },
    /// Install the command line of an agent with Homebrew. Only Kiro for now
    InstallCli { id: String },
}

#[derive(clap::Args)]
pub(super) struct NewAgent {
    /// Lowercase letters, digits and hyphens
    id: String,
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    folder: Option<String>,
    #[arg(long)]
    rules_folder: Option<String>,
    #[arg(long)]
    rule_file: Option<String>,
    #[arg(long)]
    skills_folder: Option<String>,
    #[arg(long)]
    mcp_file: Option<String>,
    #[arg(long)]
    config_file: Option<String>,
    /// The agent also reads the shared Skills folder
    #[arg(long)]
    reads_shared_skills: bool,
}

pub(super) fn run(context: &Context, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::List => list(context),
        Command::Show { id, project } => show(context, &id, project),
        Command::Enable { ids } => choose(context, &ids, true),
        Command::Disable { ids } => choose(context, &ids, false),
        Command::SetFolder { id, folder, replaces, reset: _ } => set_folder(context, &id, folder, replaces),
        Command::Add(agent) => add(context, *agent),
        Command::Remove { id } => remove(context, &id),
        Command::InstallCli { id } => install_cli(context, &id),
    }
}

pub(super) fn listed(context: &Context) -> Vec<Value> {
    let config = context.config();
    let all = context.registry().detect_all_for_config(&config);
    let enabled = tools::active_managed_tool_ids(&all, &config);
    let members = context.registry().members();
    let row = |tool: &crate::adapters::DetectedTool| {
        let inside: Vec<_> = members.iter().filter(|member| tool.detected && member.agent == tool.id && !member.is_agent)
            .map(|member| json!({ "id": member.address, "name": member.name }))
            .collect();
        let mut row = json!({
            "id": tool.id,
            "name": tool.name,
            "found": tool.detected,
            "enabled": tool.detected && enabled.contains(&tool.id),
            "added_by_user": config.custom_tools.iter().any(|own| canonical_tool_id(&own.id) == tool.id),
            "folder": tool.config_dir,
            "reads_shared_skills": skills::detected_tool_can_read_shared_skills(tool),
        });
        if !inside.is_empty() {
            row["members"] = json!(inside);
        }
        row
    };
    all.iter().map(row).collect()
}

pub(super) fn rows(agents: &[Value], also_missing: bool) -> String {
    let shown = agents.iter().filter(|agent| also_missing || agent["found"] == true);
    let state = |agent: &Value| match (agent["found"] == true, agent["enabled"] == true) {
        (false, _) => "not found",
        (_, true) => "enabled",
        _ => "off",
    };
    let row = |agent: &Value| [state(agent).into(), or_empty(agent["id"].as_str()), or_empty(agent["name"].as_str())];
    table(&shown.map(row).collect::<Vec<_>>())
}

fn list(context: &Context) -> Result<Reply, Failure> {
    let agents = listed(context);
    let mut text = rows(&agents, true);
    let members: Vec<_> = agents.iter().filter_map(|agent| agent["members"].as_array()).flatten().filter_map(|member| member["id"].as_str()).collect();
    if !members.is_empty() {
        text.push_str(&format!("\n\nMembers, each with files of its own: {}", members.join(", ")));
    }
    Ok(Reply::new(json!({ "agents": agents }), text))
}

fn show(context: &Context, id: &str, project: Option<String>) -> Result<Reply, Failure> {
    let tool = context.one(&Agents::just(id))?;
    let project = project.map(|path| absolute(&path).to_string_lossy().into_owned());
    let found = agents::look(&context.registry, &tool.id, project.clone())?;
    let shown = mask::value(&serde_json::to_value(&found).map_err(|_| Failure::from("unreadable"))?);
    let mut lines = vec![format!("{} ({})", tool.name, tool.id)];
    let titles = [("rules", "Rules"), ("skills", "Skills"), ("mcp", "MCP servers"), ("hooks", "Hooks"), ("plugins", "Plugins")];
    for (key, title) in titles {
        let Some(items) = shown[key].as_array() else { continue };
        lines.push(format!("\n{title} ({})", items.len()));
        let row = |item: &Value| {
            let name = match key {
                "hooks" => format!("{} {}", item["events"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(","), or_empty(item["command"].as_str())),
                _ => or_empty(item["name"].as_str()),
            };
            let state = match key {
                "plugins" => if item["enabled"] == false { "off".into() } else if item["missing"].is_string() { "broken".into() } else { "active".into() },
                _ => or_empty(item["state"].as_str()),
            };
            let reason = item["reason"].as_str().map(|reason| format!("({reason})")).unwrap_or_default();
            [format!("  {state}"), name, reason, or_empty(item["path"].as_str())]
        };
        lines.push(table(&items.iter().map(row).collect::<Vec<_>>()));
    }
    for unknown in &found.unknown {
        let unknown = serde_json::to_value(unknown).unwrap_or_default();
        lines.push(format!("\nModus cannot tell: {} ({})", or_empty(unknown["reason"].as_str()), or_empty(unknown["section"].as_str())));
    }
    Ok(Reply::new(json!({ "agent": tool.id, "project": project, "loads": shown }), lines.join("\n")))
}

fn choose(context: &Context, asked: &[String], enable: bool) -> Result<Reply, Failure> {
    context.change(|| {
        let config = context.config();
        let all = context.registry().detect_all_for_config(&config);
        let active = tools::active_managed_tool_ids(&all, &config);
        let on = |id: &String| active.contains(id);
        let mut ids: Vec<String> = Vec::new();
        for asked in asked.iter().flat_map(|ids| ids.split(',')).map(str::trim) {
            if asked == "all" {
                ids.extend(all.iter().filter(|tool| tool.detected).map(|tool| tool.id.clone()));
                continue;
            }
            let id = canonical_tool_id(asked);
            if !all.iter().any(|tool| tool.id == id && tool.detected) {
                return Err(Failure::usage("unknown_agent", format!("`{asked}` is not on this Mac. See `modus agent list`.")));
            }
            ids.push(id);
        }
        ids.sort();
        ids.dedup();
        ids.retain(|id| on(id) != enable);
        let mut plan = Plan::new(if enable { "Enable agents" } else { "Disable agents" });
        if ids.is_empty() {
            return Ok(plan);
        }
        let before = tools::get_managed_tools();
        // Before the first choice, every agent on this Mac counts as enabled.
        let mut next = if before.is_empty() { active.clone() } else { before.clone() };
        if enable {
            next.extend(ids.iter().cloned());
        } else {
            next.retain(|id| !ids.contains(id));
            plan.note("Files of these agents stay as they are. Modus only stops showing and syncing them.");
        }
        let detail = format!("{}: {}", if enable { "turn on" } else { "turn off" }, ids.join(", "));
        plan.step("setting", "enabled agents", &[], detail, move || {
            tools::set_managed_tools_domain(next, Some(before)).map(|()| None)
        });
        Ok(plan)
    })
}

fn set_folder(
    context: &Context,
    id: &str,
    folder: Option<String>,
    replaces: Option<String>,
) -> Result<Reply, Failure> {
    let folder = folder.map(|folder| absolute(&folder).to_string_lossy().into_owned()).unwrap_or_default();
    context.change(|| {
        let id = canonical_tool_id(id);
        let tools = context.registry().detect_all();
        let tool = tools.into_iter().find(|tool| tool.id == id).ok_or_else(|| {
            Failure::usage("unknown_agent", format!("There is no agent `{id}`. See `modus agent list`."))
        })?;
        let usual: Vec<_> = tool.folders.iter().map(|folder| folder.default_path.clone()).collect();
        let replaced = replaces.as_ref().map(|path| absolute(path).to_string_lossy().into_owned());
        let default = match (&replaced, &usual[..]) {
            (Some(path), _) if usual.contains(path) => path.clone(),
            (None, [only]) => only.clone(),
            (_, []) => return Err(Failure::usage("no_folder", format!("The folder of {} cannot be changed.", tool.name))),
            _ => {
                return Err(Failure::usage(
                    "which_folder",
                    format!("Say which folder with --replaces: {}", usual.join(", ")),
                ))
            }
        };
        let home = env::home_dir();
        let found = tools::try_tool_folder_domain(&mut context.registry(), &home, &id, &default, &folder)?;
        let mut plan = Plan::new(format!("Change the folder of {}", tool.name));
        let now = tool.folders.iter().find(|folder| folder.default_path == default).map(|folder| folder.path.clone());
        let next = if folder.is_empty() { default.clone() } else { folder.clone() };
        if now.as_ref() == Some(&next) {
            return Ok(plan);
        }
        let detail = format!(
            "from {}\nFound there: {} rules, {} Skills, {} MCP servers, {} configuration files",
            now.unwrap_or_default(), found.rules, found.skills, found.servers, found.configs
        );
        plan.note("No files are moved.");
        let folder = folder.clone();
        plan.step("setting", next, &[id.clone()], detail, move || {
            tools::set_tool_folder_domain(&mut context.registry(), &home, &id, &default, &folder).map(|_| None)
        });
        Ok(plan)
    })
}

fn add(context: &Context, new: NewAgent) -> Result<Reply, Failure> {
    let plain = |id: &str| !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !plain(&new.id) {
        return Err(Failure::usage("invalid_id", "Use lowercase letters, digits and hyphens for the id."));
    }
    context.change(|| {
        let id = canonical_tool_id(&new.id);
        if context.registry().detect_all().iter().any(|tool| tool.id == id) {
            return Err(Failure::usage("agent_exists", format!("There already is an agent `{id}`.")));
        }
        let found = match &new.folder {
            Some(folder) => tools::find_folder_sources_domain(&env::home_dir(), &absolute(folder).to_string_lossy())?,
            None => tools::FolderSources::default(),
        };
        let pick = |own: &Option<String>, found: &String| {
            own.as_ref().map_or(found.clone(), |path| absolute(path).to_string_lossy().into_owned())
        };
        let agent = CustomTool {
            id: id.clone(),
            name: new.name.clone().unwrap_or_else(|| new.id.clone()),
            icon: String::new(),
            config_dir: String::new(),
            rule_directory: pick(&new.rules_folder, &found.rule_directory),
            global_rule_file: pick(&new.rule_file, &found.global_rule_file),
            skills_dir: pick(&new.skills_folder, &found.skills_dir),
            shared_skill_direct_read: new.reads_shared_skills,
            mcp_config: pick(&new.mcp_file, &found.mcp_config),
            tool_config: pick(&new.config_file, &found.tool_config),
            rule_file: pick(&new.rule_file, &found.global_rule_file),
        };
        let places = [
            ("rules folder", &agent.rule_directory),
            ("rule file", &agent.global_rule_file),
            ("Skills folder", &agent.skills_dir),
            ("MCP file", &agent.mcp_config),
            ("configuration", &agent.tool_config),
        ];
        let known: Vec<_> = places.iter().filter(|(_, path)| !path.is_empty()).map(|(name, path)| format!("{name}: {path}")).collect();
        if known.is_empty() {
            return Err(Failure::usage("nothing_known", "Nothing is known about this agent yet. Pass --folder, or paths such as --skills-folder."));
        }
        let mut plan = Plan::new(format!("Add the agent {}", agent.name));
        plan.seal.add(serde_json::to_vec(&agent).map_err(|_| Failure::from("unreadable"))?);
        if agent.shared_skill_direct_read {
            plan.note("It counts as an agent that reads the shared Skills folder on its own.");
        }
        let before = tools::get_managed_tools();
        plan.step("setting", id.clone(), &[], known.join("\n"), move || {
            tools::add_custom_tool_domain(agent)?;
            // Without a choice so far, every agent counts as enabled, and so will this one.
            if !before.is_empty() {
                let next = before.iter().cloned().chain([id]).collect();
                tools::set_managed_tools_domain(next, Some(before))?;
            }
            Ok(None)
        });
        Ok(plan)
    })
}

fn remove(context: &Context, id: &str) -> Result<Reply, Failure> {
    context.change(|| {
        let id = canonical_tool_id(id);
        let own = tools::get_custom_tools_domain().into_iter().find(|tool| canonical_tool_id(&tool.id) == id);
        let own = own.ok_or_else(|| {
            Failure::usage("not_added_by_user", format!("`{id}` was not added by hand. Use `modus agent disable` for built-in agents."))
        })?;
        let mut plan = Plan::new(format!("Remove the agent {}", own.name));
        plan.seal.add(serde_json::to_string(&own).unwrap_or_default());
        plan.note("Its files stay as they are. To undo this, add the agent again.");
        plan.step("setting", id.clone(), &[], "", move || tools::remove_custom_tool_domain(id).map(|()| None));
        Ok(plan)
    })
}

fn install_cli(context: &Context, id: &str) -> Result<Reply, Failure> {
    let id = canonical_tool_id(id);
    context.change_unlocked(|| {
        let line = block_on(discover::discover_cli_command(id.clone()))?;
        let line = line.ok_or("The command line of this agent cannot be installed from here, or Homebrew is missing.")?;
        let mut plan = Plan::new(format!("Install the command line of {id}"));
        plan.note("Homebrew downloads and runs the installer of the maker.");
        let id = id.clone();
        plan.step("run", line.clone(), &[], "", move || {
            let result = block_on(discover::discover_cli_install(id, line))?;
            let result = serde_json::to_value(result).unwrap_or_default();
            let output = mask::output(result["output"].as_str().unwrap_or_default());
            if result["ok"] == true { Ok(Some(output)) } else { Err(format!("Homebrew did not finish. {}", output.lines().last().unwrap_or_default())) }
        });
        Ok(plan)
    })
}

pub(super) fn projects() -> Reply {
    let found = agents::list_agent_projects();
    let text = if found.is_empty() { "No agent has recorded a project.".into() } else { found.join("\n") };
    Reply::new(json!({ "projects": found }), text)
}

/// What the plugins of an agent bring that it really uses.
pub(super) struct FromPlugins<'a> {
    pub skills: Vec<&'a ContextItem>,
    pub servers: Vec<&'a ContextItem>,
}

impl<'a> FromPlugins<'a> {
    fn new(look: &'a AgentContext) -> Self {
        let on = |item: &&ContextItem| {
            let mut plugins = look.plugins.iter().flatten();
            plugins.any(|plugin| plugin.enabled == Some(true) && Some(&plugin.name) == item.plugin.as_ref())
                // Claude Code leaves out the one of the plugin itself while the user has the same.
                && (item.state != LoadState::Blocked || item.reason == Some(Reason::SameServer))
        };
        Self { skills: look.skills.iter().filter(on).collect(), servers: look.mcp.iter().filter(on).collect() }
    }
}

/// The same list Home shows, with the rule files only the Rules page mentions.
pub(super) fn check(context: &Context) -> Result<Reply, Failure> {
    let mut spare = Vec::new();
    let found = skills::scan_skill_inventory_domain(&context.registry())?.skills;
    for tool in context.enabled() {
        // Agents whose loading rules Modus does not know have no plugins to compare with.
        let Ok(look) = agents::look(&context.registry, &tool.id, None) else { continue };
        let from = FromPlugins::new(&look);
        spare.extend(super::skills::same_as_plugin(&found, &tool.id, &from));
        spare.extend(super::mcp::same_as_plugin(context, &tool.id, &from));
    }
    let registry = context.registry();
    let mut problems = Vec::new();
    for tool in tools::get_dashboard_domain(&registry).tools {
        problems.extend(tool.problems.iter().map(|problem| serde_json::to_value(problem).unwrap_or_default()));
    }
    for target in rules::get_managed_rules_state_domain(&registry).targets {
        if let Some(issue) = target.issue {
            problems.push(json!({
                "kind": "rule", "issue": issue, "toolIds": [target.tool_id], "path": target.target_path,
                "reason": target.reason, "message": target.message,
            }));
        }
    }
    for skill in found {
        spare.extend(super::skills::spare_copies(&skill));
        problems.extend(skill.problems.iter().map(|problem| serde_json::to_value(problem).unwrap_or_default()));
    }
    let lines: Vec<String> = problems.iter().flat_map(described).collect();
    let mut text = if lines.is_empty() { "Nothing needs attention.".into() } else { lines.join("\n") };
    if !spare.is_empty() {
        text.push_str("\n\nWorks, but could be tidied up:");
        for line in spare.iter().flat_map(described) {
            text.push_str(&format!("\n{line}"));
        }
    }
    for problem in &mut problems {
        // Only the app needs it, to remember what the user ignored.
        problem.as_object_mut().map(|problem| problem.remove("key"));
    }
    Ok(Reply::new(json!({ "problems": problems, "suggestions": spare }), hint(&text)))
}

fn described(problem: &Value) -> Vec<String> {
    let text = |key: &str| or_empty(problem[key].as_str());
    let agents = problem["toolIds"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    match problem["kind"].as_str().unwrap_or_default() {
        "config_unreadable" => vec![format!("{agents}: the folder cannot be read")],
        "config_missing" => vec![format!("{agents}: a chosen folder or file does not exist. See `modus agent set-folder`")],
        "unreadable_file" => vec![format!("{agents}: {} cannot be read or has a syntax error", text("path"))],
        "hooks" => problem["hooks"].as_array().into_iter().flatten().map(|hook| {
            let missing = hook["missing"].as_str().map(|path| format!(" {path}")).unwrap_or_default();
            format!("{agents}: hook {} ({}{missing}) in {}", or_empty(hook["command"].as_str()), or_empty(hook["reason"].as_str()), or_empty(hook["path"].as_str()))
        }).collect(),
        "rule" if problem["issue"] == "exception" => {
            vec![format!("{agents}: the global rule cannot be written ({}). See `modus rule target`", text("reason"))]
        }
        "rule" => vec![format!("{agents}: the global rule in {} is out of date. `modus rule sync --agent {agents}`", text("path"))],
        "broken_link" => vec![format!("Skill {}: broken link at {}", text("skill"), text("path"))],
        "different_copies" => vec![format!("Skill {}: {} different versions ({agents}). `modus skill diff {}`", text("skill"), problem["count"], text("skill"))],
        "plugin_missing" => vec![format!(
            "{agents}: plugin {} does not load, because {} is gone. Put the folder back or remove the plugin. See `modus plugin list --agent {agents}`",
            text("name"), text("path"),
        )],
        "same_as_plugin" if problem["server"].is_string() => vec![format!(
            "MCP server {}: {agents} already gets the same one from the plugin {}. `modus mcp remove {} --agent {agents} --source {}`",
            text("server"), text("plugin"), text("server"), text("source"),
        )],
        "same_as_plugin" => vec![format!(
            "Skill {}: {agents} already gets the same one from the plugin {}, so {} is not needed. `modus skill remove {} --agent {agents}`",
            text("skill"), text("plugin"), text("path"), text("skill"),
        )],
        "same_as_shared" => vec![format!(
            "Skill {}: {agents} already gets the same one from the shared folder, so the copy at {} is not needed. `modus skill remove {} --agent {}`",
            text("skill"), text("path"), text("skill"), agents.replace(", ", ","),
        )],
        kind => vec![format!("{agents}: {kind}")],
    }
}
