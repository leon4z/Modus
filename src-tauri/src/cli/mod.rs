// Purpose: The `modus` command line. It reads and changes the same things as the app, through the same domains.

mod agents;
mod context;
mod files;
mod mask;
mod mcp;
mod plan;
mod plugins;
mod reply;
mod rules;
mod skills;

use crate::app::startup;
use crate::platform::env;
use crate::domains::command_line;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use context::Context;
use plan::Consent;
use reply::{Failure, Reply};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;

const GUIDE: &str = include_str!("guide.md");

/// The names the links to the app have. The app itself is `Modus`, and macOS usually ignores case in file names.
const NAMES: [&str; 2] = ["modus", "modus-preview"];

/// What to run on the command line, or nothing when the app should open.
pub fn arguments(args: impl Iterator<Item = OsString>) -> Option<Vec<OsString>> {
    let mut args = args;
    let program = args.next()?;
    let name = Path::new(&program).file_name()?.to_str()?;
    if NAMES.contains(&name) {
        return Some(args.collect());
    }
    (args.next()? == "cli").then(|| args.collect())
}

#[derive(Parser)]
#[command(
    name = "modus",
    version = env!("CARGO_PKG_VERSION"),
    about = "Manage rules, Skills, MCP servers and plugins of your AI coding agents",
    after_help = "Every change is shown first and happens only with the code from that preview: --confirm CODE.\nStart with `modus guide`."
)]
struct Cli {
    /// Print JSON
    #[arg(long, global = true)]
    json: bool,
    /// The code from the preview of this same command
    #[arg(long, global = true, value_name = "CODE")]
    confirm: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// How to use this command line, written for agents
    Guide,
    /// Show the version, the settings folder and the agents found on this Mac
    Status,
    /// List everything that needs attention
    Check,
    /// List the project folders agents have worked in
    Projects,
    /// Agents on this Mac and what they load
    #[command(subcommand)]
    Agent(agents::Command),
    /// The global rule and the rule files of agents
    #[command(subcommand)]
    Rule(rules::Command),
    /// Skills on this Mac and on GitHub
    #[command(subcommand)]
    Skill(skills::Command),
    /// MCP servers
    #[command(subcommand)]
    Mcp(mcp::Command),
    /// Plugins
    #[command(subcommand)]
    Plugin(plugins::Command),
    /// Commands agents run on their own
    #[command(subcommand)]
    Hook(files::HookCommand),
    /// Configuration files of agents
    #[command(subcommand)]
    Config(files::ConfigCommand),
}

pub fn run(args: Vec<OsString>) -> ExitCode {
    // Rust ignores this signal, so `modus status | head` would end in a panic.
    #[cfg(unix)]
    // SAFETY: Nothing else runs yet, and the default action only ends this program.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let name = command_line::name();
    // The Preview edition has a version of its own, which only its package knows.
    let version = startup::edition().map_or_else(|_| env!("CARGO_PKG_VERSION").into(), |edition| edition.version);
    let command = Cli::command().name(name).bin_name(name).version(&*version.leak());
    let parsed = command.try_get_matches_from(std::iter::once(name.into()).chain(args));
    let cli = match parsed.and_then(|found| Cli::from_arg_matches(&found)) {
        Ok(cli) => cli,
        Err(error) => {
            let text = reply::hint(&error.render().to_string());
            if error.use_stderr() { eprint!("{text}") } else { print!("{text}") }
            return ExitCode::from(if error.use_stderr() { reply::USAGE } else { 0 });
        }
    };
    let json = cli.json;
    match answer(cli) {
        Ok(reply) => {
            println!("{}", if json { pretty(&reply.json) } else { reply.text });
            ExitCode::from(reply.exit)
        }
        Err(mut failure) => {
            failure.message = reply::hint(&failure.message);
            if json {
                println!("{}", pretty(&failure.json()));
            } else {
                eprintln!("{name}: {}", failure.message);
            }
            ExitCode::from(failure.exit)
        }
    }
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

fn answer(cli: Cli) -> Result<Reply, Failure> {
    if matches!(cli.command, Command::Guide) {
        let guide = reply::hint(GUIDE.trim_end());
        return Ok(Reply::new(json!({ "guide": guide }), guide));
    }
    let edition = startup::edition()?;
    let registry = startup::open_registry(edition.policy);
    let context = Context {
        registry: Mutex::new(registry),
        version: edition.version,
        consent: Consent::new(cli.confirm, cli.json),
    };
    match cli.command {
        Command::Guide => unreachable!("answered above"),
        Command::Status => Ok(status(&context)),
        Command::Check => agents::check(&context),
        Command::Projects => Ok(agents::projects()),
        Command::Agent(command) => agents::run(&context, command),
        Command::Rule(command) => rules::run(&context, command),
        Command::Skill(command) => skills::run(&context, command),
        Command::Mcp(command) => mcp::run(&context, command),
        Command::Plugin(command) => plugins::run(&context, command),
        Command::Hook(command) => files::hook(&context, command),
        Command::Config(command) => files::config(&context, command),
    }
}

fn status(context: &Context) -> Reply {
    let agents = agents::listed(context);
    let (edition, folder) = (env::runtime_shape().id(), env::data_dir().to_string_lossy().into_owned());
    let rows = agents::rows(&agents, false);
    let text = format!("Modus {} ({edition})\nSettings: {folder}\n\n{rows}", context.version);
    Reply::new(json!({ "version": context.version, "edition": edition, "data_folder": folder, "agents": agents }), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened_as(words: &[&str]) -> Option<Vec<OsString>> {
        arguments(words.iter().map(OsString::from))
    }

    #[test]
    fn only_the_link_or_cli_opens_the_command_line() {
        assert_eq!(opened_as(&["/opt/homebrew/bin/modus", "status"]).unwrap(), ["status"]);
        assert_eq!(opened_as(&["modus-preview"]).unwrap().len(), 0);
        assert_eq!(opened_as(&["/A/Modus.app/Contents/MacOS/Modus", "cli", "status"]).unwrap(), ["status"]);
        assert!(opened_as(&["/A/Modus.app/Contents/MacOS/Modus"]).is_none());
        assert!(opened_as(&["/A/Modus.app/Contents/MacOS/Modus", "-psn_0_1"]).is_none());
    }

    #[test]
    fn the_commands_are_well_formed() {
        Cli::command().debug_assert();
    }
}
