// Purpose: Tell which app or script a hook belongs to, from its command alone.
//! Only a clear answer counts. A shared tool such as `npm` says nothing about who added the hook.

use super::hooks::{is_assignment, words, Word, RUNNERS};
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

/// Shell words and common tools that belong to no app.
const SHARED: [&str; 58] = [
    ":",
    "[",
    "[[",
    "{",
    "!",
    "if",
    "for",
    "while",
    "case",
    "test",
    "true",
    "false",
    "exit",
    "exec",
    "eval",
    "export",
    "set",
    "source",
    ".",
    "cd",
    "trap",
    "command",
    "nohup",
    "sudo",
    "time",
    "timeout",
    "echo",
    "printf",
    "cat",
    "tee",
    "touch",
    "mkdir",
    "rm",
    "cp",
    "mv",
    "date",
    "sleep",
    "grep",
    "sed",
    "awk",
    "jq",
    "find",
    "xargs",
    "curl",
    "wget",
    "git",
    "gh",
    "make",
    "cargo",
    "go",
    "npm",
    "npx",
    "pnpm",
    "yarn",
    "uv",
    "uvx",
    "osascript",
    "afplay",
];
/// Hidden folders in the home folder that are no app of their own, or belong to an agent.
const NO_APP: [&str; 31] = [
    "agents",
    "antigravity",
    "bin",
    "bun",
    "cache",
    "cargo",
    "claude",
    "codebuddy",
    "codex",
    "config",
    "copilot",
    "cursor",
    "deno",
    "gemini",
    "grok",
    "hermes",
    "kimi-code",
    "kiro",
    "local",
    "minimax",
    "npm",
    "nvm",
    "openclaw",
    "pi",
    "pyenv",
    "qoder",
    "trae",
    "trae-cn",
    "volta",
    "workbuddy",
    "zcode",
];

/// `name` is for display, `key` is the same for every hook of the same source.
pub(super) struct Origin {
    pub name: String,
    pub key: String,
}

/// `parts` is the first simple command, when quoting hides nothing in it.
pub(super) fn find(home: &Path, command: &str, parts: Option<&[Word]>) -> Option<Origin> {
    app(home, command).or_else(|| program(home, parts?, true))
}

/// The one app whose own folder the command names.
fn app(home: &Path, command: &str) -> Option<Origin> {
    static PLACES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"/Library/Application Support/([^/"'$]+)/"#,
            r#"|/Applications/([^/"'$]+)\.app/"#,
            r#"|(?:~|\$HOME|\$\{HOME[-:]*\})/\.([\w-]+)/"#
        ))
        .unwrap()
    });
    let command = command
        .replace("\\ ", " ")
        .replace(&format!("{}/.", home.display()), "~/.");
    let mut names: Vec<&str> = PLACES
        .captures_iter(&command)
        .filter_map(|found| (1..=3).find_map(|index| found.get(index)))
        .map(|found| found.as_str())
        .filter(|name| !NO_APP.contains(name))
        .collect();
    names.sort_unstable();
    names.dedup();
    match names[..] {
        [name] => Some(Origin {
            name: name.into(),
            key: format!("app:{name}"),
        }),
        _ => None,
    }
}

fn program(home: &Path, parts: &[Word], unfold: bool) -> Option<Origin> {
    let mut parts = parts.iter().skip_while(|word| is_assignment(&word.text));
    let first = &parts.next()?.text;
    let name = file_name(first)?;
    if !RUNNERS.contains(&name.as_str()) {
        let known = !SHARED.contains(&name.as_str()) && !name.contains(['$', '`', '*']);
        return known.then(|| Origin {
            name,
            key: format!("file:{first}"),
        });
    }
    let script = &parts.next()?.text;
    // `sh -c 'program …'`
    if unfold && matches!(script.as_str(), "-c" | "-lc") && name.ends_with("sh") {
        let inner = &parts.next()?.text;
        return app(home, inner).or_else(|| program(home, &words(inner)?, false));
    }
    let name = file_name(script)?;
    let is_file = !script.starts_with('-') && name.contains('.') && !name.contains(['$', '`', '*']);
    is_file.then(|| Origin {
        name,
        key: format!("file:{script}"),
    })
}

fn file_name(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_app_or_script_only_when_the_command_makes_it_clear() {
        for (command, expected) in [
            (
                "'/Users/visual/Library/Application Support/Muxy/hooks/muxy-codex-hook.sh' stop # x",
                Some("Muxy"),
            ),
            (
                r"/Users/visual/Library/Application\ Support/Muxy/a.sh",
                Some("Muxy"),
            ),
            (
                r#": form=2; if [ -f "${ORCA_ROOT-}/x.sh" ]; then /bin/sh "${HOME-}/.orca/agent-hooks/codex-hook.sh"; fi"#,
                Some("orca"),
            ),
            ("/Users/visual/.vibe/bin/hook", Some("vibe")),
            (
                "/Applications/Vibe Island.app/Contents/MacOS/hook",
                Some("Vibe Island"),
            ),
            (
                "/bin/sh -c 'rex __internal session-start 2>/dev/null'",
                Some("rex"),
            ),
            ("KEY=1 rex start", Some("rex")),
            ("~/.claude/hooks/notify.sh done", Some("notify.sh")),
            (
                "node \"$CLAUDE_PROJECT_DIR/.claude/hooks/format.js\"",
                Some("format.js"),
            ),
            ("npm run lint", None),
            ("python3 -m tool", None),
            ("bash -c 'echo hi'", None),
            ("$TOOL run", None),
            ("~/.one/a.sh && ~/.two/b.sh", Some("a.sh")),
            ("if true; then x; fi", None),
            ("", None),
        ] {
            let parts = words(command);
            let found = find(Path::new("/Users/visual"), command, parts.as_deref());
            assert_eq!(
                found.map(|origin| origin.name).as_deref(),
                expected,
                "{command}"
            );
        }
    }
}
