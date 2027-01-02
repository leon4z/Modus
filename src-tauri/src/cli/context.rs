// Purpose: What every command starts from: the agents, the settings and how it may go ahead.

use super::plan::{self, Consent, Plan};
use super::reply::{Failure, Reply};
use crate::adapters::{DetectedTool, ToolRegistry};
use crate::domains::tools::active_managed_tool_ids;
use crate::platform::config::{load_config, AppConfig};
use crate::platform::tool_adapters::members::{member_address, split_member};
use crate::platform::tool_catalog::normalization::canonical_tool_id;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Larger than any rule or configuration file Modus opens.
const LONGEST_INPUT: u64 = 4 * 1024 * 1024;

pub(super) struct Context {
    pub registry: Mutex<ToolRegistry>,
    pub version: String,
    pub consent: Consent,
}

#[derive(clap::Args, Default)]
pub(super) struct Agents {
    /// Agent id such as `claude-code`. Several with commas, or `all` for every enabled agent
    #[arg(long = "agent", short = 'a', value_name = "ID", value_delimiter = ',')]
    ids: Vec<String>,
}

impl Agents {
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn all(&self) -> bool {
        self.ids.iter().any(|id| id == "all")
    }

    pub fn just(id: &str) -> Self {
        Self { ids: vec![id.into()] }
    }
}

impl Context {
    /// Only one thread runs here, so waiting for the registry would mean waiting forever.
    pub fn registry(&self) -> MutexGuard<'_, ToolRegistry> {
        self.registry.try_lock().expect("the registry is already in use")
    }

    pub fn config(&self) -> AppConfig {
        load_config()
    }

    pub fn change<'a>(&self, build: impl Fn() -> Result<Plan<'a>, Failure>) -> Result<Reply, Failure> {
        plan::propose(&self.consent, true, build)
    }

    /// For changes that download or run programs. Whatever they write themselves takes the lock.
    pub fn change_unlocked<'a>(&self, build: impl Fn() -> Result<Plan<'a>, Failure>) -> Result<Reply, Failure> {
        plan::propose(&self.consent, false, build)
    }

    /// Enabled agents that are on this Mac.
    pub fn enabled(&self) -> Vec<DetectedTool> {
        let config = self.config();
        let tools = self.registry().detect_all_for_config(&config);
        let active = active_managed_tool_ids(&tools, &config);
        tools.into_iter().filter(|tool| tool.detected && active.contains(&tool.id)).collect()
    }

    /// The agents that were asked for. Nobody asked for means all, for commands that only look.
    pub fn agents(&self, asked: &Agents) -> Result<Vec<DetectedTool>, Failure> {
        let enabled = self.enabled();
        if asked.is_empty() || asked.all() {
            return Ok(enabled);
        }
        let mut found = Vec::new();
        for id in &asked.ids {
            let id = canonical_tool_id(id.trim());
            let Some(tool) = enabled.iter().find(|tool| tool.id == id) else {
                let ids: Vec<_> = enabled.iter().map(|tool| tool.id.as_str()).collect();
                return Err(Failure::usage(
                    "unknown_agent",
                    format!("`{id}` is not an enabled agent. Enabled: {}. Turn others on with `modus agent enable`.", ids.join(", ")),
                ));
            };
            if !found.iter().any(|known: &DetectedTool| known.id == id) {
                found.push(tool.clone());
            }
        }
        Ok(found)
    }

    /// For commands that change something, which never guess where.
    pub fn chosen_agents(&self, asked: &Agents) -> Result<Vec<DetectedTool>, Failure> {
        if asked.is_empty() {
            return Err(Failure::usage("no_agent", "Say which agents with --agent ID, or --agent all."));
        }
        self.agents(asked)
    }

    /// The same where `hermes-agent:coder` means one member of an agent alone. An agent
    /// id, and `all`, never include the members that have an address.
    pub fn agents_or_members(&self, asked: &Agents) -> Result<Vec<DetectedTool>, Failure> {
        if asked.is_empty() || asked.all() {
            return self.agents(asked);
        }
        let mut found: Vec<DetectedTool> = Vec::new();
        for id in &asked.ids {
            let (agent, member) = split_member(id.trim());
            if agent == "all" {
                return Err(Failure::usage("unknown_agent", format!("`{id}` does not exist. Use `all` alone, or name the agent.")));
            }
            let agent = self.agents(&Agents::just(agent))?.remove(0);
            let tool = match member {
                None => agent,
                Some(member) => self.member(agent, member)?,
            };
            if !found.iter().any(|known| known.id == tool.id) {
                found.push(tool);
            }
        }
        Ok(found)
    }

    fn member(&self, agent: DetectedTool, member: &str) -> Result<DetectedTool, Failure> {
        let address = member_address(&agent.id, member);
        let members = self.registry().members().into_iter().filter(|known| known.agent == agent.id).collect::<Vec<_>>();
        if members.iter().any(|known| known.is_agent && known.id == member) {
            return Ok(agent);
        }
        let config = self.config();
        let found = self.registry().detect_members(std::slice::from_ref(&agent), &config);
        found.into_iter().find(|tool| tool.id == address).ok_or_else(|| {
            let known: Vec<_> = members.into_iter().map(|known| known.address).collect();
            let known = if known.is_empty() { format!("{} has only one.", agent.id) } else { format!("Known: {}.", known.join(", ")) };
            Failure::usage("unknown_agent", format!("`{address}` does not exist. {known}"))
        })
    }

    /// For Skills: what changes something never guesses where.
    pub fn chosen_members(&self, asked: &Agents) -> Result<Vec<DetectedTool>, Failure> {
        if asked.is_empty() {
            return self.chosen_agents(asked);
        }
        let chosen = self.agents_or_members(asked)?;
        let members = self.registry().members();
        if members.iter().any(|member| member.linked && chosen.iter().any(|tool| tool.id == member.address)) {
            return Err("member_linked".into());
        }
        Ok(chosen)
    }

    /// Runs something for an agent, or for one member alone.
    pub fn on<R>(&self, address: &str, act: impl FnOnce(&ToolRegistry, &str) -> Result<R, String>) -> Result<R, String> {
        let mut registry = self.registry();
        let (registry, agent) = registry.focus_to_change(address)?;
        act(&registry, &agent)
    }

    /// Runs something for whoever has the Skill at this place.
    pub fn on_skill<R>(&self, path: &Path, act: impl FnOnce(&ToolRegistry) -> Result<R, String>) -> Result<R, String> {
        let mut registry = self.registry();
        let registry = registry.focus_on_skill(path)?;
        act(&registry)
    }

    /// For commands that list MCP servers, plugins, hooks, configuration files and rules. Without a
    /// name this also covers members that have files of their own.
    pub fn everyone(&self, asked: &Agents) -> Result<Vec<DetectedTool>, Failure> {
        if !asked.is_empty() && !asked.all() {
            return self.agents_or_members(asked);
        }
        let agents = self.agents(asked)?;
        let own: Vec<_> = self.registry().members().into_iter().filter(|member| member.own_settings).map(|member| member.address).collect();
        let mut members = self.registry().detect_members(&agents, &self.config());
        members.retain(|member| own.contains(&member.id));
        let mut found = Vec::new();
        for agent in agents {
            let (its, others) = members.into_iter().partition(|member| split_member(&member.id).0 == agent.id);
            members = others;
            found.push(agent);
            found.extend::<Vec<_>>(its);
        }
        Ok(found)
    }

    /// For MCP servers, plugins and configuration files, which members of some agents have in common.
    pub fn with_settings(&self, tools: Vec<DetectedTool>) -> Result<Vec<DetectedTool>, Failure> {
        let members = self.registry().members();
        let shares = |tool: &&DetectedTool| members.iter().any(|member| member.address == tool.id && !member.own_settings);
        match tools.iter().find(shares) {
            Some(tool) => {
                let agent = split_member(&tool.id).0;
                Err(Failure::usage("members_share", format!("All members of {agent} share this. Use --agent {agent}.")))
            }
            None => Ok(tools),
        }
    }

    /// For changes to the same, which never guess where.
    pub fn chosen_settings(&self, asked: &Agents) -> Result<Vec<DetectedTool>, Failure> {
        if asked.is_empty() {
            return self.chosen_agents(asked);
        }
        self.with_settings(self.agents_or_members(asked)?)
    }

    /// For things that belong to a single agent or member.
    pub fn one(&self, asked: &Agents) -> Result<DetectedTool, Failure> {
        if asked.is_empty() {
            return self.one_agent(asked);
        }
        match &self.agents_or_members(asked)?[..] {
            [tool] => Ok(tool.clone()),
            _ => Err(Failure::usage("one_agent", "Choose one agent with --agent ID.")),
        }
    }

    pub fn one_with_settings(&self, asked: &Agents) -> Result<DetectedTool, Failure> {
        Ok(self.with_settings(vec![self.one(asked)?])?.remove(0))
    }

    /// For things that belong to a single agent.
    pub fn one_agent(&self, asked: &Agents) -> Result<DetectedTool, Failure> {
        match &self.chosen_agents(asked)?[..] {
            [tool] => Ok(tool.clone()),
            _ => Err(Failure::usage("one_agent", "Choose one agent with --agent ID.")),
        }
    }
}

/// Text for a file: from `file`, or from standard input when that is `-` or missing.
pub(super) fn input(file: Option<&Path>) -> Result<String, Failure> {
    let bytes = match file.filter(|file| *file != Path::new("-")) {
        Some(file) => {
            let size = std::fs::metadata(file).map_err(|_| {
                Failure::usage("unreadable", format!("{} cannot be read.", file.display()))
            })?;
            if size.len() > LONGEST_INPUT {
                return Err("too_large".into());
            }
            std::fs::read(file).map_err(|_| Failure::from("unreadable"))?
        }
        None => {
            if std::io::stdin().is_terminal() {
                return Err(Failure::usage("no_input", "Pass the text with --file PATH or on standard input."));
            }
            let mut bytes = Vec::new();
            std::io::stdin().take(LONGEST_INPUT + 1).read_to_end(&mut bytes).map_err(|_| Failure::from("unreadable"))?;
            if bytes.len() as u64 > LONGEST_INPUT {
                return Err("too_large".into());
            }
            bytes
        }
    };
    String::from_utf8(bytes).map_err(|_| "not_text".into())
}

/// A path as the user typed it, from the folder they are in.
pub(super) fn absolute(path: &str) -> PathBuf {
    let path = PathBuf::from(shellexpand::tilde(path).to_string());
    if path.is_absolute() {
        path
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    }
}
