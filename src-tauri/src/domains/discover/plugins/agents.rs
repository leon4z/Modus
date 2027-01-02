//! The agents whose plugins Modus can add or remove, and how each one's own command does it.
use super::markets::{self, List};
use super::{plain, text};
use crate::platform::tool_adapters::{members::{hermes_members, split_member, Member}, Folders};
use crate::platform::{config::load_config, env::home_dir, programs};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Plugins from the ChatGPT account. They are managed there.
const CODEX_ACCOUNT: &str = "openai-curated-remote";
/// The command downloads whole repositories.
pub const LONGEST_RUN: Duration = Duration::from_secs(300);
/// Homebrew downloads hundreds of megabytes, and may update itself first.
pub const LONGEST_SETUP: Duration = Duration::from_secs(1800);
pub const LONGEST_QUESTION: Duration = Duration::from_secs(15);
const MOST_OUTPUT: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    ZCode,
    Kiro,
    Grok,
    Antigravity,
    MiniMax,
    Copilot,
    CodeBuddy,
    Qoder,
    QoderCn,
    OpenClaw,
    Hermes,
    Pi,
    DeepSeek,
}

/// A program, what goes before every argument, and what it needs in its environment.
#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    path: PathBuf,
    /// How the user would call it.
    name: String,
    before: Vec<String>,
    variable: Option<(&'static str, &'static str)>,
}

pub struct Dir {
    pub path: PathBuf,
    pub variable: Option<&'static str>,
}

impl Agent {
    const ALL: [Self; 15] = [
        Self::Claude,
        Self::Codex,
        Self::ZCode,
        Self::Kiro,
        Self::Grok,
        Self::Antigravity,
        Self::MiniMax,
        Self::Copilot,
        Self::CodeBuddy,
        Self::Qoder,
        Self::QoderCn,
        Self::OpenClaw,
        Self::Hermes,
        Self::Pi,
        Self::DeepSeek,
    ];

    pub fn parse(id: &str) -> Result<Self, String> {
        let mut all = Self::ALL.into_iter();
        all.find(|agent| agent.id() == id)
            .ok_or_else(|| "not_found".into())
    }

    /// The agent, and the member when the address names one that has plugins of its own.
    pub fn with_member(address: &str) -> Result<(Self, Option<Member>), String> {
        let (id, member) = split_member(address);
        let agent = Self::parse(id)?;
        let Some(member) = member else {
            return Ok((agent, None));
        };
        if agent != Self::Hermes {
            return Err("members_share".into());
        }
        let all = hermes_members(&agent.dir()?.path);
        let found = all.iter().find(|known| known.id == member).ok_or("member_gone")?;
        if found.is_agent {
            return Ok((agent, None));
        }
        if found.borrows_settings(&all) {
            return Err("member_settings_linked".into());
        }
        Ok((agent, Some(found.clone())))
    }

    pub fn id(self) -> &'static str {
        self.facts().0
    }

    /// The id in Modus, the agent's folder, and the name of its command.
    fn facts(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Claude => ("claude-code", ".claude", "claude"),
            Self::Codex => ("codex", ".codex", "codex"),
            Self::ZCode => ("zcode", ".zcode", "zcode"),
            Self::Kiro => ("kiro", ".kiro", "kiro-cli"),
            // Cursor became Grok Build. Modus kept the id.
            Self::Grok => ("cursor", ".grok", "grok"),
            Self::Antigravity => ("antigravity-2", ".gemini", "agy"),
            Self::MiniMax => ("minimax-code", ".minimax", "mcode"),
            Self::Copilot => ("github-copilot", ".copilot", "copilot"),
            Self::CodeBuddy => ("codebuddy", ".codebuddy", "codebuddy"),
            Self::Qoder => ("qoder", ".qoder", "qodercli"),
            Self::QoderCn => ("qoder-cn", ".qoder-cn", "qoderclicn"),
            Self::OpenClaw => ("openclaw", ".openclaw", "openclaw"),
            Self::Hermes => ("hermes-agent", ".hermes", "hermes"),
            Self::Pi => ("pi-agent", ".pi/agent", "pi"),
            Self::DeepSeek => ("deepseek-harness", ".dsh", "dsh"),
        }
    }

    /// The agent's folder, and the variable to set when Settings moved it. While the chosen
    /// folder is gone there is nothing to change, and the agent would create it again.
    pub fn dir(self) -> Result<Dir, String> {
        let (id, folder, _) = self.facts();
        let home = home_dir();
        let default = home.join(folder);
        let path = Folders::saved(&home, &load_config(), id)
            .usable(&default)
            .ok_or("unknown_state")?;
        let variable = match self {
            _ if path == default => None,
            Self::Claude => Some("CLAUDE_CONFIG_DIR"),
            Self::Codex => Some("CODEX_HOME"),
            // The command would change the folder that Modus does not show.
            _ => return Err("moved".into()),
        };
        Ok(Dir { path, variable })
    }

    pub fn program(self) -> Option<Program> {
        let name = self.facts().2;
        let plainly = |path: PathBuf| Program {
            path,
            name: name.into(),
            before: Vec::new(),
            variable: None,
        };
        let known = |path: PathBuf| path.is_file().then(|| plainly(path));
        programs::find(name).map(plainly).or_else(|| match self {
            // The apps bring their own copy for people without the command line.
            Self::Codex => known("/Applications/Codex.app/Contents/Resources/codex".into()),
            Self::MiniMax => known(home_dir().join(".minimax-code/bin/mcode")),
            Self::DeepSeek => ["/Applications".into(), home_dir().join("Applications")]
                .iter()
                .find_map(|folder| known(folder.join("DeepSeek Harness.app/Contents/Resources/runtime/cli/bin/dsh"))),
            Self::ZCode => ["/Applications".into(), home_dir().join("Applications")]
                .iter()
                .find_map(|folder| zcode_app(&folder.join("ZCode.app/Contents"))),
            _ => None,
        })
    }

    /// The Homebrew package of the command line, for agents whose app shares its plugins with it.
    /// The app of Grok Build does not read them, so a download would be of no use there.
    fn package(self) -> Option<&'static str> {
        (self == Self::Kiro).then_some("kiro-cli")
    }

    /// How Homebrew installs the command line.
    pub fn setup(self) -> Option<Vec<String>> {
        let package = self.package()?;
        Some(["install", "--cask", package].map(String::from).into())
    }

    /// The lists shown for the agent.
    pub fn lists(self) -> &'static [List] {
        match self {
            Self::Claude | Self::Grok => &[List::Claude],
            Self::Codex => &[List::Codex],
            Self::ZCode => &[List::ZCode],
            Self::Kiro => &[List::Kiro],
            Self::Antigravity => &[List::Antigravity, List::AntigravityPartners],
            Self::MiniMax => &[List::MiniMax],
            Self::Copilot => &[List::Copilot],
            // Their commands know no list on their own.
            Self::CodeBuddy | Self::Qoder | Self::QoderCn => &[],
            // Their plugins are programs that run inside the agent. Modus only removes them.
            Self::OpenClaw | Self::Hermes | Self::Pi | Self::DeepSeek => &[],
        }
    }

    /// Every agent whose command takes plugins from the list.
    pub fn taking(list: List) -> Vec<Self> {
        let mut found: Vec<Self> = Self::ALL.into_iter().collect();
        found.retain(|agent| {
            agent.lists().contains(&list) || (*agent == Self::ZCode && list == List::Claude)
        });
        found
    }

    /// The agent does not say which list a plugin came from, so another one can have the name.
    pub fn by_name(self) -> bool {
        matches!(self, Self::Grok | Self::Antigravity | Self::Kiro)
    }

    /// What tells plugins of the agent apart.
    fn key(self, id: &str) -> &str {
        match self.by_name() {
            true => id.split('@').next().unwrap_or(id),
            false => id,
        }
    }

    pub fn arguments(self, dir: &Path, member: Option<&Member>, id: &str, row: Option<&Value>) -> Result<Vec<String>, String> {
        let name = self.key(id);
        let source;
        let words: Vec<&str> = match (self, row) {
            (Self::Claude, Some(_)) => {
                let file = dir.join("plugins/known_marketplaces.json");
                let known = super::json(&file);
                if known.is_some_and(|known| known.get(markets::CLAUDE).is_some()) {
                    vec!["plugin", "install", id]
                } else {
                    let name = id.split('@').next().unwrap_or(id);
                    vec!["plugin", "install", name, "--marketplace", markets::CLAUDE_REPO]
                }
            }
            // What the plugin saved stays, so removing can be undone.
            (Self::Claude, None) => vec!["plugin", "uninstall", id, "--keep-data"],
            (Self::Codex | Self::MiniMax, Some(_)) => vec!["plugin", "add", id],
            (Self::Codex | Self::MiniMax, None) => vec!["plugin", "remove", id],
            (Self::ZCode, Some(_)) => vec!["plugins", "install", id],
            // Modus has asked already, and nobody could answer the command.
            (Self::ZCode, None) => vec!["plugins", "uninstall", id, "--force"],
            (Self::Kiro, Some(_)) => vec!["powers", "install", name],
            (Self::Kiro, None) => vec!["powers", "uninstall", name],
            (Self::Grok, Some(row)) => {
                let (link, folder) = super::content::on_github(row).ok_or("unknown_source")?;
                let inside = |path: &str| path.split('/').all(|part| part != ".." && worded(part));
                let safe = plain(&link.owner) && plain(&link.repo) && inside(&link.rest[0]);
                if !safe || !(folder.is_empty() || inside(&folder)) {
                    return Err("unknown_source".into());
                }
                let version = Some(link.rest[0].as_str()).filter(|version| *version != "HEAD");
                let version = version.map(|version| format!("@{version}"));
                let folder = Some(folder).filter(|folder| !folder.is_empty());
                let folder = folder.map(|folder| format!("#{folder}"));
                source = format!(
                    "{}/{}{}{}",
                    link.owner,
                    link.repo,
                    version.unwrap_or_default(),
                    folder.unwrap_or_default()
                );
                vec!["plugin", "install", &source, "--trust"]
            }
            (Self::Grok, None) => vec!["plugin", "uninstall", name, "--confirm", "--keep-data"],
            (Self::Antigravity, Some(_)) => vec!["plugin", "install", id],
            (Self::Antigravity, None) => vec!["plugin", "uninstall", name],
            (Self::Copilot, Some(_)) => vec!["plugin", "install", id],
            (Self::Copilot, None) => vec!["plugin", "uninstall", id],
            (Self::CodeBuddy, None) => vec!["plugin", "uninstall", id, "--keep-data"],
            (Self::Qoder | Self::QoderCn, None) => {
                vec!["plugins", "uninstall", id, "--keep-data"]
            }
            // Without a terminal it does not ask, and does nothing.
            (Self::OpenClaw, None) => vec!["plugins", "uninstall", id, "--force"],
            // Without a name the command changes the profile that was used last.
            (Self::Hermes, None) => vec!["-p", member.map_or("default", |member| &member.id), "plugins", "remove", id],
            (Self::Pi, None) => vec!["remove", id],
            (Self::DeepSeek, None) => {
                let (profile, package) = id.split_once('/').ok_or("not_found")?;
                vec!["plugin", "--profile", profile, "remove", package]
            }
            (
                Self::CodeBuddy | Self::Qoder | Self::QoderCn | Self::OpenClaw | Self::Hermes | Self::Pi | Self::DeepSeek,
                Some(_),
            ) => return Err("not_found".into()),
        };
        Ok(words.into_iter().map(String::from).collect())
    }

    /// The plugins the agent or the member has for all projects.
    pub fn installed(self, member: Option<&Member>) -> Result<Installed, String> {
        let dir = self.dir()?;
        let ids = match self {
            Self::Claude => return claude(&dir.path),
            Self::Codex => return codex(&dir.path),
            // Its records are in a database of its own.
            Self::MiniMax => {
                let program = self.program().ok_or("no_program")?;
                let args = ["plugin", "list", "--json"].map(String::from);
                let answer = run(&program, &args, Some(&dir), LONGEST_QUESTION)?;
                let answer: Value =
                    serde_json::from_str(&answer.stdout).map_err(|_| "unknown_state")?;
                let found = answer.get("installed").and_then(Value::as_array);
                let found = found.ok_or("unknown_state")?;
                found.iter().map(|row| text(row, "pluginId").to_string()).collect()
            }
            _ => {
                let default = home_dir().join(self.facts().1);
                let member = member.map(|member| (default.as_path(), member.root.as_path()));
                crate::domains::agents::installed_plugins(self.id(), member)?
            }
        };
        let known = ids.into_iter().map(|id| (id, State::Yes)).collect();
        Ok(Installed { agent: self, known })
    }
}

/// It gives up instead of asking for a password.
pub fn homebrew() -> Option<Program> {
    programs::find("brew").map(|path| Program {
        path,
        name: "brew".into(),
        before: Vec::new(),
        variable: Some(("NONINTERACTIVE", "1")),
    })
}

/// The app runs its own command line without Node.js on this Mac.
fn zcode_app(contents: &Path) -> Option<Program> {
    let path = contents.join("MacOS/ZCode");
    let script = contents.join("Resources/glm/zcode.cjs");
    let script = script.is_file().then(|| script.to_string_lossy().to_string())?;
    path.is_file().then(|| Program {
        name: path.to_string_lossy().to_string(),
        path,
        before: vec![script],
        variable: Some(("ELECTRON_RUN_AS_NODE", "1")),
    })
}

/// Without the signs that mean something in a source.
fn worded(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// Whether the id of an installed plugin can go into a command.
pub fn well_formed(agent: Agent, id: &str) -> bool {
    match agent {
        // A package, an address or a path. An address may carry a key, which would be on screen.
        Agent::Pi => {
            let address = id.split_once("://").map_or("", |(_, rest)| rest);
            let host = address.split('/').next().unwrap_or_default();
            return !id.is_empty()
                && !id.starts_with('-')
                && !id.chars().any(char::is_control)
                && !(id.contains("://") && (host.contains('@') || id.contains(['?', '#'])));
        }
        Agent::DeepSeek => {
            let Some((profile, package)) = id.split_once('/') else {
                return false;
            };
            let package = package.strip_prefix('@').unwrap_or(package);
            return plain(profile) && package.split('/').count() <= 2 && package.split('/').all(plain);
        }
        _ => {}
    }
    let (name, market) = id.split_once('@').unwrap_or((id, "m"));
    plain(name) && plain(market)
}

fn quoted(word: &str) -> String {
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"-_./@#=+:".contains(&b);
    if !word.is_empty() && !word.starts_with('#') && word.bytes().all(safe) {
        return word.into();
    }
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// The command as the user would type it.
pub fn line(program: Option<&Program>, agent: Agent, dir: &Dir, args: &[String]) -> String {
    let mut words = Vec::new();
    if let Some(variable) = dir.variable {
        words.push(format!("{variable}={}", quoted(&dir.path.to_string_lossy())));
    }
    if let Some((name, value)) = program.and_then(|program| program.variable) {
        words.push(format!("{name}={value}"));
    }
    words.push(quoted(program.map_or(agent.facts().2, |program| &program.name)));
    let before = program.into_iter().flat_map(|program| &program.before);
    words.extend(before.chain(args).map(|word| quoted(word)));
    words.join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    No,
    Yes,
    /// Comes with the ChatGPT account.
    Account,
}

pub struct Installed {
    agent: Agent,
    known: BTreeMap<String, State>,
}

impl Installed {
    pub fn state(&self, id: &str) -> State {
        if let Some(state) = self.known.get(self.agent.key(id)) {
            return *state;
        }
        let account = format!("{}@{CODEX_ACCOUNT}", id.split('@').next().unwrap_or(id));
        self.known.get(&account).copied().unwrap_or(State::No)
    }
}

/// `None` when there is no such file. One that cannot be read must not look like an empty one.
fn record(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("unknown_state".into()),
    }
}

fn claude(dir: &Path) -> Result<Installed, String> {
    let file = record(&dir.join("plugins/installed_plugins.json"))?
        .map(|text| serde_json::from_str::<Value>(&text))
        .transpose()
        .map_err(|_| "unknown_state")?;
    let all = file
        .as_ref()
        .and_then(|file| file.get("plugins")?.as_object());
    let own = all.into_iter().flatten().filter(|(_, installs)| {
        let mut installs = installs.as_array().into_iter().flatten();
        installs.any(|install| text(install, "scope") == "user")
    });
    let known = own.map(|(id, _)| (id.clone(), State::Yes)).collect();
    Ok(Installed {
        agent: Agent::Claude,
        known,
    })
}

fn codex(dir: &Path) -> Result<Installed, String> {
    let config = record(&dir.join("config.toml"))?
        .map(|text| text.parse::<toml::Table>())
        .transpose()
        .map_err(|_| "unknown_state")?;
    let all = config
        .as_ref()
        .and_then(|file| file.get("plugins")?.as_table());
    let own = all.into_iter().flatten();
    let mut known: BTreeMap<_, _> = own.map(|(id, _)| (id.clone(), State::Yes)).collect();
    // Only its presence matters. The file holds credentials and is never read.
    if dir.join("auth.json").is_file() {
        let folder = dir.join("plugins/cache").join(CODEX_ACCOUNT);
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
        known.extend(names.map(|name| (format!("{name}@{CODEX_ACCOUNT}"), State::Account)));
    }
    Ok(Installed {
        agent: Agent::Codex,
        known,
    })
}

pub struct Answer {
    pub ok: bool,
    pub stdout: String,
    /// Both streams, for the user to read.
    pub all: String,
}

pub fn run(
    program: &Program,
    args: &[String],
    dir: Option<&Dir>,
    limit: Duration,
) -> Result<Answer, String> {
    let mut child = Command::new(&program.path)
        .args(&program.before)
        .args(args)
        .env("PATH", programs::search_path())
        // Nobody could answer a question about a password.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("SUDO_ASKPASS")
        .env("NO_COLOR", "1")
        // Modus reads the folder chosen in Settings, whatever it was started with.
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CODEX_HOME")
        .env_remove("DSH_HOME")
        .env_remove("HERMES_HOME")
        .env_remove("OPENCLAW_HOME")
        .env_remove("OPENCLAW_STATE_DIR")
        .env_remove("OPENCLAW_CONFIG_PATH")
        .env_remove("PI_CODING_AGENT_DIR")
        .envs(dir.and_then(|dir| Some((dir.variable?, &dir.path))))
        .envs(program.variable)
        .current_dir(home_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "no_program")?;
    fn reader(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let _ = pipe.read_to_end(&mut data);
            String::from_utf8_lossy(&data).to_string()
        })
    }
    let stdout = reader(child.stdout.take().ok_or("unreadable")?);
    let stderr = reader(child.stderr.take().ok_or("unreadable")?);
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|_| "unreadable")? {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err("too_slow".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // Something the command left running can keep the pipes open.
    let ended = Instant::now();
    let text = |reader: std::thread::JoinHandle<String>| {
        while !reader.is_finished() && ended.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let done = reader.is_finished();
        done.then(|| reader.join().unwrap_or_default())
            .unwrap_or_default()
    };
    let (stdout, stderr) = (text(stdout), text(stderr));
    let all = readable(&format!("{}\n{}", stdout.trim(), stderr.trim()));
    Ok(Answer {
        ok: status.success(),
        stdout,
        all,
    })
}
/// Without colours and cursor moves, and not longer than a screen or two.
fn readable(text: &str) -> String {
    let mut plain = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                chars.by_ref().find(|c| ('@'..='~').contains(c));
            }
        } else if c == '\n' || c == '\t' || !c.is_control() {
            plain.push(c);
        }
    }
    let plain = plain.trim();
    let start = plain.chars().count().saturating_sub(MOST_OUTPUT);
    plain.chars().skip(start).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_command_names_one_plugin() {
        let dir = Path::new("/none");
        let row = json!({ "name": "a", "source": { "source": "git-subdir",
            "url": "https://github.com/o/r.git", "path": "plugins/a", "sha": "abc" } });
        let line = |agent: Agent, id: &str, add: bool| {
            agent.arguments(dir, None, id, add.then_some(&row)).unwrap().join(" ")
        };
        assert_eq!(line(Agent::Grok, "a@m", true), "plugin install o/r@abc#plugins/a --trust");
        assert_eq!(line(Agent::Grok, "a@m", false), "plugin uninstall a --confirm --keep-data");
        assert_eq!(line(Agent::ZCode, "a@m", false), "plugins uninstall a@m --force");
        assert_eq!(line(Agent::Kiro, "a", true), "powers install a");
        assert_eq!(line(Agent::Antigravity, "a@m", true), "plugin install a@m");
        assert_eq!(line(Agent::Antigravity, "a@m", false), "plugin uninstall a");
        for (url, path) in [("https://github.com/--x/r", "a"), ("https://github.com/o/r", "a#b"), ("https://github.com/o/r", "a/../b")] {
            let row = json!({ "name": "a", "source": { "source": "git-subdir", "url": url, "path": path } });
            assert_eq!(Agent::Grok.arguments(dir, None, "a@m", Some(&row)).unwrap_err(), "unknown_source");
        }
        assert!(Agent::Qoder.arguments(dir, None, "a@m", Some(&row)).is_err());
        let fine = |agent: Agent, id: &str| well_formed(agent, id);
        assert!(fine(Agent::Claude, "a@m") && fine(Agent::Claude, "a"));
        assert!(["--all", "a@--m", "a b", "a@m@n", ""].iter().all(|id| !fine(Agent::Claude, id)));
        for id in ["npm:@me/a@1.0", "git:github.com/a/b", "https://github.com/a/b", "/my tools/a"] {
            assert!(fine(Agent::Pi, id), "{id}");
        }
        for id in ["-l", "", "https://me:key@host/a", "https://host/a?key=1", "a\nb"] {
            assert!(!fine(Agent::Pi, id), "{id}");
        }
        assert!(fine(Agent::DeepSeek, "tui/@me/a") && fine(Agent::DeepSeek, "tui/a"));
        assert!(["tui", "--x/a", "tui/--all", "tui/@me/a/b"].iter().all(|id| !fine(Agent::DeepSeek, id)));
        assert_eq!(line(Agent::OpenClaw, "a", false), "plugins uninstall a --force");
        assert_eq!(line(Agent::Hermes, "a", false), "-p default plugins remove a");
        assert_eq!(line(Agent::Pi, "npm:a", false), "remove npm:a");
        assert_eq!(line(Agent::DeepSeek, "tui/@me/a", false), "plugin --profile tui remove @me/a");
    }

    #[test]
    fn the_shown_command_can_be_pasted() {
        let program = Program {
            path: "/A b/ZCode".into(),
            name: "/A b/ZCode".into(),
            before: vec!["/z.cjs".into()],
            variable: Some(("ELECTRON_RUN_AS_NODE", "1")),
        };
        let dir = Dir { path: "/x".into(), variable: None };
        let args = ["plugins".to_string(), "a@m".to_string()];
        assert_eq!(
            line(Some(&program), Agent::ZCode, &dir, &args),
            "ELECTRON_RUN_AS_NODE=1 '/A b/ZCode' /z.cjs plugins a@m"
        );
        let moved = Dir { path: "/m n".into(), variable: Some("CLAUDE_CONFIG_DIR") };
        assert_eq!(line(None, Agent::Claude, &moved, &args), "CLAUDE_CONFIG_DIR='/m n' claude plugins a@m");
    }

    #[test]
    fn installed_plugins_are_told_apart() {
        let home = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = home.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            ".claude/plugins/installed_plugins.json",
            r#"{"plugins":{"a@m":[{"scope":"user"}],"b@m":[{"scope":"project"}],"c@n":[{"scope":"user"}]}}"#,
        );
        let installed = claude(&home.path().join(".claude")).unwrap();
        assert_eq!(
            ["a@m", "b@m", "c@m"].map(|id| installed.state(id)),
            [State::Yes, State::No, State::No]
        );
        write(".codex/config.toml", "[plugins.\"a@m\"]\nenabled = true\n");
        write(".codex/plugins/cache/openai-curated-remote/b/1/x", "");
        let state = || {
            let found = codex(&home.path().join(".codex"));
            found.unwrap().state("b@m")
        };
        assert_eq!(state(), State::No);
        write(".codex/auth.json", "");
        assert_eq!(state(), State::Account);
        let installed = codex(&home.path().join(".codex")).unwrap();
        assert_eq!(installed.state("a@m"), State::Yes);
        // Neither installed nor removed can be claimed from a file that makes no sense.
        write(".codex/config.toml", "[plugins");
        write(".claude/plugins/installed_plugins.json", "{");
        let answers = [claude(&home.path().join(".claude")), codex(&home.path().join(".codex"))];
        for answer in answers {
            assert_eq!(answer.err().unwrap(), "unknown_state");
        }
    }

    #[test]
    fn a_command_has_an_end_and_readable_output() {
        let sh = &Program {
            path: "/bin/sh".into(),
            name: "sh".into(),
            before: Vec::new(),
            variable: None,
        };
        let args = |text: &str| ["-c".to_string(), text.to_string()];
        let answer = run(
            sh,
            &args("printf '\\033[31mno\\033[0m'; exit 3"),
            None,
            LONGEST_QUESTION,
        )
        .unwrap();
        assert_eq!((answer.ok, answer.all.as_str()), (false, "no"));
        let limit = Duration::from_millis(200);
        assert_eq!(run(sh, &args("sleep 5"), None, limit).err().unwrap(), "too_slow");
    }
}
