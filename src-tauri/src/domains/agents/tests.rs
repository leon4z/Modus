// Purpose: Pin each agent's loading rules against small folder trees.

use super::general::{self, Personal, Scene};
use super::places::Places;
use super::projects::{recorded, Project};
use super::{
    claude_code, codex, editing, profiles, removal, AgentContext, ContextItem, Hook, LoadState,
    Origin, Reason, Removable, UnknownReason,
};
use crate::adapters::{claude_code::ClaudeCodeAdapter, codex::CodexAdapter, ToolRegistry};
use crate::platform::config::{default_config, ToolCapabilityOverrides};
use crate::platform::tool_adapters::ToolAdapter;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

struct Home {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap().join("home");
        fs::create_dir_all(&root).unwrap();
        Self { _dir: dir, root }
    }

    fn write(&self, path: &str, text: &str) -> &Self {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        self
    }

    fn skill(&self, dir: &str) -> &Self {
        let name = Path::new(dir).file_name().unwrap().to_string_lossy();
        let text = format!("---\nname: {name}\ndescription: Does {name}\n---\nBody\n");
        self.write(&format!("{dir}/SKILL.md"), &text)
    }

    fn link(&self, target: &str, path: &str) -> &Self {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        symlink(self.root.join(target), path).unwrap();
        self
    }

    fn repository(&self, path: &str) -> &Self {
        fs::create_dir_all(self.root.join(path).join(".git")).unwrap();
        self
    }

    fn project(&self, path: Option<&str>) -> Option<Project> {
        path.map(|path| Project::open(&self.root.join(path)).unwrap())
    }

    fn claude(&self, project: Option<&str>) -> AgentContext {
        let shared = self.root.join(".agents/skills");
        claude_code::inspect(
            &self.root,
            &shared,
            self.project(project).as_ref(),
            &Places::default(),
        )
    }

    fn codex(&self, project: Option<&str>) -> AgentContext {
        let shared = self.root.join(".agents/skills");
        codex::inspect(
            &self.root,
            &shared,
            self.project(project).as_ref(),
            &Places::default(),
        )
    }

    /// Any other agent, as it looks with nothing in the tool registry.
    fn agent(&self, id: &str, project: Option<&str>) -> AgentContext {
        self.agent_with(id, project, Personal::default())
    }

    fn agent_with(&self, id: &str, project: Option<&str>, personal: Personal) -> AgentContext {
        let project = self.project(project);
        let profile = profiles::profile(id).unwrap();
        let places = Places::default();
        let scene = Scene::new(&self.root, profile, project.as_ref(), &places);
        general::inspect(&scene, &self.root.join(".agents/skills"), personal)
    }

    /// `path` relative to the home folder, state and reason of every item.
    fn seen<'a>(&self, items: &'a [ContextItem]) -> Vec<(&'a str, LoadState, Option<Reason>)> {
        let prefix = format!("{}/", self.root.display());
        items
            .iter()
            .map(|item| {
                let path = item.path.strip_prefix(&prefix).unwrap_or(&item.path);
                (path, item.state, item.reason)
            })
            .collect()
    }
}

const ON: (LoadState, Option<Reason>) = (LoadState::Active, None);

fn names(items: &[ContextItem]) -> Vec<(&str, LoadState, Option<Reason>)> {
    items
        .iter()
        .map(|item| (item.name.as_str(), item.state, item.reason))
        .collect()
}

fn off(reason: Reason) -> (LoadState, Option<Reason>) {
    (LoadState::Blocked, Some(reason))
}

fn is(
    name: &str,
    (state, reason): (LoadState, Option<Reason>),
) -> (&str, LoadState, Option<Reason>) {
    (name, state, reason)
}

fn plugins(context: &AgentContext) -> Vec<(&str, bool, usize)> {
    let plugins = context.plugins.as_ref().unwrap();
    plugins
        .iter()
        .map(|plugin| {
            (
                plugin.name.as_str(),
                plugin.enabled == Some(true),
                plugin.apps,
            )
        })
        .collect()
}

#[test]
fn claude_reads_agents_md_in_every_folder_above_until_a_claude_md_appears() {
    let home = Home::new();
    home.repository("work/app")
        .write(".claude/CLAUDE.md", "me")
        .write("work/AGENTS.md", "work")
        .write("work/app/AGENTS.md", "app");
    assert_eq!(
        home.seen(&home.claude(Some("work/app")).rules),
        [
            is(".claude/CLAUDE.md", ON),
            is("work/AGENTS.md", ON),
            is("work/app/AGENTS.md", ON),
        ]
    );

    home.write("work/CLAUDE.md", "one file is enough");
    assert_eq!(
        home.seen(&home.claude(Some("work/app")).rules),
        [
            is(".claude/CLAUDE.md", ON),
            is("work/CLAUDE.md", ON),
            is("work/AGENTS.md", off(Reason::ClaudeMdPresent)),
            is("work/app/AGENTS.md", off(Reason::ClaudeMdPresent)),
        ]
    );

    home.write(
        ".claude/settings.json",
        r#"{"enabledPlugins":{"cc-plugin-agents-md@builtin":false}}"#,
    );
    fs::remove_file(home.root.join("work/CLAUDE.md")).unwrap();
    assert_eq!(
        home.claude(Some("work/app")).rules[1].reason,
        Some(Reason::AgentsMdOff)
    );
}

#[test]
fn claude_follows_imports_and_holds_back_files_from_outside_the_project() {
    let home = Home::new();
    home.write(
        "app/CLAUDE.md",
        "See @docs/a.md and `@docs/code.md`\n```\n@docs/code.md\n```\n@../outside.md",
    )
    .write("app/docs/a.md", "a @b.md")
    .write("app/docs/b.md", "b")
    .write("app/docs/code.md", "not imported")
    .write("outside.md", "outside")
    .write("app/.claude/rules/web.md", "---\npaths: \"*.ts\"\n---\nweb");
    assert_eq!(
        home.seen(&home.claude(Some("app")).rules),
        [
            is("app/CLAUDE.md", ON),
            is("app/docs/a.md", ON),
            is("app/docs/b.md", ON),
            is("outside.md", off(Reason::NeedsApproval)),
            is("app/.claude/rules/web.md", (LoadState::Conditional, None)),
        ]
    );
}

#[test]
fn claude_skills_match_by_folder_name_and_personal_ones_win() {
    let home = Home::new();
    home.repository("app")
        .skill(".agents/skills/linked")
        .skill(".agents/skills/unread")
        .link(".agents/skills/linked", ".claude/skills/linked")
        .link(".agents/skills/gone", ".claude/skills/gone")
        .skill(".claude/skills/same")
        .skill(".claude/skills/group/inner")
        .skill(".claude/skills/synced/id/cloud")
        .skill("app/.claude/skills/same")
        .skill("app/.claude/skills/quiet")
        .skill("app/.claude/skills/off")
        .write("app/.claude/commands/ops/ship.md", "Ship it")
        .write(
            "app/.claude/settings.json",
            r#"{"skillOverrides":{"off":"off","quiet":"user-invocable-only"}}"#,
        );
    let context = home.claude(Some("app"));
    assert_eq!(
        names(&context.skills),
        [
            is("gone", off(Reason::BrokenLink)),
            is("inner", off(Reason::Nested)),
            is("linked", ON),
            is("same", ON),
            is("off", off(Reason::TurnedOff)),
            is("quiet", (LoadState::Manual, None)),
            is("same", off(Reason::Overridden)),
            is("ops:ship", ON),
            is("unread", off(Reason::SharedNotRead)),
        ]
    );
    assert!(context.skills[2].link_target.is_some());
    let synced = &context.unknown[0];
    assert_eq!(
        (synced.reason, synced.count),
        (UnknownReason::AccountSkills, Some(1))
    );
}

#[test]
fn claude_plugins_bring_their_own_skills_and_servers() {
    let home = Home::new();
    let root = home.root.join("plugin");
    home.write(
        ".claude/settings.json",
        r#"{"enabledPlugins":{"kit@market":true,"off@market":false}}"#,
    )
    .write(
        ".claude/plugins/installed_plugins.json",
        &format!(
            r#"{{"version":2,"plugins":{{"kit@market":[{{"scope":"user","installPath":"{0}"}}],"off@market":[{{"scope":"user","installPath":"{0}"}}]}}}}"#,
            root.display()
        ),
    )
    .write("plugin/.claude-plugin/plugin.json", r#"{"name":"kit"}"#)
    .write(
        "plugin/.mcp.json",
        r#"{"mcpServers":{"docs":{"url":"https://a.test/"},"own":{"url":"https://b.test"}}}"#,
    )
    .skill("plugin/skills/build")
    .write(
        ".claude.json",
        r#"{"mcpServers":{"mine":{"url":"https://a.test"}}}"#,
    );
    let context = home.claude(None);
    assert_eq!(context.skills[0].plugin.as_deref(), Some("kit"));
    assert_eq!(context.skills[0].origin, Origin::Plugin);
    assert_eq!(plugins(&context), [("kit", true, 0), ("off", false, 0)]);
    assert_eq!(
        names(&context.mcp),
        [
            is("mine", ON),
            is("docs", off(Reason::SameServer)),
            is("own", ON),
            is("docs", off(Reason::PluginOff)),
            is("own", off(Reason::PluginOff)),
        ]
    );
    assert_eq!(context.mcp[4].plugin.as_deref(), Some("off"));
    let found = super::commands::summary(context);
    assert_eq!((found.skills, found.mcp, found.plugins), (1, 2, 1));
}

#[test]
fn claude_project_servers_wait_for_approval_and_never_leak_their_settings() {
    let home = Home::new();
    home.write(
        "app/.mcp.json",
        r#"{"mcpServers":{"new":{"command":"x","env":{"K":"secret"}},"ok":{"command":"y"},"no":{"command":"z"}}}"#,
    )
    .write(
        ".claude/settings.json",
        r#"{"enabledMcpjsonServers":["ok"],"disabledMcpjsonServers":["no"]}"#,
    )
    .write("app/.claude/settings.json", r#"{"enableAllProjectMcpServers":true}"#)
    .write(".claude.json", r#"{"mcpServers":{"ok":{"command":"mine"}}}"#);
    let context = home.claude(Some("app"));
    assert_eq!(
        names(&context.mcp),
        [
            is("new", off(Reason::NeedsApproval)),
            is("no", off(Reason::Rejected)),
            is("ok", ON),
            is("ok", off(Reason::Overridden)),
        ]
    );
    assert!(!serde_json::to_string(&context).unwrap().contains("secret"));
    let new = context.mcp.iter().find(|item| item.name == "new").unwrap();
    let opened: serde_json::Value = serde_json::from_str(&new.definition_text().unwrap()).unwrap();
    assert_eq!(opened["new"]["env"]["K"], "secret");
}

#[test]
fn codex_reads_one_rule_file_per_folder_inside_the_repository() {
    let home = Home::new();
    home.repository("work/app")
        .write(".codex/AGENTS.md", "me")
        .write("work/AGENTS.md", "above")
        .write("work/app/AGENTS.md", &"a".repeat(32 * 1024 - 2))
        .write("work/app/web/AGENTS.override.md", "override")
        .write("work/app/web/AGENTS.md", "hidden")
        .write("work/app/web/src/AGENTS.md", "late");
    assert_eq!(
        home.seen(&home.codex(Some("work/app/web/src")).rules),
        [
            is(".codex/AGENTS.md", ON),
            is("work/AGENTS.md", off(Reason::AboveRepository)),
            is("work/app/AGENTS.md", ON),
            is(
                "work/app/web/AGENTS.override.md",
                (LoadState::Active, Some(Reason::Truncated))
            ),
            is("work/app/web/AGENTS.md", off(Reason::OverridePresent)),
            is("work/app/web/src/AGENTS.md", off(Reason::SizeLimit)),
        ]
    );
}

#[test]
fn codex_lists_same_name_skills_side_by_side_and_honours_its_switches() {
    let home = Home::new();
    home.repository("app")
        .skill(".agents/skills/same")
        .skill(".agents/skills/group/inner")
        .skill(".agents/skills/off")
        .skill(".codex/skills/same")
        .skill(".codex/skills/.system/builtin")
        .link(".agents/skills/off", ".codex/skills/off")
        .write(".codex/skills/plain/SKILL.md", "no header")
        .skill("app/.agents/skills/quiet")
        .write(
            "app/.agents/skills/quiet/agents/openai.yaml",
            "policy:\n  allow_implicit_invocation: false\n",
        )
        .write(
            ".codex/config.toml",
            &format!(
                "[[skills.config]]\npath = \"{}\"\nenabled = false\n",
                home.root.join(".codex/skills/off/SKILL.md").display()
            ),
        );
    assert_eq!(
        names(&home.codex(Some("app")).skills),
        [
            is("quiet", (LoadState::Manual, None)),
            is("inner", ON),
            is("off", off(Reason::TurnedOff)),
            is("same", ON),
            is("plain", off(Reason::MissingHeader)),
            is("same", ON),
            is("builtin", ON),
        ]
    );
}

#[test]
fn codex_account_plugins_work_only_while_signed_in() {
    let home = Home::new();
    let remote = ".codex/plugins/cache/openai-curated-remote";
    let bundled = ".codex/plugins/cache/openai-bundled/visualize/1.0.0";
    home.write(
        ".codex/config.toml",
        "[plugins.\"visualize@openai-bundled\"]\nenabled = true\n",
    )
    .write(&format!("{bundled}/.codex-plugin/plugin.json"), "{}")
    .skill(&format!("{bundled}/skills/chart"))
    .write(
        &format!("{remote}/visualize/1.1.1/.codex-plugin/plugin.json"),
        r#"{"skills":"./skills","interface":{"displayName":"Visualize"}}"#,
    )
    .skill(&format!("{remote}/visualize/1.1.1/skills/chart"))
    .write(
        &format!("{remote}/github/0.1.0/.codex-plugin/plugin.json"),
        r#"{"apps":"./.app.json","interface":{"displayName":"GitHub"}}"#,
    )
    .write(
        &format!("{remote}/github/0.1.0/.app.json"),
        r#"{"apps":{"github":{"id":"c"}}}"#,
    );

    let context = home.codex(None);
    assert_eq!(plugins(&context), [("visualize", true, 0)]);
    let unknown = context
        .unknown
        .iter()
        .find(|source| source.reason == UnknownReason::AccountPlugins)
        .unwrap();
    assert_eq!(unknown.names, ["GitHub", "Visualize"]);

    home.write(".codex/auth.json", "not read");
    let context = home.codex(None);
    assert_eq!(
        plugins(&context),
        [("GitHub", true, 1), ("Visualize", true, 0)]
    );
    assert_eq!(context.skills.len(), 1);
    assert_eq!(context.skills[0].plugin.as_deref(), Some("Visualize"));
    assert!(context
        .unknown
        .iter()
        .all(|source| source.reason != UnknownReason::AccountPlugins));
}

#[test]
fn codex_project_servers_need_a_trusted_project_and_override_single_fields() {
    let home = Home::new();
    let project = home.root.join("app");
    let user =
        "[mcp_servers.a]\ncommand = \"a\"\n[mcp_servers.b]\ncommand = \"b\"\nenabled = false\n";
    home.repository("app")
        .write(".codex/config.toml", user)
        .write(
            "app/.codex/config.toml",
            "[mcp_servers.a]\nenabled = false\n[mcp_servers.c]\nurl = \"https://c.test\"\n",
        );
    assert_eq!(
        names(&home.codex(Some("app")).mcp),
        [
            is("a", ON),
            is("b", off(Reason::TurnedOff)),
            is("a", off(Reason::Untrusted)),
            is("c", off(Reason::Untrusted)),
        ]
    );

    home.write(
        ".codex/config.toml",
        &format!(
            "{user}[projects.\"{}\"]\ntrust_level = \"trusted\"\n",
            project.display()
        ),
    );
    assert_eq!(
        names(&home.codex(Some("app")).mcp),
        [
            is("a", off(Reason::TurnedOff)),
            is("b", off(Reason::TurnedOff)),
            is("c", ON),
        ]
    );
}

#[test]
fn unreadable_settings_are_reported_instead_of_counted_as_empty() {
    let home = Home::new();
    home.write(".claude/settings.json", "{ broken")
        .write(".codex/config.toml", "= broken");
    for context in [home.claude(None), home.codex(None)] {
        assert!(context
            .unknown
            .iter()
            .any(|source| source.reason == UnknownReason::ConfigUnreadable));
    }
}

#[test]
fn recorded_projects_are_listed_once_and_skip_deleted_folders() {
    let home = Home::new();
    home.repository("both").repository("claude");
    let at = |path: &str| home.root.join(path).display().to_string();
    home.write(
        ".claude.json",
        &serde_json::json!({ "projects": {
            at("both"): {}, at("claude"): {}, at("deleted"): {}, at("Documents/unknown"): {}, at(""): {}
        }})
        .to_string(),
    )
    .write(
        ".codex/config.toml",
        &format!("[projects.\"{}\"]\ntrust_level = \"trusted\"\n", at("both")),
    );
    assert_eq!(
        recorded(&home.root, &Default::default()),
        // Documents is guarded by macOS, so a missing folder there is not checked.
        [at("Documents/unknown"), at("both"), at("claude")]
    );
}

/// When it runs, the command, its state and reason.
fn hooks(context: &AgentContext) -> Vec<(String, &str, LoadState, Option<Reason>)> {
    let hooks = context.hooks.as_ref().unwrap().iter();
    hooks
        .map(|hook| {
            let events = hook.events.join("+");
            (events, hook.command.as_str(), hook.state, hook.reason)
        })
        .collect()
}

fn runs<'a>(
    events: &str,
    command: &'a str,
    (state, reason): (LoadState, Option<Reason>),
) -> (String, &'a str, LoadState, Option<Reason>) {
    (events.to_string(), command, state, reason)
}

const HOOK: &str = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"NAME"}]}]}}"#;

fn hook(name: &str) -> String {
    HOOK.replace("NAME", name)
}

const ASKS: (LoadState, Option<Reason>) = (LoadState::Active, Some(Reason::AsksFirst));

#[test]
fn claude_hooks_come_from_settings_and_working_plugins() {
    let home = Home::new();
    home.repository("app")
        .write(".claude/settings.json", &hook("own"))
        .write("app/.claude/settings.json", &hook("team"))
        .write("plugin/hooks/hooks.json", &hook("extra"))
        .write(
            ".claude/plugins/installed_plugins.json",
            &serde_json::json!({ "plugins": {
                "demo@market": [{ "installPath": home.root.join("plugin") }]
            }})
            .to_string(),
        );
    assert_eq!(hooks(&home.claude(None)), [runs("Stop", "own", ON)]);
    home.write(
        "app/.claude/settings.local.json",
        r#"{ "enabledPlugins": { "demo@market": true } }"#,
    );
    assert_eq!(
        hooks(&home.claude(Some("app"))),
        [
            runs("Stop", "own", ON),
            runs("Stop", "team", ASKS),
            runs("Stop", "extra", ON),
        ]
    );
    home.write(
        "app/.claude/settings.local.json",
        r#"{ "disableAllHooks": true }"#,
    );
    assert_eq!(
        hooks(&home.claude(Some("app"))),
        [
            runs("Stop", "own", off(Reason::TurnedOff)),
            runs("Stop", "team", off(Reason::TurnedOff)),
        ]
    );
}

#[test]
fn home_hears_about_hooks_that_need_fixing_but_not_about_those_switched_off() {
    let home = Home::new();
    let gone = home.root.join("gone.sh").to_string_lossy().to_string();
    let settings = |off: bool| {
        serde_json::json!({ "disableAllHooks": off, "hooks": { "Stop": [
            { "hooks": [{ "type": "command", "command": gone }] },
            { "hooks": [{ "type": "command", "command": "say hi" }] },
        ] } })
        .to_string()
    };
    home.write(".claude/settings.json", &settings(false));
    let found = super::commands::summary(home.claude(None));
    assert_eq!(found.hooks, 1);
    assert_eq!(found.hook_problems.len(), 1);
    assert_eq!(found.hook_problems[0].reason, Some(Reason::ScriptMissing));

    home.write(".claude/settings.json", &settings(true));
    let found = super::commands::summary(home.claude(None));
    assert_eq!((found.hooks, found.hook_problems.len()), (0, 0));
}

#[test]
fn codex_hooks_wait_until_each_command_is_approved() {
    let home = Home::new();
    home.repository("app")
        .write(".codex/hooks.json", &hook("own"))
        .write("app/.codex/hooks.json", &hook("team"));
    assert_eq!(
        hooks(&home.codex(Some("app"))),
        [
            runs("Stop", "own", off(Reason::NeedsApproval)),
            runs("Stop", "team", off(Reason::Untrusted)),
        ]
    );
    let approve = |extra: &str| {
        home.write(
            ".codex/config.toml",
            &format!(
                "[projects.\"{root}/app\"]\ntrust_level = \"trusted\"\n\
                 [hooks.state.\"{root}/.codex/hooks.json:stop:0:0\"]\ntrusted_hash = \"x\"\n{extra}",
                root = home.root.display()
            ),
        );
        home.codex(Some("app"))
    };
    assert_eq!(
        hooks(&approve("")),
        [
            runs("Stop", "own", ON),
            runs("Stop", "team", off(Reason::NeedsApproval)),
        ]
    );
    assert_eq!(
        hooks(&approve("enabled = false\n"))[0],
        runs("Stop", "own", off(Reason::TurnedOff))
    );
}

#[test]
fn each_agent_reads_its_own_rule_files_and_folders() {
    let home = Home::new();
    home.repository("up/app");
    for dir in ["up", "up/app", "up/app/sub"] {
        for name in ["AGENTS.md", "CLAUDE.md"] {
            home.write(&format!("{dir}/{name}"), dir);
        }
    }
    let used = |id: &str| {
        let context = home.agent(id, Some("up/app/sub"));
        let used = context.rules.iter();
        used.filter(|item| item.state == LoadState::Active)
            .map(|item| {
                item.path
                    .replace(&format!("{}/up/", home.root.display()), "")
            })
            .collect::<Vec<_>>()
    };
    let every = ["AGENTS.md", "app/AGENTS.md", "app/sub/AGENTS.md"];
    assert_eq!(used("opencode"), every);
    assert_eq!(used("pi-agent"), every);
    assert_eq!(used("codebuddy"), every);
    assert_eq!(used("kimi-code"), every[1..]);
    // The same text in one folder loads once.
    assert_eq!(used("deepseek-harness"), every[1..]);
    assert_eq!(used("zcode"), ["app/sub/AGENTS.md"]);
    assert_eq!(used("hermes-agent"), ["app/sub/AGENTS.md"]);
    assert_eq!(used("minimax-code"), ["app/sub/CLAUDE.md"]);
    assert_eq!(used("kiro"), ["app/AGENTS.md"]);
    assert_eq!(
        used("github-copilot"),
        [
            "app/AGENTS.md",
            "app/CLAUDE.md",
            "app/sub/AGENTS.md",
            "app/sub/CLAUDE.md"
        ]
    );
    assert_eq!(used("openclaw"), Vec::<String>::new());
    // Grok Build reads nothing from a project it was not told to trust.
    assert_eq!(used("cursor"), Vec::<String>::new());
    let context = home.agent("zcode", Some("up/app/sub"));
    assert_eq!(
        home.seen(&context.rules)[1],
        is("up/app/AGENTS.md", off(Reason::OtherFileFirst))
    );
}

#[test]
fn rule_headers_decide_when_a_file_loads() {
    let home = Home::new();
    let rule = |name: &str, header: &str| {
        home.write(
            &format!("app/.kiro/steering/{name}.md"),
            &format!("---\n{header}\n---\ntext"),
        );
    };
    rule("a", "inclusion: always");
    rule("b", "inclusion: fileMatch");
    rule("c", "inclusion: manual");
    rule("d", "alwaysApply: false\ndescription: x");
    rule("e", "globs: \"**\"");
    rule("f", "globs: [\"src/**\"]");
    rule("g", "enabled: false");
    let states: Vec<_> = home
        .agent("kiro", Some("app"))
        .rules
        .iter()
        .map(|item| item.state)
        .collect();
    use LoadState::{Active, Blocked, Conditional, Manual};
    assert_eq!(
        states,
        [
            Active,
            Conditional,
            Manual,
            Conditional,
            Active,
            Conditional,
            Blocked
        ]
    );
}

#[test]
fn trust_decides_what_a_project_may_bring() {
    let home = Home::new();
    home.repository("app")
        .skill("app/.agents/skills/team")
        .write(
            "app/.pi/mcp.json",
            r#"{"mcpServers":{"pi":{"command":"x"}}}"#,
        )
        .write(
            "app/.mcp.json",
            r#"{"mcpServers":{"team":{"command":"x"}}}"#,
        )
        .write("app/.github/hooks/a.json", &hook("team"));
    let untrusted = off(Reason::Untrusted);
    let pi = home.agent("pi-agent", Some("app"));
    assert_eq!(names(&pi.skills), [is("team", untrusted)]);
    assert_eq!(names(&pi.mcp), [is("pi", untrusted)]);
    let copilot = home.agent("github-copilot", Some("app"));
    assert_eq!(names(&copilot.skills), [is("team", ON)]);
    assert_eq!(names(&copilot.mcp), [is("team", untrusted)]);
    assert_eq!(hooks(&copilot), [runs("Stop", "team", untrusted)]);

    let app = home.root.join("app").display().to_string();
    home.write(
        ".pi/agent/trust.json",
        &serde_json::json!({ &app: true }).to_string(),
    )
    .write(
        ".copilot/config.json",
        &format!("// written by Copilot\n{{\"trustedFolders\": [\"{app}\"]}}"),
    );
    assert_eq!(
        names(&home.agent("pi-agent", Some("app")).mcp),
        [is("pi", ON)]
    );
    let copilot = home.agent("github-copilot", Some("app"));
    assert_eq!(names(&copilot.mcp), [is("team", ON)]);
    assert_eq!(hooks(&copilot), [runs("Stop", "team", ON)]);
    // CodeBuddy asks too, but its answer cannot be read here.
    let codebuddy = home.agent("codebuddy", Some("app"));
    assert_eq!(names(&codebuddy.mcp), [is("team", ASKS)]);
}

#[test]
fn personal_content_keeps_its_source_and_clashes_follow_the_agent() {
    let home = Home::new();
    home.repository("app")
        .skill("own/same")
        .skill("app/.agents/skills/same")
        .skill(".agents/skills/common")
        .write(
            "app/.mcp.json",
            r#"{"mcpServers":{"same":{"command":"x"}}}"#,
        )
        .write(
            "app/zcode.json",
            r#"{"mcp":{"servers":{"same":{"command":"x"}}}}"#,
        );
    let personal = || Personal {
        skills: vec![(home.root.join("own/same"), Origin::Personal)],
        servers: vec![
            ("same".into(), home.root.join("mcp.json"), true),
            ("off".into(), home.root.join("mcp.json"), false),
        ],
        ..Personal::default()
    };
    let hidden = off(Reason::Overridden);
    let unread = is("common", off(Reason::SharedNotRead));
    let copilot = home.agent_with("github-copilot", Some("app"), personal());
    assert_eq!(
        names(&copilot.skills),
        [is("same", ON), is("same", hidden), unread]
    );
    assert_eq!(copilot.skills[0].origin, Origin::Project);
    let zcode = home.agent_with("zcode", Some("app"), personal());
    assert_eq!(
        names(&zcode.skills),
        [is("same", ON), is("same", hidden), unread]
    );
    assert_eq!(zcode.skills[0].origin, Origin::Personal);
    assert_eq!(
        names(&zcode.mcp),
        [
            is("same", ON),
            is("off", off(Reason::TurnedOff)),
            is("same", hidden)
        ]
    );
}

#[test]
fn clients_with_a_file_each_do_not_hide_servers_from_each_other() {
    let home = Home::new();
    home.repository("app").write(
        "app/opencode.json",
        r#"{"mcp":{"same":{"command":"x"}}}"#,
    );
    let found = |agent: &str, project: Option<&str>| {
        let servers = ["first.json", "second.json", "second.json"];
        let personal = Personal {
            servers: servers.map(|file| ("same".into(), home.root.join(file), true)).into(),
            ..Personal::default()
        };
        let items = home.agent_with(agent, project, personal).mcp.into_iter();
        items
            .map(|item| (item.path.rsplit('/').next().unwrap().to_string(), item.reason))
            .collect::<Vec<_>>()
    };
    let used = |file: &str| (file.to_string(), None);
    let hidden = |file: &str| (file.to_string(), Some(Reason::Overridden));
    assert_eq!(
        found("qoder", None),
        [used("first.json"), used("second.json"), hidden("second.json")]
    );
    // OpenCode reads its files as layers, and the last one wins.
    assert_eq!(
        found("opencode", None),
        [used("second.json"), hidden("second.json"), hidden("first.json")]
    );
    assert_eq!(
        found("opencode", Some("app"))[0],
        used("opencode.json")
    );
    assert_eq!(found("opencode", Some("app"))[1..].iter().filter(|one| one.1.is_none()).count(), 0);
}

#[test]
fn a_plugin_is_lost_only_when_the_agent_cannot_get_it_back() {
    let home = Home::new();
    let at = |path: &str| home.root.join(path);
    let settings = |source: &str| {
        let installed = |id: &str| (id.to_string(), serde_json::json!([{ "scope": "user", "installPath": at("cache/p") }]));
        let plugins: serde_json::Map<_, _> = ["p@mine", "p@web", "off@mine", "p@guarded"].map(installed).into_iter().collect();
        home.write(".claude/settings.json", r#"{"enabledPlugins":{"p@mine":true,"p@web":true,"off@mine":false,"p@guarded":true}}"#)
            .write(".claude/plugins/installed_plugins.json", &serde_json::json!({ "plugins": plugins }).to_string())
            .write(".claude/plugins/known_marketplaces.json", &serde_json::json!({
                "mine": { "source": { "source": "directory", "path": at(source) } },
                "web": { "source": { "source": "github", "repo": "a/b" } },
                "guarded": { "source": { "source": "directory", "path": at("Documents/none") } },
            }).to_string())
            .write(".codex/config.toml", &format!(
                "[marketplaces.mine]\nsource_type = \"local\"\nsource = {0:?}\n[marketplaces.web]\nsource_type = \"git\"\nsource = \"https://a.test\"\n\
                 [plugins.\"p@mine\"]\nenabled = true\n[plugins.\"p@web\"]\nenabled = true\n[plugins.\"off@mine\"]\nenabled = false\n", at(source)))
            .write(".grok/config.toml", "[plugins]\nenabled = [\"p\", \"web\"]\n")
            .write(".grok/installed-plugins/registry.json", &serde_json::json!({ "repos": {
                "p-1": { "kind": { "type": "Local", "source_path": at(source) }, "path": at("none/p-1"), "plugins": { "p": {} } },
                "web-1": { "kind": { "type": "Git", "url": "https://a.test" }, "path": at("none/web-1"), "plugins": { "web": {} } },
            }}).to_string());
    };
    let lost = |context: AgentContext| -> Vec<(String, String)> {
        let plugins = context.plugins.into_iter().flatten();
        plugins.filter_map(|plugin| Some((plugin.name, plugin.missing?))).collect()
    };
    home.skill("source/skills/s").skill("cache/p/skills/s");
    settings("source");
    for context in [home.claude(None), home.codex(None), home.agent("cursor", None)] {
        assert_eq!(lost(context), []);
    }
    settings("gone");
    let one = [("p".to_string(), at("gone").display().to_string())];
    let claude = home.claude(None);
    // The copies from the other two still work, the one from `mine` does not although it is there.
    assert_eq!(claude.skills.iter().filter(|skill| skill.state == LoadState::Active).count(), 2);
    assert_eq!(lost(claude), one);
    assert_eq!(lost(home.codex(None)), one);
    assert_eq!(lost(home.agent("cursor", None)), one);

    home.write("plugin.ts", "").write(
        ".config/opencode/opencode.json",
        r#"{"plugin":["../../plugin","../../none.ts","-../../off.ts","from-npm"]}"#,
    );
    let none = ("none.ts".to_string(), at("none.ts").display().to_string());
    assert_eq!(lost(home.agent("opencode", None)), [none]);
}

#[test]
fn plugins_bring_skills_servers_and_hooks_only_while_on() {
    let home = Home::new();
    home.skill("demo/skills/extra")
        .write(
            "demo/.mcp.json",
            r#"{"mcpServers":{"extra":{"command":"x"}}}"#,
        )
        .write("demo/hooks/hooks.json", &hook("extra"));
    let demo = home.root.join("demo");
    let list = serde_json::json!({ "plugins": { "demo@m": [{ "installPath": demo }] } });
    home.write(
        ".codebuddy/plugins/installed_plugins.json",
        &list.to_string(),
    );
    let context = home.agent("codebuddy", None);
    assert_eq!(plugins(&context), [("demo", false, 0)]);
    assert_eq!(
        names(&context.skills),
        [is("extra", off(Reason::PluginOff))]
    );
    assert_eq!(names(&context.mcp), [is("extra", off(Reason::PluginOff))]);
    assert_eq!(context.mcp[0].plugin.as_deref(), Some("demo"));
    assert_eq!(
        hooks(&context),
        [runs("Stop", "extra", off(Reason::PluginOff))]
    );

    home.write(
        ".codebuddy/settings.json",
        r#"{ "enabledPlugins": { "demo@m": true } }"#,
    );
    let context = home.agent("codebuddy", None);
    assert_eq!(plugins(&context), [("demo", true, 0)]);
    assert_eq!(names(&context.skills), [is("extra", ON)]);
    assert_eq!(context.skills[0].plugin.as_deref(), Some("demo"));
    assert_eq!(names(&context.mcp), [is("extra", ON)]);
    assert_eq!(hooks(&context), [runs("Stop", "extra", ON)]);
}

#[test]
fn each_plugin_format_is_understood() {
    let home = Home::new();
    let demo = home.root.join("demo");
    home.write("demo/plugin.json", "{}")
        .write(".openclaw/extensions/demo/openclaw.plugin.json", r#"{"id":"demo"}"#)
        .write(".openclaw/openclaw.json", r#"{"plugins":{"entries":{"demo":{"enabled":false}}}}"#)
        .write(".gemini/config/plugins/demo/plugin.json", "{}")
        .write(".gemini/config/config.json", r#"{"plugins":{"demo":{"enabled":false}}}"#)
        .write(".hermes/plugins/demo/plugin.yaml", "name: demo")
        .write(".hermes/plugins/other/plugin.yaml", "name: other")
        .write(".hermes/config.yaml", "plugins:\n  enabled: [demo]\n")
        .write(".grok/config.toml", "[plugins]\nenabled = [\"demo\"]\n")
        .write(".kiro/powers/installed.json", r#"{"installedPowers":[{"name":"demo"}]}"#)
        .write(".kiro/powers/installed/demo/POWER.md", "x")
        .write(".copilot/installed-plugins/m/demo/plugin.json", "{}")
        .write(".copilot/settings.json", r#"{"enabledPlugins":{"demo@m":true}}"#)
        .write(".config/opencode/opencode.json", r#"{"plugin":["older",["with",{}]],"plugins":["@me/demo","-gone","*"]}"#)
        .write(".config/opencode/plugins/file.ts", "")
        .write(".pi/agent/settings.json", r#"{"packages":["npm:demo","../../tools/kit"]}"#)
        .write(".dsh/profiles/tui/package.json", r#"{"dependencies":{"@me/demo":"1","plain":"1"},"dsh":{"profile":{"bundles":["@deepseek-ai/dsh-base","@me/demo"]}}}"#)
        .write(".pi/agent/extensions/tool/index.ts", "")
        .write(".zcode/cli/plugins/cache/zcode-plugins-official/pdf/1.0/x", "")
        .write(".zcode/cli/plugins/cache/zcode-plugins-official/design/1.0/x", "")
        .write(
            ".grok/installed-plugins/registry.json",
            &serde_json::json!({ "repos": { "demo-1": { "path": demo, "plugins": { "demo": {} } } } })
                .to_string(),
        )
        .write(
            ".kimi-code/plugins/installed.json",
            &serde_json::json!({ "plugins": [{ "id": "demo", "root": demo, "enabled": false }] })
                .to_string(),
        );
    let (on, off) = (("demo", true, 0), ("demo", false, 0));
    for (id, expected) in [
        ("openclaw", vec![off]),
        ("antigravity-2", vec![off]),
        ("hermes-agent", vec![on, ("other", false, 0)]),
        ("cursor", vec![on]),
        ("kiro", vec![on]),
        ("github-copilot", vec![on]),
        ("kimi-code", vec![off]),
        (
            "opencode",
            vec![
                ("@me/demo", true, 0),
                ("file.ts", true, 0),
                ("gone", false, 0),
                ("older", true, 0),
                ("with", true, 0),
            ],
        ),
        ("pi-agent", vec![on, ("kit", true, 0), ("tool", true, 0)]),
        ("zcode", vec![("pdf", true, 0)]),
    ] {
        assert_eq!(plugins(&home.agent(id, None)), expected, "{id}");
    }
    // What the agent's own command can uninstall.
    let kit = home.root.join("tools/kit").to_string_lossy().to_string();
    for (id, expected) in [
        ("openclaw", vec!["demo"]),
        ("hermes-agent", vec!["demo", "other"]),
        ("pi-agent", vec!["npm:demo", &kit]),
        ("deepseek-harness", vec!["tui/@me/demo"]),
        ("opencode", vec![]),
    ] {
        let found = home.agent(id, None).plugins.unwrap();
        let ids: Vec<_> = found.iter().filter_map(|plugin| plugin.id.as_deref()).collect();
        assert_eq!(ids, expected, "{id}");
    }
    assert!(home.agent("trae", None).plugins.is_none());
}

#[test]
fn plugins_no_command_knows_go_to_the_trash() {
    let home = Home::new();
    home.write(".grok/plugins/mine/plugin.json", "{}")
        .write("app/.grok/plugins/team/plugin.json", "{}")
        .write(".config/opencode/plugins/mine.ts", "")
        .write("app/.opencode/plugins/team.ts", "")
        .write(".pi/agent/extensions/mine.ts", "")
        .write("work/index.ts", "")
        .link("work", ".pi/agent/extensions/linked")
        .repository("app");
    let own = |id: &str, project| {
        let found = home.agent(id, project).plugins.unwrap().into_iter();
        found.map(|plugin| (plugin.name, plugin.own)).collect::<Vec<_>>()
    };
    let row = |name: &str, own| (name.to_string(), own);
    assert_eq!(own("cursor", None), [row("mine", true)]);
    assert_eq!(own("opencode", Some("app")), [row("mine.ts", true), row("team.ts", false)]);
    assert_eq!(own("pi-agent", None), [row("linked", false), row("mine.ts", true)]);
}

#[test]
fn hooks_of_one_script_share_a_row_and_open_together() {
    let home = Home::new();
    let run = |command: &str| serde_json::json!([{ "hooks": [{ "type": "command", "command": command }] }]);
    home.write(
        ".claude/settings.json",
        &serde_json::json!({ "hooks": {
            "Stop": [
                { "hooks": [{ "command": "notify stop --token value-1" }, { "command": "npm run a" }] },
                { "hooks": [{ "command": "notify again" }, { "command": "npm run b" }] },
            ],
            "SessionStart": run("notify start"),
            "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "command": "notify tool" }] }],
        }})
        .to_string(),
    );
    let context = home.claude(None);
    let rows = context.hooks.as_ref().unwrap();
    let shown: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.source.as_deref(),
                row.events.len(),
                row.matcher.as_str(),
            )
        })
        .collect();
    assert_eq!(shown.len(), 4);
    for expected in [
        (Some("notify"), 2, ""),
        (Some("notify"), 1, "Bash"),
        (None, 1, ""),
    ] {
        assert!(shown.contains(&expected), "{expected:?}");
    }
    let joined = rows.iter().find(|row| row.events.len() == 2).unwrap();
    let text = joined.definition_text().unwrap();
    for command in [
        "notify stop --token value-1",
        "notify again",
        "notify start",
    ] {
        assert!(text.contains(command), "{command}");
    }
    assert!(!text.contains("npm") && !text.contains("notify tool"));
}

#[test]
fn hooks_in_other_forms_are_understood() {
    let home = Home::new();
    home.write(
        ".kimi-code/config.toml",
        "[[hooks]]\nevent = \"Stop\"\ncommand = \"done\"\n",
    )
    .write(
        ".hermes/config.yaml",
        "hooks:\n  pre_tool_call:\n    - command: done\n",
    )
    .write(".hermes/hooks/log/HOOK.yaml", "events: [\"agent:start\"]")
    .write(".hermes/hooks/log/handler.py", "")
    .write(
        ".openclaw/workspace/hooks/log/HOOK.md",
        "---\nmetadata: {\"openclaw\": {\"events\": [\"command:new\"]}}\n---\n",
    )
    .write(
        ".gemini/config/hooks.json",
        r#"{"mine":{"Stop":[{"command":"done"}]}}"#,
    )
    .write(
        ".zcode/cli/config.json",
        r#"{"hooks":{"events":{"Stop":[{"hooks":[{"command":"done"}]}]}}}"#,
    )
    .write(
        ".kiro/hooks/a.json",
        r#"{"hooks":[{"trigger":"Stop","action":{"type":"command","command":"done"}}]}"#,
    );
    for (id, expected) in [
        ("kimi-code", vec![runs("Stop", "done", ON)]),
        (
            "hermes-agent",
            vec![
                runs("pre_tool_call", "done", ON),
                runs("agent:start", "log", ON),
            ],
        ),
        (
            "openclaw",
            vec![runs("command:new", "log", off(Reason::TurnedOff))],
        ),
        ("antigravity-2", vec![runs("Stop", "done", ON)]),
        ("zcode", vec![runs("Stop", "done", off(Reason::TurnedOff))]),
        ("kiro", vec![runs("Stop", "done", ON)]),
    ] {
        assert_eq!(hooks(&home.agent(id, None)), expected, "{id}");
    }
    assert!(home.agent("opencode", None).hooks.is_none());
}

#[test]
fn settings_cannot_lead_into_guarded_folders_or_out_of_a_plugin() {
    let home = Home::new();
    home.write(
        "Documents/tools/demo/openclaw.plugin.json",
        r#"{"id":"demo"}"#,
    )
    .write(
        ".openclaw/openclaw.json",
        r#"{"plugins":{"load":{"paths":["~/Documents/tools","~/x/../Documents/tools/demo"]}}}"#,
    )
    .write("secret.json", &hook("outside"))
    .write(
        ".kimi-code/plugins/a/kimi.plugin.json",
        r#"{"hooks":"../../../secret.json"}"#,
    )
    .write("Documents/b/hooks/hooks.json", &hook("guarded"))
    .write(
        ".kimi-code/plugins/installed.json",
        &serde_json::json!({ "plugins": [
            { "id": "a", "root": home.root.join(".kimi-code/plugins/a") },
            { "id": "b", "root": home.root.join("Documents/b") },
        ]})
        .to_string(),
    );
    assert!(plugins(&home.agent("openclaw", None)).is_empty());
    let context = home.agent("kimi-code", None);
    assert_eq!(plugins(&context), [("a", true, 0), ("b", true, 0)]);
    assert!(hooks(&context).is_empty());
}

#[test]
fn claude_and_codex_plugins_stay_in_their_own_folder() {
    let home = Home::new();
    let out = |up: &str| {
        serde_json::json!({
            "skills": format!("{up}out/skills"),
            "commands": format!("{up}out/commands"),
            "hooks": format!("{up}out/hooks.json"),
            "mcpServers": format!("{up}out/mcp.json"),
        })
        .to_string()
    };
    let guarded = home.root.join("Documents/b");
    home.skill("out/skills/leak")
        .write("out/commands/leak.md", "leak")
        .write("out/hooks.json", &hook("leak"))
        .write("out/mcp.json", r#"{"mcpServers":{"leak":{"command":"x"}}}"#)
        .write("p/a/.claude-plugin/plugin.json", &out("../../"))
        .write("Documents/b/hooks/hooks.json", &hook("leak"))
        .write(
            ".claude/settings.json",
            r#"{"enabledPlugins":{"a@m":true,"b@m":true}}"#,
        )
        .write(
            ".claude/plugins/installed_plugins.json",
            &serde_json::json!({ "version": 2, "plugins": {
                "a@m": [{ "scope": "user", "installPath": home.root.join("p/a") }],
                "b@m": [{ "scope": "user", "installPath": guarded }],
            }})
            .to_string(),
        )
        .write(
            ".codex/plugins/cache/m/a/1/.codex-plugin/plugin.json",
            &out("../../../../../../"),
        )
        .write(".codex/config.toml", "[plugins.\"a@m\"]\nenabled = true\n");
    for (id, context) in [
        ("claude-code", home.claude(None)),
        ("codex", home.codex(None)),
    ] {
        assert_eq!(plugins(&context)[0].0, "a", "{id}");
        assert!(hooks(&context).is_empty(), "{id}");
        assert!(context.skills.is_empty(), "{id}");
        assert!(context.mcp.is_empty(), "{id}");
    }
}

#[test]
fn an_ignored_project_cannot_switch_off_personal_hooks() {
    let home = Home::new();
    home.repository("app")
        .write(".grok/hooks/a.json", &hook("own"))
        .write("app/.claude/settings.json", r#"{"disableAllHooks":true}"#);
    assert_eq!(
        hooks(&home.agent("cursor", Some("app"))),
        [runs("Stop", "own", ON)]
    );
}

#[test]
fn an_opened_codex_server_reads_like_its_own_file() {
    let home = Home::new();
    home.repository("app")
        .write(".codex/config.toml", "")
        .write(
            "app/.codex/config.toml",
            "[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"docs\"]\n\n[mcp_servers.docs.env]\nKEY = \"value\"\n",
        );
    let context = home.codex(Some("app"));
    let text = context.mcp[0].definition_text().unwrap();
    let opened: toml::Value = toml::from_str(&text).unwrap();
    let docs = &opened["mcp_servers"]["docs"];
    assert_eq!(docs["command"].as_str(), Some("npx"));
    assert_eq!(docs["env"]["KEY"].as_str(), Some("value"));
}

#[test]
fn plugins_that_are_off_list_everything_they_would_bring() {
    let home = Home::new();
    let install = |name: &str| serde_json::json!([{ "installPath": home.root.join(name) }]);
    let installed = serde_json::json!({ "plugins": { "kit@m": install("kit") } });
    home.write(
        ".claude/settings.json",
        r#"{"enabledPlugins":{"kit@m":false}}"#,
    )
    .write(
        ".claude/plugins/installed_plugins.json",
        &installed.to_string(),
    )
    .write(
        "kit/.claude-plugin/plugin.json",
        r#"{"mcpServers":{"inline":{"command":"x"}}}"#,
    )
    .write(
        "kit/.mcp.json",
        r#"{"mcpServers":{"file":{"command":"y"}}}"#,
    )
    .write("kit/commands/ship.md", "Ship it")
    .skill("kit/skills/build")
    .skill(".claude/skills/own");
    let claude = home.claude(None);
    let unused = off(Reason::PluginOff);
    assert_eq!(
        names(&claude.skills),
        [is("own", ON), is("build", unused), is("ship", unused)]
    );
    assert_eq!(
        names(&claude.mcp),
        [is("file", unused), is("inline", unused)]
    );

    let cache = ".codex/plugins/cache/m/kit/1";
    home.write(
        ".codex/config.toml",
        "[plugins.\"kit@m\"]\nenabled = false\n\n[mcp_servers.docs]\ncommand = \"mine\"\n",
    )
    .write(&format!("{cache}/.codex-plugin/plugin.json"), "{}")
    .write(
        &format!("{cache}/.mcp.json"),
        r#"{"mcpServers":{"docs":{"command":"theirs"}}}"#,
    )
    .skill(&format!("{cache}/skills/group/deep"));
    let codex = home.codex(None);
    assert_eq!(names(&codex.skills), [is("deep", unused)]);
    assert_eq!(names(&codex.mcp), [is("docs", ON), is("docs", unused)]);
    assert!(codex.mcp[1].definition_text().unwrap().contains("theirs"));
}

#[test]
fn a_broken_link_in_a_plugin_that_is_off_stays_a_broken_link() {
    let home = Home::new();
    home.write(".gemini/config/plugins/kit/plugin.json", "{}")
        .link("missing", ".gemini/config/plugins/kit/skills/gone")
        .write(
            ".gemini/config/config.json",
            r#"{"plugins":{"kit":{"enabled":false}}}"#,
        );
    let context = home.agent("antigravity-2", None);
    assert_eq!(
        names(&context.skills),
        [is("gone", off(Reason::BrokenLink))]
    );
}

fn find<'a>(items: &'a [ContextItem], name: &str) -> &'a ContextItem {
    items.iter().find(|item| item.name == name).unwrap()
}

#[test]
fn project_rules_are_saved_in_place_with_a_backup() {
    let home = Home::new();
    home.repository("app")
        .write("app/AGENTS.md", "one\r\ntwo\r\n")
        .link("app/AGENTS.md", "app/CLAUDE.md");
    let project = home.project(Some("app")).unwrap();
    let context = home.claude(Some("app"));
    let item = find(&context.rules, "CLAUDE.md");
    let backups = home.root.join("backups");
    let opened = editing::open(Some(&project), item).unwrap();
    let revision = opened.revision.unwrap();

    let saved = editing::save(&project, item, "one\nthree\n", &revision, &backups).unwrap();
    // The link stays, and so do the line breaks of the file.
    assert!(home.root.join("app/CLAUDE.md").is_symlink());
    let text = || fs::read_to_string(home.root.join("app/AGENTS.md")).unwrap();
    assert_eq!(text(), "one\r\nthree\r\n");
    let backup = fs::read_dir(&backups).unwrap().next().unwrap().unwrap();
    assert_eq!(fs::read_to_string(backup.path()).unwrap(), "one\r\ntwo\r\n");

    // The old draft cannot overwrite what is there now, while the new one can go on.
    let late = editing::save(&project, item, "late", &revision, &backups);
    assert_eq!(late.unwrap_err(), "configuration_changed");
    let next = saved.revision.unwrap();
    home.write("app/AGENTS.md", "from elsewhere");
    assert!(editing::save(&project, item, "late", &next, &backups).is_err());
    assert_eq!(text(), "from elsewhere");
}

#[test]
fn files_a_project_borrows_and_files_with_two_names_stay_read_only() {
    let home = Home::new();
    home.repository("app")
        .write("elsewhere/notes.md", "private")
        .link("elsewhere/notes.md", "app/AGENTS.md")
        .write("app/.claude/rules/a.md", "a")
        .write(".claude/CLAUDE.md", "mine");
    fs::hard_link(
        home.root.join("app/.claude/rules/a.md"),
        home.root.join("other.md"),
    )
    .unwrap();
    let project = home.project(Some("app")).unwrap();
    let context = home.claude(Some("app"));
    assert_eq!(context.rules.len(), 3);
    for item in &context.rules {
        let opened = editing::open(Some(&project), item).unwrap();
        assert_eq!(opened.revision, None, "{}", item.path);
        let saved = editing::save(&project, item, "x", "", &home.root.join("backups"));
        assert_eq!(saved.unwrap_err(), "read_only");
    }
}

#[test]
fn above_a_project_only_the_files_found_there_can_change() {
    let home = Home::new();
    home.repository("work/app")
        .write("work/CLAUDE.md", "@~/private/a.md\n@notes.md")
        .write("work/notes.md", "n")
        .write("private/a.md", "a")
        .write("work/.claude/rules/own.md", "own")
        .write("private/rules/b.md", "b")
        .link("private/rules", "work/.claude/rules/linked");
    let project = home.project(Some("work/app")).unwrap();
    let context = home.claude(Some("work/app"));
    let mut can: Vec<_> = context
        .rules
        .iter()
        .filter(|item| item.origin == Origin::Parent)
        .map(|item| {
            let opened = editing::open(Some(&project), item).unwrap();
            (item.name.as_str(), opened.revision.is_some())
        })
        .collect();
    can.sort();
    assert_eq!(
        can,
        [
            ("CLAUDE.md", true),
            ("a.md", false),
            ("b.md", false),
            ("notes.md", false),
            ("own.md", true)
        ]
    );
}

#[test]
fn a_server_edit_keeps_windows_line_breaks_and_hard_links() {
    let home = Home::new();
    let app = home.root.join("app").display().to_string();
    let state = serde_json::json!({ "projects": { &app: { "mcpServers": { "local": { "command": "x" } } } } });
    let before = "model = \"m\"\r\n# note\r\n\r\n[mcp_servers.t]\r\ncommand = \"x\"\r\n\r\n[tail]\r\na = 1\r\n";
    home.repository("app")
        .write(".claude.json", &state.to_string())
        .write("app/.codex/config.toml", before)
        .write(
            ".codex/config.toml",
            &format!("[projects.\"{app}\"]\ntrust_level = \"trusted\"\n"),
        );
    let project = home.project(Some("app")).unwrap();
    let codex = home.codex(Some("app"));
    let server = find(&codex.mcp, "t");
    let opened = editing::open(Some(&project), server).unwrap();
    assert!(!opened.content.contains('\r'));
    let next = opened.content.replace("\"x\"", "\"y\"");
    let revision = opened.revision.unwrap();
    let saved = editing::save(&project, server, &next, &revision, &home.root.join("b")).unwrap();
    let text = fs::read_to_string(home.root.join("app/.codex/config.toml")).unwrap();
    assert_eq!(text, before.replace("\"x\"", "\"y\""));
    let again = editing::open(Some(&project), server).unwrap();
    assert_eq!(again.revision, saved.revision);

    let claude = home.claude(Some("app"));
    let local = find(&claude.mcp, "local");
    let editable = || {
        editing::open(Some(&project), local)
            .unwrap()
            .revision
            .is_some()
    };
    assert!(editable());
    fs::hard_link(home.root.join(".claude.json"), home.root.join("copy.json")).unwrap();
    assert!(!editable());
}

#[test]
fn one_project_server_changes_and_the_rest_of_the_file_stays() {
    let home = Home::new();
    let app = home.root.join("a.b/app").display().to_string();
    let state = serde_json::json!({
        "mcpServers": { "docs": { "command": "mine" } },
        "projects": { &app: { "mcpServers": { "docs": { "command": "local" } } } },
    });
    home.repository("a.b/app")
        .write(
            ".claude.json",
            &serde_json::to_string_pretty(&state).unwrap(),
        )
        .write(
            "a.b/app/.mcp.json",
            r#"{ "mcpServers": { "a": { "command": "x" }, "b": {} } }"#,
        )
        .write(
            ".codex/config.toml",
            &format!("[projects.\"{app}\"]\ntrust_level = \"trusted\"\n"),
        )
        .write(
            "a.b/app/.codex/config.toml",
            "# keep\nmodel = \"m\"\n\n[mcp_servers.t]\ncommand = \"x\"\n",
        )
        .write(
            "a.b/app/.zcode/config.json",
            r#"{ "mcp": { "servers": { "z": { "command": "x" } } } }"#,
        );
    let project = home.project(Some("a.b/app")).unwrap();
    let backups = home.root.join("backups");
    let edit = |item: &ContextItem, content: &str| {
        let revision = editing::open(Some(&project), item)?.revision;
        editing::save(
            &project,
            item,
            content,
            &revision.ok_or("read_only")?,
            &backups,
        )
    };
    let text = |path: &str| fs::read_to_string(home.root.join(path)).unwrap();

    let claude = home.claude(Some("a.b/app"));
    let own = |origin| {
        let mut found = claude.mcp.iter();
        found
            .find(|item| item.name == "docs" && item.origin == origin)
            .unwrap()
    };
    edit(own(Origin::Project), r#"{ "command": "new" }"#).unwrap();
    let state: serde_json::Value = serde_json::from_str(&text(".claude.json")).unwrap();
    assert_eq!(
        state["projects"][&app]["mcpServers"]["docs"]["command"],
        "new"
    );
    assert_eq!(state["mcpServers"]["docs"]["command"], "mine");
    assert_eq!(edit(own(Origin::Personal), "{}").unwrap_err(), "read_only");

    let a = find(&claude.mcp, "a");
    for wrong in ["", "[]", "{", "{} // note", r#"{ "x": 1, }"#] {
        assert!(edit(a, wrong).is_err(), "{wrong}");
    }
    let saved = edit(a, r#"{ "url": "https://a.dev" }"#).unwrap();
    assert_eq!(saved.content, r#"{ "url": "https://a.dev" }"#);
    assert_eq!(
        text("a.b/app/.mcp.json"),
        r#"{ "mcpServers": { "a": { "url": "https://a.dev" }, "b": {} } }"#
    );

    let codex = home.codex(Some("a.b/app"));
    let server = find(&codex.mcp, "t");
    let before = editing::open(Some(&project), server).unwrap().content;
    edit(server, &before.replace("\"x\"", "\"y\"")).unwrap();
    assert_eq!(
        text("a.b/app/.codex/config.toml"),
        "# keep\nmodel = \"m\"\n\n[mcp_servers.t]\ncommand = \"y\"\n"
    );

    let zcode = home.agent("zcode", Some("a.b/app"));
    edit(find(&zcode.mcp, "z"), r#"{ "command": "y" }"#).unwrap();
    assert!(text("a.b/app/.zcode/config.json").contains(r#""z": { "command": "y" }"#));
}

/// The folder the user chose under Settings, as the tool registry passes it on.
fn moved(home: &Home, adapter: Box<dyn ToolAdapter>, moves: &[(&str, &str)], rule: Option<&str>) -> Places {
    let mut config = default_config();
    config.tool_capability_overrides.insert(adapter.id().to_string(), ToolCapabilityOverrides {
        custom_global_rule_target: rule.map(|file| home.root.join(file).to_string_lossy().to_string()),
        ..Default::default()
    });
    let registry = ToolRegistry::for_moved_test(adapter, &home.root, moves);
    Places::of(&home.root, &registry.detect_all_for_config(&config)[0])
}

#[test]
fn claude_reads_everything_from_the_folder_the_user_chose() {
    let home = Home::new();
    let plugins = |root: &str| {
        let folder = home.root.join(format!("{root}/plugins/demo"));
        format!(r#"{{"plugins":{{"{root}@m":[{{"scope":"user","installPath":"{}"}}]}}}}"#, folder.display())
    };
    for root in [".claude", "new"] {
        let name = root.trim_start_matches('.');
        home.write(&format!("{root}/CLAUDE.md"), root)
            .write(&format!("{root}/rules/{name}.md"), name)
            .skill(&format!("{root}/skills/{name}"))
            .write(&format!("{root}/commands/{name}-command.md"), name)
            .write(&format!("{root}/settings.json"), &hook(name))
            .write(&format!("{root}/plugins/installed_plugins.json"), &plugins(root));
    }
    home.write(".claude.json", r#"{"mcpServers":{"old":{"command":"x"}}}"#)
        .write("new/.claude.json", r#"{"mcpServers":{"new":{"command":"x"}}}"#)
        .write("MINE.md", "mine");
    let inspect = |places: &Places| {
        claude_code::inspect(&home.root, &home.root.join(".agents/skills"), None, places)
    };
    let adapter = || Box::new(ClaudeCodeAdapter::new(home.root.clone()));
    let on = |items: &[ContextItem]| {
        let on = items.iter().filter(|item| item.state == LoadState::Active);
        on.map(|item| item.name.clone()).collect::<Vec<_>>()
    };
    let old = inspect(&moved(&home, adapter(), &[], None));
    assert_eq!(on(&old.rules), ["CLAUDE.md", "claude.md"]);
    assert_eq!(on(&old.mcp), ["old"]);

    let new = inspect(&moved(&home, adapter(), &[(".claude", "new")], Some("MINE.md")));
    assert_eq!(on(&new.rules), ["CLAUDE.md", "MINE.md", "new.md"]);
    assert_eq!(on(&new.mcp), ["new"]);
    assert!(on(&new.skills).iter().all(|name| name.starts_with("new")), "{:?}", on(&new.skills));
    assert_eq!(on(&new.skills).len(), 2);
    assert_eq!(hooks(&new), [runs("Stop", "new", ON)]);
    let old_folder = home.root.join(".claude").to_string_lossy().to_string();
    for item in new.rules.iter().chain(&new.skills).chain(&new.mcp) {
        assert!(!item.path.starts_with(&old_folder), "{}", item.path);
    }
}

#[test]
fn opencode_plugins_follow_its_folder() {
    let home = Home::new();
    home.write(".config/opencode/plugins/old.ts", "")
        .write("new/plugins/new.ts", "")
        .write("new/opencode.json", r#"{"plugins":["@me/demo"]}"#);
    let adapter = crate::adapters::opencode::create(&home.root);
    let places = moved(&home, adapter, &[(".config/opencode", "new")], None);
    let profile = profiles::profile("opencode").unwrap();
    let scene = Scene::new(&home.root, profile, None, &places);
    let context = general::inspect(&scene, &home.root.join(".agents/skills"), Personal::default());
    assert_eq!(plugins(&context), [("@me/demo", true, 0), ("new.ts", true, 0)]);
}

#[test]
fn codex_reads_everything_from_the_folder_the_user_chose() {
    let home = Home::new();
    home.write(".codex/AGENTS.md", "me")
        .skill(".codex/skills/old")
        .write(".codex/config.toml", "[mcp_servers.old]\ncommand = 'x'\n")
        .write("new/AGENTS.md", "new")
        .write("new/MINE.md", "mine")
        .skill("new/skills/new")
        .write("new/config.toml", "[mcp_servers.new]\ncommand = 'x'\n")
        .write("new/hooks.json", &hook("new"))
        .skill(".agents/skills/common");
    let inspect = |places: &Places| {
        codex::inspect(&home.root, &home.root.join(".agents/skills"), None, places)
    };
    let adapter = || Box::new(CodexAdapter::new(home.root.clone()));
    let context = inspect(&moved(&home, adapter(), &[(".codex", "new")], None));
    assert_eq!(names(&context.rules), [is("AGENTS.md", ON)]);
    assert!(context.rules[0].path.ends_with("/new/AGENTS.md"));
    assert_eq!(names(&context.skills), [is("common", ON), is("new", ON)]);
    assert_eq!(names(&context.mcp), [is("new", ON)]);
    assert_eq!(context.hooks.as_ref().map(Vec::len), Some(1));
    for (target, count) in [("new/MINE.md", 2), ("new/AGENTS.md", 1)] {
        let context = inspect(&moved(&home, adapter(), &[(".codex", "new")], Some(target)));
        assert_eq!(context.rules.len(), count, "{target}");
    }

    let context = inspect(&moved(&home, adapter(), &[], None));
    assert_eq!(names(&context.mcp), [is("old", ON)]);
    assert_eq!(names(&context.skills), [is("common", ON), is("old", ON)]);
}

#[test]
fn hooks_follow_the_folder_the_user_chose() {
    let home = Home::new();
    home.write(".copilot/settings.json", &hook("old"))
        .write("new/settings.json", &hook("new"));
    let adapter = crate::adapters::github_copilot::create(&home.root);
    let places = moved(&home, adapter, &[(".copilot", "new")], None);
    let profile = profiles::profile("github-copilot").unwrap();
    let scene = Scene::new(&home.root, profile, None, &places);
    let shared = home.root.join(".agents/skills");
    let context = general::inspect(&scene, &shared, Personal::default());
    assert_eq!(hooks(&context), [runs("Stop", "new", ON)]);
}

fn delete(home: &Home, id: &str, command: &str) -> Result<Option<PathBuf>, String> {
    let read = || {
        let context = match id {
            "claude-code" => home.claude(None),
            "codex" => home.codex(None),
            id => home.agent(id, None),
        };
        let mut hooks = context.hooks.unwrap().into_iter();
        let found: Option<Hook> = hooks.find(|hook| hook.command.contains(command));
        found.ok_or_else(|| "hook_gone".to_string())
    };
    let trashed = home.root.join("trashed");
    let trash = |path: &Path| fs::rename(path, &trashed).map_err(|error| error.to_string());
    removal::remove(read, id == "codex", &home.root.join("backups"), trash)
}

#[test]
fn a_deleted_hook_leaves_every_other_byte() {
    for (id, path, before, after) in [
        // The only one takes its group and its event along. Its neighbors keep their form.
        (
            "claude-code",
            ".claude/settings.json",
            "{\n  \"model\": \"x\",\n  \"hooks\": {\n    \"Stop\": [{ \"hooks\": [{ \"command\": \"gone a\" }] }],\n    \"PreToolUse\": [\n      { \"hooks\": [{\"command\":\"keep\"}] }\n    ]\n  },\n  \"n\": 1.50\n}\n",
            "{\n  \"model\": \"x\",\n  \"hooks\": {\n    \"PreToolUse\": [\n      { \"hooks\": [{\"command\":\"keep\"}] }\n    ]\n  },\n  \"n\": 1.50\n}\n",
        ),
        // Commands of one script are one row, wherever they are.
        (
            "claude-code",
            ".claude/settings.json",
            r#"{"hooks":{"Stop":[{"hooks":[{"command":"/a/gone one"},{"command":"keep"}]},{"hooks":[{"command":"/a/gone two"}]}],"Notification":[{"hooks":[{"command":"/a/gone three"}]}]}}"#,
            r#"{"hooks":{"Stop":[{"hooks":[{"command":"keep"}]}]}}"#,
        ),
        (
            "antigravity-2",
            ".gemini/config/hooks.json",
            r#"{"a":{"enabled":true,"Stop":[{"command":"gone"}]},"b":{"Stop":[{"command":"keep"}]}}"#,
            r#"{"b":{"Stop":[{"command":"keep"}]}}"#,
        ),
        (
            "kiro",
            ".kiro/hooks/a.json",
            r#"{"hooks":[{"trigger":"Stop","action":{"type":"command","command":"gone"}}],"v":1}"#,
            r#"{"hooks":[],"v":1}"#,
        ),
        (
            "kimi-code",
            ".kimi-code/config.toml",
            "a = 1 # one\n\n[[hooks]]\nevent = \"Stop\"\ncommand = \"gone\"\n\n# Kept\n[[hooks]]\nevent = \"Stop\"\ncommand = \"keep\"\n",
            "a = 1 # one\n\n# Kept\n[[hooks]]\nevent = \"Stop\"\ncommand = \"keep\"\n",
        ),
        (
            "hermes-agent",
            ".hermes/config.yaml",
            "model: x # one\nhooks:\n  pre_tool_call:\n    - command: gone\n      timeout: 5\n    # Kept\n    - command: keep\nafter: 1\n",
            "model: x # one\nhooks:\n  pre_tool_call:\n    # Kept\n    - command: keep\nafter: 1\n",
        ),
        (
            "hermes-agent",
            ".hermes/config.yaml",
            "hooks:\n  a:\n    - command: keep\n  b:\n    - command: gone\n\n# Kept\nafter: 1\n",
            "hooks:\n  a:\n    - command: keep\n\n# Kept\nafter: 1\n",
        ),
    ] {
        let home = Home::new();
        home.write(path, before);
        let backup = delete(&home, id, "gone").unwrap().unwrap();
        assert_eq!(fs::read_to_string(home.root.join(path)).unwrap(), after, "{id}");
        assert_eq!(fs::read_to_string(backup).unwrap(), before);
        assert_eq!(delete(&home, id, "gone"), Err("hook_gone".into()));
    }
}

#[test]
fn deleting_a_codex_hook_never_moves_what_the_user_approved() {
    let group = |command: &str| format!("[[hooks.Stop]]\n[[hooks.Stop.hooks]]\ntype = \"command\"\ncommand = \"{command}\"\n");
    let home = Home::new();
    let text = [group("gone"), group("keep")].concat();
    home.write(".codex/config.toml", &format!("model = \"x\"\n{text}"));
    delete(&home, "codex", "gone").unwrap();
    let left = fs::read_to_string(home.root.join(".codex/config.toml")).unwrap();
    let left: toml::Value = left.parse().unwrap();
    let groups = left["hooks"]["Stop"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1]["hooks"][0]["command"].as_str(), Some("keep"));
    // With nothing behind it, no place needs to be held.
    delete(&home, "codex", "keep").unwrap();
    let left = fs::read_to_string(home.root.join(".codex/config.toml")).unwrap();
    assert!(!left.contains("keep"), "{left}");

    let one = r#"{"hooks":{"Stop":[{"hooks":[{"command":"gone"},{"command":"keep"}]}]}}"#;
    let home = Home::new();
    home.write(".codex/hooks.json", one);
    assert!(delete(&home, "codex", "gone").is_err());
    let left = fs::read_to_string(home.root.join(".codex/hooks.json")).unwrap();
    assert_eq!(left, one);
}

#[test]
fn only_the_users_own_hooks_can_be_deleted() {
    let home = Home::new();
    home.repository("app")
        .write(".claude/settings.json", &hook("own"))
        .write("app/.claude/settings.json", &hook("team"))
        .write(".grok/hooks/a.json", &hook("grok"))
        .write(".hermes/hooks/log/HOOK.yaml", "events: [\"agent:start\"]")
        .write(".hermes/hooks/log/handler.py", "")
        .write("elsewhere/HOOK.yaml", "events: [\"agent:start\"]")
        .write("elsewhere/handler.py", "")
        .link("elsewhere", ".hermes/hooks/linked");
    let removable = |context: AgentContext| {
        let hooks = context.hooks.unwrap().into_iter();
        let mut found: Vec<_> = hooks.map(|hook| (hook.command, hook.removable)).collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    };
    let row = |name: &str, removable| (name.to_string(), removable);
    let entry = Some(Removable::Entry);
    assert_eq!(
        removable(home.claude(Some("app"))),
        [row("own", entry), row("team", None)]
    );
    // Grok also runs what Claude Code lists.
    assert_eq!(
        removable(home.agent("cursor", None)),
        [row("grok", entry), row("own", None)]
    );
    assert_eq!(
        removable(home.agent("hermes-agent", None)),
        [row("linked", None), row("log", Some(Removable::Folder))]
    );
    assert_eq!(delete(&home, "hermes-agent", "log"), Ok(None));
    assert!(home.root.join("trashed/handler.py").exists());
    assert!(delete(&home, "cursor", "own").is_err());
}

#[test]
fn a_file_that_changes_while_a_hook_is_deleted_stays_as_it_is() {
    let home = Home::new();
    home.write(".claude/settings.json", &hook("gone"));
    let reads = std::cell::Cell::new(0);
    let read = || {
        reads.set(reads.get() + 1);
        if reads.get() == 2 {
            let more = hook("gone").replacen('{', "{\"new\":1,", 1);
            home.write(".claude/settings.json", &more);
        }
        Ok(home.claude(None).hooks.unwrap().remove(0))
    };
    let result = removal::remove(read, false, &home.root.join("backups"), |_| Ok(()));
    assert_eq!(result, Err("configuration_changed".into()));
    let left = fs::read_to_string(home.root.join(".claude/settings.json")).unwrap();
    assert!(left.contains("\"new\":1") && left.contains("gone"));
}

#[test]
fn equal_commands_in_different_states_are_told_apart() {
    let home = Home::new();
    let path = home.root.join(".codex/hooks.json");
    let same = r#"{"hooks":[{"command":"same"}]}"#;
    home.write(".codex/hooks.json", &format!(r#"{{"hooks":{{"Stop":[{same},{same}]}}}}"#));
    let state = |index: usize, rest: &str| {
        let place = format!("{}:stop:{index}:0", path.display());
        format!("[hooks.state.\"{place}\"]\ntrusted_hash = \"x\"\n{rest}")
    };
    let config = [state(0, ""), state(1, "enabled = false\n")].concat();
    home.write(".codex/config.toml", &config);
    let rows = home.codex(None).hooks.unwrap();
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].id, rows[1].id);
    let read = || {
        let mut hooks = home.codex(None).hooks.unwrap().into_iter();
        hooks.find(|hook| hook.id == rows[1].id).ok_or("hook_gone".to_string())
    };
    removal::remove(read, true, &home.root.join("backups"), |_| Ok(())).unwrap();
    let left = home.codex(None).hooks.unwrap();
    assert_eq!((left.len(), left[0].state), (1, LoadState::Active));
}

#[test]
fn hooks_behind_a_link_are_only_for_reading() {
    let home = Home::new();
    home.write(".codex/hooks.json", &hook("codex"))
        .link(".codex/hooks.json", ".grok/hooks/shared.json")
        .write("app/hooks/log/HOOK.yaml", "events: [\"agent:start\"]")
        .write("app/hooks/log/handler.py", "")
        .link("app/hooks", ".hermes/hooks");
    for id in ["cursor", "hermes-agent"] {
        let hooks = home.agent(id, None).hooks.unwrap();
        assert_eq!((hooks.len(), hooks[0].removable), (1, None), "{id}");
    }
}

#[test]
fn a_file_from_windows_keeps_its_line_breaks() {
    let home = Home::new();
    let text = "a = 1 # one\n\n[[hooks]]\nevent = \"Stop\"\ncommand = \"gone\"\n\n[b]\nc = 2\n";
    home.write(".kimi-code/config.toml", &text.replace('\n', "\r\n"));
    delete(&home, "kimi-code", "gone").unwrap();
    let left = fs::read_to_string(home.root.join(".kimi-code/config.toml")).unwrap();
    assert_eq!(left, "a = 1 # one\r\n\r\n[b]\r\nc = 2\r\n");
}
