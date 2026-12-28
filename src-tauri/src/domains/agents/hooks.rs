// Purpose: Read the commands an agent runs by itself, and find the ones that cannot work.
//! Nothing here runs a hook. Lists get commands only after `masked` has removed anything that may
//! be a password. The entry as written is for the one hook the user opens.

use super::projects::{guarded, tidy, Project};
use super::written::{Around, Entry, Place, Set};
use super::{hook_source, Hook, LoadState, Origin, Reason, Removable};
use crate::platform::config_writeback::Snapshot;
use crate::platform::tool_adapters::is_executable_file;
use regex::{Captures, Regex};
use serde_json::Value;
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

const LONGEST: usize = 400;
const LONGEST_NAME: usize = 80;
/// Far above any real setup. A broken file must not fill the memory.
pub(super) const MOST: usize = 500;
/// How agents start the names of the variables they set for a hook.
const AGENTS: [&str; 14] = [
    "CLAUDE",
    "CODEBUDDY",
    "WORKBUDDY",
    "QODER",
    "ZCODE",
    "GROK",
    "CURSOR",
    "KIMI",
    "KIRO",
    "COPILOT",
    "MINIMAX",
    "TRAE",
    "GEMINI",
    "CODEX",
];
/// Programs that run the file named by their first argument.
pub(super) const RUNNERS: [&str; 11] = [
    "bash", "sh", "zsh", "node", "python", "python3", "bun", "deno", "ruby", "perl", "env",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// `{ event: [{ matcher, hooks: [handler] }] }`, or handlers directly in the list.
    Events,
    /// The same, below a name the user gave each set.
    Named,
    /// `[{ event | trigger, matcher, command | action }]`
    List,
}

/// Where a set of hooks comes from, shared by all of them.
pub(super) struct Source<'a> {
    pub home: &'a Path,
    pub path: &'a Path,
    pub origin: Origin,
    pub project: Option<&'a Project>,
    pub plugin: Option<(&'a str, &'a Path)>,
    /// Applies to every hook in the file, such as an untrusted project.
    pub state: (LoadState, Option<Reason>),
    /// The section with the hooks, when they may be deleted from this file.
    pub section: Option<Place>,
}

impl<'a> Source<'a> {
    pub fn new(
        home: &'a Path,
        path: &'a Path,
        origin: Origin,
        project: Option<&'a Project>,
    ) -> Self {
        Self {
            home,
            path,
            origin,
            project,
            plugin: None,
            state: (LoadState::Active, None),
            section: None,
        }
    }

    /// For a file that is the user's and this agent's own. `keys` are written with dots.
    pub fn owned(mut self, keys: &str) -> Self {
        self.section = Some(Place::section(keys));
        self
    }

    pub fn plugin(mut self, name: &'a str, root: &'a Path) -> Self {
        self.origin = Origin::Plugin;
        self.plugin = Some((name, root));
        self
    }

    pub fn gate(mut self, reason: Option<Reason>) -> Self {
        if let Some(reason) = reason {
            let state = if reason == Reason::AsksFirst {
                LoadState::Active
            } else {
                LoadState::Blocked
            };
            self.state = (state, Some(reason));
        }
        self
    }

    /// `words` is what certainly runs, when that can be told.
    fn hook(&self, event: &str, matcher: &str, command: &str, words: Option<Vec<Word>>) -> Hook {
        let mut hook = Hook {
            id: String::new(),
            events: vec![name(event)],
            matcher: masked(matcher),
            command: masked(command),
            source: None,
            family: None,
            path: self.path.to_string_lossy().to_string(),
            origin: self.origin,
            plugin: self.plugin.map(|(name, _)| name.to_string()),
            state: self.state.0,
            reason: self.state.1,
            missing: None,
            exact: {
                let mut hasher = DefaultHasher::new();
                (matcher, command).hash(&mut hasher);
                hasher.finish()
            },
            written: Vec::new(),
            removable: None,
        };
        if hook.state != LoadState::Blocked {
            if let Some((reason, path)) = words.and_then(|words| self.problem(&words)) {
                hook.state = LoadState::Blocked;
                hook.reason = Some(reason);
                hook.missing = Some(masked(&path.to_string_lossy()));
            }
        }
        hook
    }

    /// A hook the agent runs by name, kept as a folder with its own program.
    pub fn named(&self, event: &str, name: &str) -> Hook {
        let direct = Snapshot::is_direct(self.path);
        Hook {
            source: Some(masked(name)),
            removable: direct.then_some(Removable::Folder),
            ..self.hook(event, "", name, None)
        }
    }

    /// Only a file the command certainly runs counts. Anything a shell would still have to work
    /// out is left alone.
    fn problem(&self, words: &[Word]) -> Option<(Reason, PathBuf)> {
        let mut words = words.iter().skip_while(|word| is_assignment(&word.text));
        let program = words.next()?;
        let runs_a_file = Path::new(&program.text)
            .file_name()
            .is_some_and(|name| RUNNERS.contains(&name.to_string_lossy().as_ref()));
        if program.text.contains('/') {
            if let Some(found) = self.broken(program, true) {
                return Some(found);
            }
        }
        if !runs_a_file {
            return None;
        }
        let script = words.next()?;
        let looks_like_a_file = !script.text.starts_with('-') && script.text.contains('/');
        looks_like_a_file
            .then(|| self.broken(script, program.text.ends_with("env")))
            .flatten()
    }

    fn broken(&self, word: &Word, runs_directly: bool) -> Option<(Reason, PathBuf)> {
        let mut first = None;
        for path in self.candidates(word)? {
            let chosen = self
                .project
                .is_some_and(|project| path.starts_with(&project.cwd));
            if !chosen && guarded(self.home, &path) {
                return None;
            }
            let reason = match path.try_exists() {
                Ok(false) => Reason::ScriptMissing,
                Ok(true) if runs_directly && path.is_file() && !is_executable_file(&path) => {
                    Reason::ScriptNotExecutable
                }
                _ => return None,
            };
            first.get_or_insert((reason, path));
        }
        first
    }

    /// The absolute paths a word may stand for. Agents differ on whether the project is the start
    /// folder or the repository, so both are tried.
    fn candidates(&self, word: &Word) -> Option<Vec<PathBuf>> {
        static VARIABLE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\$(?:\{(\w+)\}|(\w+))").unwrap());
        let mut text = word.text.clone();
        if word.home {
            text = format!("{}{}", self.home.display(), &text[1..]);
        }
        let folders: Vec<&Path> = match self.project {
            Some(project) => project
                .git_root
                .as_deref()
                .into_iter()
                .chain([project.cwd.as_path()])
                .collect(),
            None => vec![Path::new("")],
        };
        let mut found: Vec<PathBuf> = Vec::new();
        for folder in folders {
            let path = VARIABLE.replace_all(&text, |parts: &Captures| {
                let name = parts
                    .get(1)
                    .or(parts.get(2))
                    .map_or("", |name| name.as_str());
                let agent = |end: &str| {
                    name.strip_suffix(end)
                        .is_some_and(|start| AGENTS.contains(&start))
                };
                let known = if name == "HOME" {
                    Some(self.home)
                } else if agent("_PLUGIN_ROOT") {
                    self.plugin.map(|(_, root)| root)
                } else if agent("_PROJECT_DIR") {
                    self.project.map(|_| folder)
                } else {
                    None
                };
                known.map_or(parts[0].to_string(), |path| path.display().to_string())
            });
            if path.contains(['$', '*', '?', '[', '{', '`']) || !path.starts_with('/') {
                return None;
            }
            let path = tidy(Path::new(path.as_ref()));
            if !found.contains(&path) {
                found.push(path);
            }
        }
        Some(found)
    }
}

pub(super) struct Word {
    pub text: String,
    /// Starts with an unquoted `~/`, which a quoted one is not.
    home: bool,
}

/// The first simple command, as the shell would split it. `None` when quoting hides a variable
/// or never ends.
pub(super) fn words(command: &str) -> Option<Vec<Word>> {
    let mut words: Vec<Word> = Vec::new();
    let mut open = false;
    let mut chars = command.trim().chars().peekable();
    let push = |words: &mut Vec<Word>, open: &mut bool, ch: char| {
        if !*open {
            words.push(Word {
                text: String::new(),
                home: false,
            });
            *open = true;
        }
        words.last_mut().unwrap().text.push(ch);
    };
    while let Some(ch) = chars.next() {
        match ch {
            '\'' | '"' => loop {
                match chars.next()? {
                    end if end == ch => break,
                    '$' | '\\' | '`' if ch == '\'' => return None,
                    '\\' => push(&mut words, &mut open, chars.next()?),
                    inside => push(&mut words, &mut open, inside),
                }
            },
            '\\' => push(&mut words, &mut open, chars.next()?),
            '|' | '&' | ';' | '\n' | '(' | ')' | '<' | '>' | '#' => break,
            ch if ch.is_whitespace() => open = false,
            '~' if !open && chars.peek() == Some(&'/') => {
                push(&mut words, &mut open, '~');
                words.last_mut().unwrap().home = true;
            }
            ch => push(&mut words, &mut open, ch),
        }
    }
    Some(words)
}

pub(super) fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    })
}

/// Adds every hook found in `value`, in the order the file lists them.
pub(super) fn collect(value: &Value, shape: Shape, source: &Source) -> Vec<Hook> {
    let mut found = Vec::new();
    match shape {
        Shape::Events => events(value, None, source.section.as_ref(), source, &mut found),
        Shape::Named => {
            for (name, set) in value.as_object().into_iter().flatten() {
                let before = found.len();
                let place = source.section.as_ref().map(|place| place.key(name));
                events(set, Some(&Set::new(name, set)), place.as_ref(), source, &mut found);
                if set.get("enabled") == Some(&Value::Bool(false)) {
                    found[before..].iter_mut().for_each(turn_off);
                }
            }
        }
        Shape::List => {
            for (index, entry) in value.as_array().into_iter().flatten().enumerate() {
                let event = text(entry, "event").or_else(|| text(entry, "trigger"));
                let handler = entry.get("action").unwrap_or(entry);
                if let Some(event) = event {
                    let before = found.len();
                    add(event, entry, handler, source, &mut found);
                    for hook in &mut found[before..] {
                        let place = source.section.as_ref().map(|place| place.index(index));
                        hook.written.push(Entry::listed(entry, place));
                    }
                    if entry.get("enabled") == Some(&Value::Bool(false)) {
                        found[before..].iter_mut().for_each(turn_off);
                    }
                }
            }
        }
    }
    found
}

pub(super) fn turn_off(hook: &mut Hook) {
    hook.state = LoadState::Blocked;
    hook.reason = Some(Reason::TurnedOff);
    hook.missing = None;
}

fn events(
    value: &Value,
    set: Option<&Arc<Set>>,
    place: Option<&Place>,
    source: &Source,
    found: &mut Vec<Hook>,
) {
    for (event, groups) in value.as_object().into_iter().flatten() {
        let name: Arc<str> = event.as_str().into();
        for (index, group) in groups.as_array().into_iter().flatten().enumerate() {
            if found.len() >= MOST {
                return;
            }
            let around = Around::new(set, &name, group);
            let place = place.map(|place| place.key(event).index(index));
            let mut put = |handler: &Value, own: Option<&Value>, place: Option<Place>| {
                let before = found.len();
                add(event, group, handler, source, found);
                for hook in &mut found[before..] {
                    hook.written.push(Entry::within(&around, own, place.clone()));
                }
            };
            match group.get("hooks").and_then(Value::as_array) {
                Some(handlers) => handlers.iter().enumerate().for_each(|(index, handler)| {
                    let place = place.as_ref().map(|place| place.key("hooks").index(index));
                    put(handler, Some(handler), place);
                }),
                None => put(group, None, place),
            }
        }
    }
}

fn text<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value
        .get(field)?
        .as_str()
        .filter(|text| !text.trim().is_empty())
}

fn add(event: &str, group: &Value, handler: &Value, source: &Source, found: &mut Vec<Hook>) {
    if found.len() >= MOST {
        return;
    }
    let field = |names: &[&str]| names.iter().find_map(|name| text(handler, name));
    let program = field(&["command", "bash", "exec", "run"]);
    let Some(what) = program.or_else(|| field(&["url", "prompt", "type"])) else {
        return;
    };
    let arguments: Vec<&str> = handler
        .get("args")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    // With separate arguments no shell is involved, so each one is a word as it stands.
    let words = match program {
        Some(program) if arguments.is_empty() => words(program),
        Some(program) => Some(
            std::iter::once(&program)
                .chain(&arguments)
                .map(|word| Word {
                    text: word.to_string(),
                    home: false,
                })
                .collect(),
        ),
        None => None,
    };
    let mut command = what.to_string();
    for argument in &arguments {
        command.push(' ');
        // Quoted, so a value with spaces is masked as one.
        if argument.contains(char::is_whitespace) {
            command.push_str(&format!("\"{}\"", argument.replace('"', "'")));
        } else {
            command.push_str(argument);
        }
    }

    let matcher = text(group, "matcher")
        .filter(|matcher| *matcher != "*")
        .unwrap_or("");
    let origin = program.and_then(|_| hook_source::find(source.home, &command, words.as_deref()));
    let mut hook = source.hook(event, matcher, &command, words);
    if let Some(origin) = origin {
        hook.source = Some(name(&origin.name));
        hook.family = Some(origin.key);
    }
    if handler.get("enabled") == Some(&Value::Bool(false)) {
        turn_off(&mut hook);
    }
    found.push(hook);
}

/// Joins what one app or script runs under the same conditions, and points out repeated commands.
pub(super) fn arranged(hooks: Vec<Hook>) -> Vec<Hook> {
    let mut rows: Vec<Hook> = Vec::new();
    let mut seen = HashSet::new();
    for mut hook in hooks.into_iter().take(2 * MOST) {
        let runs = hook.state != LoadState::Blocked;
        let repeated = runs && !seen.insert((hook.exact, hook.events[0].clone()));
        if repeated && hook.state == LoadState::Active && hook.reason.is_none() {
            hook.reason = Some(Reason::SameHook);
        }
        let row = rows.iter_mut().find(|row| {
            row.path == hook.path
                && row.matcher == hook.matcher
                && (row.exact == hook.exact || (row.family.is_some() && row.family == hook.family))
                && row.plugin == hook.plugin
                && row.state == hook.state
                && row.reason == hook.reason
                && row.missing == hook.missing
        });
        match row {
            Some(row) => {
                if !row.events.contains(&hook.events[0]) {
                    row.events.append(&mut hook.events);
                }
                row.written.append(&mut hook.written);
            }
            None => rows.push(hook),
        }
    }
    for row in &mut rows {
        row.id = row.fingerprint();
        row.settle_removal();
    }
    rows
}

/// A name from a settings file, safe to show and to repeat on every row.
pub(super) fn name(text: &str) -> String {
    let text = masked(text);
    match text.char_indices().nth(LONGEST_NAME) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// Removes what may be a password, a key or a private address.
pub(super) fn masked(command: &str) -> String {
    const HIDDEN: &str = "•••";
    macro_rules! pattern {
        ($text:expr) => {{
            static PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).unwrap());
            &*PATTERN
        }};
    }
    let mut line = String::new();
    // Far more than is ever shown, so a huge value costs nothing.
    for word in command.split_whitespace() {
        if line.len() > 10 * LONGEST {
            break;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.extend(word.chars().take(10 * LONGEST));
    }
    // An address may carry a key anywhere after the host, as chat webhooks do.
    let line = pattern!(r#"(?i)\b([a-z][a-z0-9+.-]*)://(?:[^\s/@"']*@)?([^\s/?#"']*)([^\s"']*)"#)
        .replace_all(&line, |parts: &Captures| {
            let rest = if parts[3].len() > 1 { "/…" } else { "" };
            if parts[1].eq_ignore_ascii_case("file") {
                parts[0].to_string()
            } else {
                format!("{}://{}{rest}", &parts[1], &parts[2])
            }
        });
    // Request options carry keys under any name, so their values never show.
    let line = pattern!(
        r#"(?i)(^|\s)(--(?:[\w-]*header|[\w-]*user|cookie|data[\w-]*|form[\w-]*|post-data|body-data|json))(\s+|=)("[^"]*"|'[^']*'|\S+)"#
    )
    .replace_all(&line, format!("${{1}}${{2}}${{3}}{HIDDEN}"));
    let line = if pattern!(r"\b(?:curl|wget|https?)\s").is_match(&line) {
        pattern!(r#"(^|\s)(-[A-Za-z]*?[HubdF])(\s*)("[^"]*"|'[^']*'|\S+)"#)
            .replace_all(&line, format!("${{1}}${{2}}${{3}}{HIDDEN}"))
    } else {
        line
    };
    let line = pattern!(r#"(?i)\b(bearer|basic)\s+[^\s"']+"#)
        .replace_all(&line, format!("${{1}} {HIDDEN}"));
    let line = pattern!(
        r#"(?i)([\w-]*(?:key|token|secret|passw|pwd|auth|credential|cookie)[\w-]*["']?)(\s*[=:]\s*|\s+)("[^"]*"|'[^']*'|[^\s;&|"']+)"#
    )
    .replace_all(&line, |parts: &Captures| {
        let spaced = parts[2].trim().is_empty();
        let variable = pattern!(r#"^"?\$(?:\w+|\{\w+\})"?$"#).is_match(&parts[3]);
        // Without a sign between them, only an option such as `--token abc` names a value.
        if variable || (spaced && !parts[1].starts_with('-')) {
            parts[0].to_string()
        } else {
            format!("{}{}{HIDDEN}", &parts[1], &parts[2])
        }
    });
    let line = pattern!(r"\b(?:sk-|gh[a-z]_|github_pat_|glpat-|xox[a-z]-|AKIA|AIza|eyJ)[\w.-]{8,}")
        .replace_all(&line, HIDDEN);
    let line = pattern!(r"[A-Za-z0-9_-]{32,}").replace_all(&line, |parts: &Captures| {
        let has = |test: fn(&char) -> bool| parts[0].chars().any(|ch| test(&ch));
        if has(char::is_ascii_digit)
            && (has(char::is_ascii_uppercase) || !parts[0].contains(['-', '_']))
        {
            HIDDEN.to_string()
        } else {
            parts[0].to_string()
        }
    });
    match line.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn commands_never_show_keys_or_private_addresses() {
        for (command, shown) in [
            ("~/.claude/hooks/done.sh", "~/.claude/hooks/done.sh"),
            ("API_KEY=abc run", "API_KEY=••• run"),
            ("API_KEY='a b' run", "API_KEY=••• run"),
            ("notify --token abc now", "notify --token ••• now"),
            ("notify --token=\"$TOKEN\"", "notify --token=\"$TOKEN\""),
            ("curl -H 'X-Any: abc' x", "curl -H ••• x"),
            ("curl -u me:pw x", "curl -u ••• x"),
            ("curl -ume:pw x", "curl -u••• x"),
            ("curl -sH'X-Any: abc' x", "curl -sH••• x"),
            (
                "curl -b 'session=abc' -d code=abc x",
                "curl -b ••• -d ••• x",
            ),
            ("curl -fsSL a.dev", "curl -fsSL a.dev"),
            (
                "post --data-raw '{\"code\": \"abc\"}'",
                "post --data-raw •••",
            ),
            ("notify --token \"${TOKEN:-abc}\"", "notify --token •••"),
            ("notify --token ${TOKEN}", "notify --token ${TOKEN}"),
            ("bash /tmp/sk-abcdefghijk/run.sh", "bash /tmp/•••/run.sh"),
            ("echo Bearer abc.def", "echo Bearer •••"),
            (
                "curl https://hooks.slack.com/services/T0/B0/abc",
                "curl https://hooks.slack.com/…",
            ),
            (
                "curl \"https://me:pw@a.dev?k=1\"",
                "curl \"https://a.dev/…\"",
            ),
            ("say sk-abcdefghijk", "say •••"),
            ("say Ab3Ab3Ab3Ab3Ab3Ab3Ab3Ab3Ab3Ab3Ab3", "say •••"),
            ("{\"password\": \"abc\"}", "{\"password\": •••}"),
            ("check the key value", "check the key value"),
        ] {
            assert_eq!(masked(command), shown);
        }
        assert_eq!(masked(&"字".repeat(900)).chars().count(), LONGEST + 1);
    }

    #[test]
    fn only_a_script_that_certainly_runs_is_checked() {
        let dir = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(home.join("app")).unwrap();
        for (name, mode) in [("run.sh", 0o755), ("app/text.sh", 0o644)] {
            fs::write(home.join(name), "").unwrap();
            fs::set_permissions(home.join(name), fs::Permissions::from_mode(mode)).unwrap();
        }
        let project = Project::open(&home.join("app")).unwrap();
        let path = home.join("settings.json");
        let source =
            Source::new(&home, &path, Origin::Personal, Some(&project)).plugin("tool", &home);
        let missing = Some(Reason::ScriptMissing);
        for (command, reason) in [
            ("~/run.sh --flag", None),
            ("$HOME/gone.sh", missing),
            ("\"${CLAUDE_PLUGIN_ROOT}/gone.sh\" || true", missing),
            ("X=1 ~/gone.sh", missing),
            ("node ~/gone.js", missing),
            ("/usr/bin/env ~/gone.sh", missing),
            (
                "$CLAUDE_PROJECT_DIR/text.sh",
                Some(Reason::ScriptNotExecutable),
            ),
            ("bash $CLAUDE_PROJECT_DIR/text.sh", None),
            // Left alone: another program, an unknown value, or a test that guards the script.
            ("gone.sh", None),
            ("./gone.sh", None),
            ("$OTHER/gone.sh", None),
            ("'$HOME/gone.sh'", None),
            ("bash -c ~/gone.sh", None),
            ("if [ -x ~/gone.sh ]; then ~/gone.sh; fi", None),
            ("[ -x ~/gone.sh ] && ~/gone.sh", None),
            ("~/Documents/gone.sh", None),
            ("/Volumes/disk/gone.sh", None),
            ("echo 'unfinished", None),
            ("bash $HOME2/gone.sh", None),
            ("bash $CUSTOM_PROJECT_DIR/gone.sh", None),
            ("bash ~/gone[12].sh", None),
            ("bash ~/Work/../Documents/gone.sh", None),
        ] {
            let hook = source.hook("Stop", "", command, words(command));
            assert_eq!(hook.reason, reason, "{command}");
        }
        let one = |handler: Value| {
            let value = serde_json::json!({ "Stop": [handler] });
            collect(&value, Shape::Events, &source)[0].reason
        };
        fs::create_dir_all(home.join("my tools")).unwrap();
        fs::write(home.join("my tools/check.py"), "").unwrap();
        let script = |name: &str| home.join("my tools").join(name).display().to_string();
        assert_eq!(
            one(serde_json::json!({ "command": "python3", "args": [script("check.py")] })),
            None
        );
        assert_eq!(
            one(serde_json::json!({ "command": "python3", "args": [script("gone.py")] })),
            missing
        );
        let request = serde_json::json!({ "Stop": [
            { "command": "curl", "args": ["-H", "X-Any: abc", "https://a.dev/b"] },
        ]});
        assert_eq!(
            collect(&request, Shape::Events, &source)[0].command,
            "curl -H ••• https://a.dev/…"
        );
        assert_eq!(
            one(serde_json::json!({ "type": "prompt", "prompt": "/review this" })),
            None
        );
    }

    #[test]
    fn every_known_shape_yields_the_same_rows() {
        let home = Path::new("/nobody");
        let path = home.join("hooks.json");
        let source = Source::new(home, &path, Origin::Personal, None);
        let read = |shape, value| {
            arranged(collect(&value, shape, &source))
                .into_iter()
                .map(|hook| {
                    (
                        hook.events.join("+"),
                        hook.matcher,
                        hook.command,
                        hook.reason,
                    )
                })
                .collect::<Vec<_>>()
        };
        let row = |events: &str, matcher: &str, reason| {
            (
                events.to_string(),
                matcher.to_string(),
                "say hi".to_string(),
                reason,
            )
        };
        let handler = serde_json::json!({ "type": "command", "command": "say hi" });
        assert_eq!(
            read(
                Shape::Events,
                serde_json::json!({
                    "PreToolUse": [{ "matcher": "Bash", "hooks": [handler] }],
                    "SessionEnd": [handler],
                    "Stop": [{ "matcher": "*", "hooks": [handler, handler] }],
                })
            ),
            [
                row("PreToolUse", "Bash", None),
                row("SessionEnd+Stop", "", None),
                row("Stop", "", Some(Reason::SameHook)),
            ]
        );
        assert_eq!(
            read(
                Shape::Named,
                serde_json::json!({ "mine": { "enabled": false, "Stop": [handler] } })
            ),
            [row("Stop", "", Some(Reason::TurnedOff))]
        );
        assert_eq!(
            read(
                Shape::List,
                serde_json::json!([
                    { "event": "Stop", "command": "say hi" },
                    { "trigger": "SessionStart", "action": handler },
                ])
            ),
            [row("Stop+SessionStart", "", None)]
        );
    }

    #[test]
    fn hooks_that_only_look_alike_after_masking_stay_apart() {
        let home = Path::new("/nobody");
        let source = Source::new(home, home, Origin::Personal, None);
        let call =
            |end: &str| serde_json::json!({ "command": format!("curl https://a.dev/{end}") });
        let value = serde_json::json!({ "Stop": [call("a"), call("b")], "Start": [call("c")] });
        let rows = arranged(collect(&value, Shape::Events, &source));
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|row| row.reason.is_none()));
        assert!(!serde_json::to_string(&rows).unwrap().contains("a.dev/a"));
        // Opening one shows it as written, without the command next to it.
        let opened = |url: &str| {
            let texts = rows.iter().filter_map(Hook::definition_text);
            texts.filter(|text| text.contains(url)).count()
        };
        assert_eq!(
            [opened("a.dev/a"), opened("a.dev/b"), opened("a.dev/c")],
            [1, 1, 1]
        );
    }

    #[test]
    fn an_opened_hook_shows_every_time_it_runs_in_the_format_of_its_file() {
        let home = Path::new("/nobody");
        let path = home.join("config.toml");
        let source = Source::new(home, &path, Origin::Personal, None);
        let handler = serde_json::json!({ "command": "notify --token abc", "timeout": 5 });
        let value = serde_json::json!({
            "Stop": [{ "matcher": null, "hooks": [handler, { "command": "other" }] }],
            "Start": [{ "matcher": "Bash|Edit", "hooks": [{ "command": "x" }] }, { "hooks": [handler] }],
        });
        let rows = arranged(collect(&value, Shape::Events, &source));
        let row = rows.iter().find(|row| row.events.len() == 2).unwrap();
        assert!(!row.command.contains("abc"));
        let opened: Value = toml::from_str(&row.definition_text().unwrap()).unwrap();
        let group = serde_json::json!([{ "hooks": [handler] }]);
        assert_eq!(
            opened,
            serde_json::json!({ "hooks": { "Stop": group, "Start": group } })
        );
    }

    #[test]
    fn an_old_list_never_opens_another_hook() {
        let home = Path::new("/nobody");
        let path = home.join("hooks.yaml");
        let source = Source::new(home, &path, Origin::Personal, None);
        let read = |shape, value| arranged(collect(&value, shape, &source));
        let call = |key: &str, limit: u32| serde_json::json!({ "command": format!("run --token {key}"), "timeout": limit });
        let all = [call("a", 1), call("b", 1), call("a", 2)].map(|call| {
            let rows = read(Shape::Events, serde_json::json!({ "Stop": [call] }));
            assert_eq!(rows[0].command, "run --token •••");
            rows[0].id.clone()
        });
        assert!(all[0] != all[1] && all[0] != all[2]);

        // Named sets keep their name and switch, in the format of the file.
        let call = call("a", 1);
        let sets = serde_json::json!({
            "off": { "enabled": false, "Stop": [call] },
            "one": { "Stop": [call] },
            "two": { "Start": [{ "hooks": [call] }] },
        });
        let rows = read(Shape::Named, sets.clone());
        let opened = |row: &Hook| {
            let text = row.definition_text().unwrap();
            assert!(text.starts_with("hooks:"));
            serde_yaml::from_str::<Value>(&text).unwrap()["hooks"].clone()
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(opened(&rows[0]), serde_json::json!({ "off": sets["off"] }));
        assert_eq!(
            opened(&rows[1]),
            serde_json::json!({ "one": sets["one"], "two": sets["two"] })
        );
    }

    #[test]
    fn a_broken_file_cannot_flood_the_page() {
        let home = Path::new("/nobody");
        let source = Source::new(home, home, Origin::Personal, None);
        let many: Vec<Value> = (0..5000)
            .map(|index| serde_json::json!({ "command": format!("run {index}") }))
            .collect();
        let value = serde_json::json!({ "x ".repeat(100_000): many });
        let rows = collect(&value, Shape::Events, &source);
        assert_eq!(rows.len(), MOST);
        assert_eq!(rows[0].events[0].chars().count(), LONGEST_NAME + 1);
        // Opening one never falls back to the whole file.
        assert!(!rows[0].definition_text().unwrap().contains("run 1"));
    }
}
