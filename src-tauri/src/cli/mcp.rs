// Purpose: `modus mcp`. MCP servers in the files of each agent. Keys go in, but never come out.

use super::agents::FromPlugins;
use crate::domains::agents::ContextItem;
use crate::domains::mcp::dialects;
use super::context::{Agents, Context};
use super::mask::{self, HIDDEN};
use super::plan::Plan;
use super::reply::{or_empty, table, Failure, Reply};
use crate::domains::agents::masked;
use crate::domains::discover;
use crate::domains::mcp::adding::{self, AddTarget, Edit, Prepared};
use crate::domains::mcp::dialects::{NewServer, Transport};
use crate::domains::mcp::list_mcp_config_sources_domain;
use crate::platform::programs;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Read;
use tauri::async_runtime::block_on;

const FEATURED: &str = include_str!("../../../src/lib/features/discover/domain/serverCatalog.json");

#[derive(clap::Subcommand)]
pub(super) enum Command {
    /// List the MCP servers of agents
    List {
        #[command(flatten)]
        agents: Agents,
    },
    /// Show how one server is set up, with keys covered
    Show {
        name: String,
        #[command(flatten)]
        agents: Agents,
    },
    /// Search the MCP directory of GitHub
    Search { words: Vec<String> },
    /// List the servers Modus recommends
    Featured,
    /// List the files servers can be added to
    Files {
        #[command(flatten)]
        agents: Agents,
    },
    /// Add a server to agents
    Add(Box<New>),
    /// Change a server. What is not named stays as it is
    Edit(Box<Change>),
    /// Remove a server from agents
    Remove {
        name: String,
        #[command(flatten)]
        to: Files,
    },
}

#[derive(clap::Args)]
pub(super) struct Files {
    #[command(flatten)]
    agents: Agents,
    /// Which file, when an agent has several. See `modus mcp files`
    #[arg(long, value_name = "ID")]
    source: Option<String>,
}

#[derive(clap::Args)]
pub(super) struct Values {
    /// An environment variable, NAME=VALUE. Not for keys
    #[arg(long, value_name = "NAME=VALUE")]
    env: Vec<String>,
    /// A request header, NAME=VALUE. Not for keys
    #[arg(long, value_name = "NAME=VALUE")]
    header: Vec<String>,
    /// A key, read from an environment variable: `API_KEY=env:MY_KEY` or `Authorization=Bearer env:MY_KEY`
    #[arg(long, value_name = "NAME=env:VARIABLE")]
    secret: Vec<String>,
    /// The name of a header or variable whose value comes on standard input
    #[arg(long, value_name = "NAME")]
    secret_stdin: Option<String>,
}

#[derive(clap::Args)]
pub(super) struct New {
    /// Left out with --featured, it is the usual name
    #[arg(required_unless_present = "featured")]
    name: Option<String>,
    #[command(flatten)]
    to: Files,
    /// The address of an online server
    #[arg(long, group = "what")]
    url: Option<String>,
    /// The program of a local server
    #[arg(long, group = "what")]
    command: Option<String>,
    /// One of `modus mcp featured`
    #[arg(long, group = "what", value_name = "ID")]
    featured: Option<String>,
    /// Copy the server from this agent, with its keys
    #[arg(long, group = "what", value_name = "AGENT")]
    from: Option<String>,
    /// Which file of that agent
    #[arg(long, requires = "from", value_name = "ID")]
    from_source: Option<String>,
    /// Leave out headers and variables of the server that is copied
    #[arg(long, requires = "from")]
    drop_secrets: bool,
    /// An argument for the program. Repeat it, and write `--arg=-y` for one that starts with a hyphen
    #[arg(long = "arg", requires = "command", allow_hyphen_values = true)]
    args: Vec<String>,
    /// The online server uses the older SSE transport
    #[arg(long, requires = "url")]
    sse: bool,
    /// Prefer the local way to run a featured server
    #[arg(long, requires = "featured")]
    local: bool,
    #[command(flatten)]
    values: Values,
}

#[derive(clap::Args)]
pub(super) struct Change {
    name: String,
    #[command(flatten)]
    to: Files,
    #[arg(long)]
    url: Option<String>,
    #[arg(long)]
    command: Option<String>,
    /// All arguments from now on. Repeat it for each
    #[arg(long = "arg", allow_hyphen_values = true)]
    args: Vec<String>,
    #[arg(long, conflicts_with = "args")]
    no_args: bool,
    /// Remove the header or variable with this name
    #[arg(long, value_name = "NAME")]
    unset: Vec<String>,
    /// Remove every header and variable that is not set now
    #[arg(long)]
    drop_secrets: bool,
    #[command(flatten)]
    values: Values,
}

pub(super) fn run(context: &Context, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::List { agents } => {
            let found = found(context, &agents, None)?;
            let text = if found.is_empty() { "No MCP servers found.".into() } else { rows(&found) };
            Ok(Reply::new(json!({ "servers": found }), text))
        }
        Command::Show { name, agents } => {
            let found = found(context, &agents, Some(&name))?;
            if found.is_empty() {
                return Err(gone(&name));
            }
            let text = found.iter().map(described).collect::<Vec<_>>().join("\n\n");
            Ok(Reply::new(json!({ "servers": found }), text))
        }
        Command::Search { words } => search(&words.join(" ")),
        Command::Featured => Ok(featured()),
        Command::Files { agents } => files(context, &agents),
        Command::Add(new) => add(context, *new),
        Command::Edit(change) => edit(context, *change),
        Command::Remove { name, to } => remove(context, &name, &to),
    }
}

fn gone(name: &str) -> Failure {
    Failure::usage("mcp_gone", format!("None of these agents has a server `{name}`. See `modus mcp list`."))
}

fn found(context: &Context, asked: &Agents, name: Option<&str>) -> Result<Vec<Value>, Failure> {
    let mut found = Vec::new();
    for tool in context.agents(asked)? {
        let sources = list_mcp_config_sources_domain(&context.registry(), tool.id.clone());
        for source in sources {
            for server in source.servers.iter().filter(|server| name.is_none_or(|name| server.name == name)) {
                let online = server.url.as_deref().map(mask::host);
                let mut values = server.env_keys.clone();
                // For many agents the list leaves arguments out, so they are counted in the entry itself.
                let target = AddTarget { tool_id: tool.id.clone(), source_id: source.id.clone() };
                let own = adding::read_server(&context.registry(), &target, &server.name, &context.config()).ok().map(|(own, _)| own);
                let program = match (&own, &server.command) {
                    (Some(own), _) if !own.command.is_empty() => Some(mask::program(&own.command, &own.args)),
                    (_, command) => command.as_deref().map(|command| mask::program(command, &server.args)),
                };
                let arguments = own.as_ref().map(|own| own.args.len());
                if name.is_some() {
                    values.extend(own.into_iter().flat_map(|own| own.headers.into_keys()));
                }
                found.push(json!({
                    "name": server.name, "agent": tool.id, "source": source.id, "path": source.path,
                    "enabled": server.enabled, "host": online, "program": program,
                    "arguments": arguments, "values": values,
                }));
            }
        }
    }
    Ok(found)
}

/// Servers the user added, of which the agent gets the same one from a plugin.
pub(super) fn same_as_plugin(context: &Context, agent: &str, from: &FromPlugins) -> Vec<Value> {
    let mut found = Vec::new();
    if from.servers.is_empty() {
        return found;
    }
    let sources = list_mcp_config_sources_domain(&context.registry(), agent.into());
    for source in sources {
        for own in source.servers.iter().filter(|server| server.enabled) {
            let target = AddTarget { tool_id: agent.into(), source_id: source.id.clone() };
            let Ok(set_up) = adding::read_server(&context.registry(), &target, &own.name, &context.config()) else { continue };
            let same = |item: &&&ContextItem| {
                item.server().and_then(|server| dialects::read(&own.name, server)).is_some_and(|other| dialects::same(&set_up, &other))
            };
            if let Some(item) = from.servers.iter().find(same) {
                found.push(json!({
                    "kind": "same_as_plugin", "server": own.name, "toolIds": [agent], "source": source.id, "path": source.path, "plugin": item.plugin,
                }));
            }
        }
    }
    found
}

fn rows(found: &[Value]) -> String {
    let row = |server: &Value| {
        let text = |key: &str| or_empty(server[key].as_str());
        let what = server["host"].as_str().or(server["program"].as_str());
        let state = if server["enabled"] == false { "off" } else { "" };
        [text("name"), text("agent"), or_empty(what), state.into(), text("source")]
    };
    table(&found.iter().map(row).collect::<Vec<_>>())
}

fn described(server: &Value) -> String {
    let text = |key: &str| or_empty(server[key].as_str());
    let mut lines = vec![format!("{} in {}  {}", text("name"), text("agent"), text("path"))];
    match server["host"].as_str() {
        Some(host) => lines.push(format!("  online at {host}")),
        None => lines.push(match server["arguments"].as_u64() {
            Some(1) => format!("  runs {} (1 argument)", text("program")),
            Some(count) => format!("  runs {} ({count} arguments)", text("program")),
            None => format!("  runs {} (its arguments could not be read)", text("program")),
        }),
    }
    let names: Vec<_> = server["values"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !names.is_empty() {
        lines.push(format!("  with {} (values are not shown)", names.join(", ")));
    }
    lines.join("\n")
}

fn search(words: &str) -> Result<Reply, Failure> {
    let found = block_on(discover::discover_servers(words.into()))?;
    let found = serde_json::to_value(found).map_err(|_| Failure::from("unreadable"))?;
    let row = |server: &Value| {
        let way = server["ways"].as_array().and_then(|ways| ways.first());
        let how = way.map_or("cannot be added by Modus".into(), |way| match way["url"].as_str().filter(|url| !url.is_empty()) {
            Some(url) => format!("--url {url}"),
            None => {
                let args = way["args"].as_array().into_iter().flatten().filter_map(Value::as_str);
                format!("--command {} {}", or_empty(way["command"].as_str()), args.map(|arg| format!("--arg={arg}")).collect::<Vec<_>>().join(" "))
            }
        });
        [or_empty(server["title"].as_str()), or_empty(server["repo"].as_str()), how]
    };
    let rows: Vec<_> = found.as_array().into_iter().flatten().map(row).collect();
    let text = if rows.is_empty() { "Nothing found.".into() } else { table(&rows) };
    Ok(Reply::new(json!({ "servers": found }), text))
}

fn catalog() -> Vec<Value> {
    serde_json::from_str(FEATURED).unwrap_or_default()
}

fn featured() -> Reply {
    let shown: Vec<Value> = catalog().iter().map(|server| {
        let ways = server["ways"].as_array().into_iter().flatten().map(|way| {
            let inputs = way["inputs"].as_array().into_iter().flatten();
            let inputs: Vec<_> = inputs.map(|input| json!({ "name": input["name"], "place": input["place"], "secret": input["secret"], "required": input["required"] })).collect();
            json!({ "kind": if way["transport"] == "stdio" { "local" } else { "online" }, "needs": inputs })
        });
        json!({
            "id": server["id"], "title": server["title"], "description": server["en"],
            "ways": ways.collect::<Vec<_>>(), "sign_in": server["login"], "homepage": server["homepage"],
        })
    }).collect();
    let row = |server: &Value| {
        let needs = server["ways"][0]["needs"].as_array().into_iter().flatten().filter(|input| input["required"] == true);
        let needs = needs.filter_map(|input| input["name"].as_str()).collect::<Vec<_>>().join(", ");
        let needs = if needs.is_empty() { String::new() } else { format!("needs {needs}") };
        [or_empty(server["id"].as_str()), or_empty(server["description"].as_str()), needs]
    };
    let text = table(&shown.iter().map(row).collect::<Vec<_>>());
    Reply::new(json!({ "servers": shown }), text)
}

fn files(context: &Context, asked: &Agents) -> Result<Reply, Failure> {
    let agents: Vec<String> = context.agents(asked)?.into_iter().map(|tool| tool.id).collect();
    // Any server will do to ask where one can go.
    let any = NewServer {
        name: "modus-looks-for-files".into(),
        transport: Transport::Http,
        url: "https://example.com".into(),
        headers: BTreeMap::new(),
        command: String::new(),
        args: vec![],
        env: BTreeMap::new(),
    };
    let places = adding::places(&context.registry(), &any, &context.config())?;
    let shown: Vec<Value> = places.iter().filter(|place| agents.contains(&place.tool_id)).map(|place| {
        json!({ "agent": place.tool_id, "source": place.source_id, "label": place.label, "path": place.path, "problem": place.problem })
    }).collect();
    let row = |place: &Value| ["agent", "source", "path", "problem"].map(|key| or_empty(place[key].as_str()));
    let text = table(&shown.iter().map(row).collect::<Vec<_>>());
    Ok(Reply::new(json!({ "files": shown }), text))
}

/// Everything that was passed for headers and variables. `shown` tells what may be printed.
#[derive(Default, Clone)]
struct Given {
    env: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    /// May be either. The server decides.
    secrets: BTreeMap<String, String>,
}

fn pair(text: &str) -> Result<(String, String), Failure> {
    let (name, value) = text.split_once('=').ok_or_else(|| Failure::usage("no_value", "Write names and values as NAME=VALUE."))?;
    Ok((name.trim().into(), value.trim().into()))
}

impl Values {
    fn read(&self) -> Result<Given, Failure> {
        let open = |texts: &[String]| {
            texts.iter().map(|text| {
                let (name, value) = pair(text)?;
                if mask::names_secret(&name) || mask::is_secret(&value) {
                    return Err(Failure::usage(
                        "looks_like_a_key",
                        format!("{name} looks like a key. Put it in an environment variable and pass --secret '{name}=env:VARIABLE', or use --secret-stdin {name}."),
                    ));
                }
                Ok((name, value))
            }).collect::<Result<BTreeMap<_, _>, Failure>>()
        };
        let mut given = Given { env: open(&self.env)?, headers: open(&self.header)?, secrets: BTreeMap::new() };
        for text in &self.secret {
            let (name, value) = pair(text)?;
            let Some((before, variable)) = value.rsplit_once("env:") else {
                return Err(Failure::usage("key_in_command", format!("Do not write keys into a command. Use --secret '{name}=env:VARIABLE'.")));
            };
            let secret = std::env::var(variable).ok().filter(|value| !value.is_empty());
            let secret = secret.ok_or_else(|| Failure::usage("no_such_variable", format!("The environment variable {variable} is empty or not set.")))?;
            given.secrets.insert(name, format!("{before}{secret}"));
        }
        if let Some(name) = &self.secret_stdin {
            let mut secret = String::new();
            std::io::stdin().take(8 * 1024 + 1).read_to_string(&mut secret).map_err(|_| Failure::from("unreadable"))?;
            let secret = secret.trim();
            if secret.is_empty() {
                return Err("no_input".into());
            }
            given.secrets.insert(name.clone(), secret.into());
        }
        Ok(given)
    }
}

/// Arguments and addresses end up in the history of the terminal and in conversations, like the rest of a command.
fn without_keys(url: Option<&str>, command: Option<&str>, args: &[String]) -> Result<(), Failure> {
    let refuse = |what: &str| {
        Err(Failure::usage(
            "looks_like_a_key",
            format!("{what} looks like a key. Do not write keys into a command. Pass it with --secret if the server takes it as a variable or header. Otherwise ask the user to add it in the app."),
        ))
    };
    if url.is_some_and(mask::is_secret) {
        return refuse("A part of the address");
    }
    let words: Vec<&str> = command.into_iter().flat_map(str::split_whitespace).chain(args.iter().map(String::as_str)).collect();
    mask::secret_word(&words).map_or(Ok(()), refuse)
}

/// How a server reads in a preview.
fn preview(server: &NewServer, open: &Given, from: bool) -> String {
    let mut lines = Vec::new();
    if server.transport == Transport::Stdio {
        let args = server.args.iter().map(|arg| masked(arg)).collect::<Vec<_>>().join(" ");
        lines.push(if from { format!("{} ({} arguments, copied as they are)", mask::program(&server.command, &server.args), server.args.len()) } else { format!("{} {args}", masked(&server.command)).trim().into() });
    } else {
        lines.push(mask::host(&server.url));
    }
    for (values, known) in [(&server.headers, &open.headers), (&server.env, &open.env)] {
        for (name, value) in values {
            let placeholder = value.contains("YOUR_") && !from && !open.secrets.contains_key(name);
            let shown = known.get(name) == Some(value) || placeholder;
            lines.push(format!("{name} = {}", if shown { value } else { HIDDEN }));
        }
    }
    lines.join("\n")
}

/// One of the servers Modus recommends, with a placeholder for everything that is still missing.
fn recommended(id: &str, local: bool, name: Option<&str>, given: &mut Given, notes: &mut Vec<String>) -> Result<NewServer, Failure> {
    let all = catalog();
    let entry = all.iter().find(|entry| entry["id"] == id).ok_or_else(|| Failure::usage("not_found", format!("`{id}` is not in `modus mcp featured`.")))?;
    let ways = entry["ways"].as_array().map(Vec::as_slice).unwrap_or_default();
    let way = ways.iter().find(|way| !local || way["transport"] == "stdio");
    let way = way.ok_or_else(|| Failure::usage("no_local_way", "This server only runs online."))?;
    let mut fields = way.clone();
    fields["name"] = name.unwrap_or(entry["name"].as_str().unwrap_or(id)).into();
    let mut server: NewServer = serde_json::from_value(fields).map_err(|_| Failure::from("unreadable"))?;
    for input in way["inputs"].as_array().into_iter().flatten() {
        let text = |key: &str| input[key].as_str().unwrap_or_default();
        let (name, before, after) = (text("name"), text("before"), text("after"));
        let required = input["required"] == true;
        let missing = |given: &Given| !given.secrets.contains_key(name) && !given.env.contains_key(name) && !given.headers.contains_key(name);
        if let Some(secret) = given.secrets.get_mut(name) {
            if !secret.starts_with(before) {
                *secret = format!("{before}{secret}{after}");
            }
        }
        if !missing(given) {
            continue;
        }
        if !required {
            notes.push(format!("It also takes {name}, which is optional. Pass it with --secret."));
            continue;
        }
        let word: String = name.to_uppercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let values = if input["place"] == "header" { &mut server.headers } else { &mut server.env };
        values.insert(name.into(), format!("{before}YOUR_{word}{after}"));
        notes.push(format!("{name} is still missing, so a placeholder is written. Add it later with `modus mcp edit {} --secret '{name}=env:VARIABLE'`. {}", server.name, or_empty(entry["homepage"].as_str())));
    }
    if entry["login"] == true {
        notes.push("Sign in from the agent when it first uses the server.".into());
    }
    Ok(server)
}

/// The file of an agent that has this server.
fn having(context: &Context, name: &str, agent: &str, source: Option<&str>) -> Result<AddTarget, Failure> {
    let sources = list_mcp_config_sources_domain(&context.registry(), agent.into());
    let has: Vec<String> = sources.into_iter()
        .filter(|found| source.is_none_or(|source| found.id == source) && found.servers.iter().any(|server| server.name == name))
        .map(|source| source.id)
        .collect();
    match &has[..] {
        [one] => Ok(AddTarget { tool_id: agent.into(), source_id: one.clone() }),
        [] => Err(Failure::usage("mcp_gone", format!("{agent} has no server `{name}`{}.", if source.is_some() { " in this file" } else { "" }))),
        several => Err(which(agent, several)),
    }
}

fn which(agent: &str, sources: &[String]) -> Failure {
    Failure::usage("which_file", format!("{agent} has several files. Choose one agent and one file with --source: {}", sources.join(", ")))
}

fn add(context: &Context, new: New) -> Result<Reply, Failure> {
    without_keys(new.url.as_deref(), new.command.as_deref(), &new.args)?;
    let mut given = new.values.read()?;
    let mut notes = Vec::new();
    let mut server = if let Some(id) = &new.featured {
        recommended(id, new.local, new.name.as_deref(), &mut given, &mut notes)?
    } else {
        let name = new.name.clone().unwrap_or_default();
        if let Some(agent) = &new.from {
            let agent = context.agents(&Agents::just(agent))?.remove(0).id;
            let target = having(context, &name, &agent, new.from_source.as_deref())?;
            let (mut server, more) = adding::read_server(&context.registry(), &target, &name, &context.config())?;
            if new.drop_secrets {
                server.headers.clear();
                server.env.clear();
            }
            let names: Vec<_> = server.headers.keys().chain(server.env.keys()).map(String::as_str).collect();
            if !names.is_empty() {
                notes.push(format!("The values of {} are copied too. Leave them out with --drop-secrets.", names.join(", ")));
            }
            if !more.is_empty() {
                notes.push(format!("These settings are special to {agent} and are not copied: {}", more.join(", ")));
            }
            server
        } else {
            NewServer {
                name,
                transport: match (&new.url, new.sse) {
                    (None, _) => Transport::Stdio,
                    (_, true) => Transport::Sse,
                    _ => Transport::Http,
                },
                url: new.url.clone().unwrap_or_default(),
                headers: BTreeMap::new(),
                command: new.command.clone().ok_or(()).or_else(|()| new.url.as_ref().map(|_| String::new()).ok_or_else(|| {
                    Failure::usage("no_server", "Say what to add with --url, --command, --featured or --from.")
                }))?,
                args: new.args.clone(),
                env: BTreeMap::new(),
            }
        }
    };
    let online = server.transport != Transport::Stdio;
    if online && !given.env.is_empty() || !online && !given.headers.is_empty() {
        return Err("mcp_other_kind".into());
    }
    server.headers.extend(given.headers.clone());
    server.env.extend(given.env.clone());
    let values = if online { &mut server.headers } else { &mut server.env };
    values.extend(given.secrets.clone());
    let from = new.from.is_some();
    if !online && programs::find(&server.command).is_none() {
        notes.push(format!("`{}` is not installed on this Mac, so the server will not start yet.", mask::program(&server.command, &[])));
    }
    let detail = preview(&server, &given, from);
    context.change(|| {
        let agents = context.chosen_agents(&new.to.agents)?;
        let config = context.config();
        let mut plan = Plan::new(format!("Add the MCP server {}", server.name));
        notes.iter().for_each(|note| plan.note(note));
        let places = adding::places(&context.registry(), &server, &config)?;
        for tool in &agents {
            let id = &tool.id;
            let known: Vec<_> = places.iter().filter(|place| place.tool_id == *id).collect();
            let fits: Vec<_> = known.iter().filter(|place| new.to.source.as_ref().is_none_or(|source| place.source_id == *source)).collect();
            let place = match &fits[..] {
                [one] => Ok(one),
                [] => Err(Failure::from("mcp_unsupported")),
                several => Err(which(id, &several.iter().map(|place| place.source_id.clone()).collect::<Vec<_>>())),
            };
            let prepared = place.and_then(|place| {
                let target = AddTarget { tool_id: id.clone(), source_id: place.source_id.clone() };
                let prepared = adding::prepare(&context.registry(), &server, &target, &config)?;
                Ok((prepared, place.twin.clone()))
            });
            match prepared {
                Ok((prepared, twin)) => {
                    if let Some(twin) = twin {
                        plan.note(format!("{id} already has the same service under the name {twin}."));
                    }
                    let action = if prepared.creates() { "create" } else { "change" };
                    step(&mut plan, action, prepared, &detail);
                }
                Err(failure) if new.to.agents.all() => plan.note(format!("{id} is left out. {}", failure.message)),
                Err(failure) => return Err(Failure { message: format!("{id}: {}", failure.message), ..failure }),
            }
        }
        Ok(plan)
    })
}

/// The code covers the whole file with its keys, and none of it is shown.
fn step(plan: &mut Plan, action: &'static str, prepared: Prepared, detail: &str) {
    let (before, after) = prepared.contents();
    plan.seal.add(before.unwrap_or_default());
    plan.seal.add(after);
    let path = prepared.path.display().to_string();
    let agent = [prepared.tool.clone()];
    plan.step(action, path, &agent, detail, move || prepared.write().map(|()| None));
}

/// Runs `check` on the file of each agent that has the server.
fn each(context: &Context, name: &str, to: &Files, plan: &mut Plan, check: impl Fn(&mut Plan, &AddTarget) -> Result<(), Failure>) -> Result<(), Failure> {
    let any = RefCell::new(false);
    for tool in context.chosen_agents(&to.agents)? {
        let done = having(context, name, &tool.id, to.source.as_deref()).and_then(|target| {
            *any.borrow_mut() = true;
            check(plan, &target)
        });
        match done {
            // Most agents simply do not have it.
            Err(failure) if to.agents.all() && failure.code == "mcp_gone" => {}
            Err(failure) if to.agents.all() => plan.note(format!("{} is left out. {}", tool.id, failure.message)),
            other => other?,
        }
    }
    if any.into_inner() { Ok(()) } else { Err(gone(name)) }
}

fn edit(context: &Context, change: Change) -> Result<Reply, Failure> {
    without_keys(change.url.as_deref(), change.command.as_deref(), &change.args)?;
    let given = change.values.read()?;
    let args = if change.no_args { Some(vec![]) } else { Some(change.args.clone()).filter(|args| !args.is_empty()) };
    let nothing = change.url.is_none() && change.command.is_none() && args.is_none() && change.unset.is_empty()
        && !change.drop_secrets && given.env.is_empty() && given.headers.is_empty() && given.secrets.is_empty();
    if nothing {
        return Err(Failure::usage("nothing_to_change", "Say what to change, such as --url, --arg, --secret or --unset."));
    }
    context.change(|| {
        let config = context.config();
        let mut plan = Plan::new(format!("Change the MCP server {}", change.name));
        each(context, &change.name, &change.to, &mut plan, |plan, target| {
            let servers = list_mcp_config_sources_domain(&context.registry(), target.tool_id.clone());
            let online = servers.iter().filter(|source| source.id == target.source_id).flat_map(|source| &source.servers)
                .any(|server| server.name == change.name && server.url.is_some());
            let mut edit = Edit {
                url: change.url.clone(),
                command: change.command.clone(),
                args: args.clone(),
                env: given.env.clone(),
                headers: given.headers.clone(),
                remove: change.unset.clone(),
                drop_secrets: change.drop_secrets,
            };
            if online { &mut edit.headers } else { &mut edit.env }.extend(given.secrets.clone());
            let (prepared, kept) = adding::prepare_edit(&context.registry(), target, &change.name, &edit, &config)?;
            let mut lines = Vec::new();
            lines.extend(edit.url.as_deref().map(|url| format!("address: {}", mask::host(url))));
            lines.extend(edit.command.as_deref().map(|command| format!("program: {}", masked(command))));
            lines.extend(edit.args.as_ref().map(|args| format!("arguments: {}", args.iter().map(|arg| masked(arg)).collect::<Vec<_>>().join(" "))));
            for (name, value) in edit.headers.iter().chain(&edit.env) {
                let shown = if given.secrets.contains_key(name) { HIDDEN } else { value };
                lines.push(format!("{name} = {shown}"));
            }
            lines.extend(edit.remove.iter().map(|name| format!("remove {name}")));
            if edit.drop_secrets {
                lines.push("remove every other header and variable".into());
            }
            if !kept.is_empty() {
                plan.note(format!("What now runs or answers also receives the values of {}. Use --drop-secrets if it should not.", kept.join(", ")));
            }
            let (before, after) = prepared.contents();
            if before != Some(after) {
                step(plan, "change", prepared, &lines.join("\n"));
            }
            Ok(())
        })?;
        Ok(plan)
    })
}

fn remove(context: &Context, name: &str, to: &Files) -> Result<Reply, Failure> {
    context.change(|| {
        let config = context.config();
        let mut plan = Plan::new(format!("Remove the MCP server {name}"));
        plan.note("A backup of each file is kept.");
        each(context, name, to, &mut plan, |plan, target| {
            let prepared = adding::prepare_removal(&context.registry(), target, name, &config)?;
            step(plan, "change", prepared, &format!("without {name}"));
            Ok(())
        })?;
        Ok(plan)
    })
}
