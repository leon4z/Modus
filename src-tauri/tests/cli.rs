// Purpose: Run the real `modus` program against a made-up home folder, the way an agent does.
// Nothing here deletes a file of a Skill, because that would end up in the Trash of this Mac.
#![cfg(target_os = "macos")]

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// In every made-up key, so that none can slip through unnoticed.
const FAKE: &str = "FAKEKEY1234567890";

struct Home(tempfile::TempDir);

struct Answer {
    exit: i32,
    text: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or_else(|_| panic!("no JSON: {}", self.text))
    }

    fn code(&self) -> String {
        assert_eq!(self.exit, 3, "{}", self.text);
        self.json()["confirm"].as_str().unwrap().to_string()
    }
}

/// A command that waits for something that never comes must not hold up the whole run.
fn finished(child: Child, args: &[&str]) -> Output {
    let id = child.id().to_string();
    let (done, waiting) = mpsc::channel();
    std::thread::spawn(move || done.send(child.wait_with_output()));
    match waiting.recv_timeout(Duration::from_secs(30)) {
        Ok(output) => output.unwrap(),
        Err(_) => {
            let _ = Command::new("/bin/kill").args(["-9", &id]).status();
            panic!("{args:?} does not finish");
        }
    }
}

fn skill(folder: &Path, name: &str, body: &str) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("SKILL.md"), format!("---\nname: {name}\ndescription: Test\n---\n{body}\n")).unwrap();
}

impl Home {
    fn new() -> Self {
        let home = Self(tempfile::tempdir().unwrap());
        let write = |path: &str, text: &str| {
            let path = home.path(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        for program in ["claude", "codex"] {
            write(&format!(".local/bin/{program}"), "#!/bin/sh\n");
            fs::set_permissions(home.path(&format!(".local/bin/{program}")), fs::Permissions::from_mode(0o755)).unwrap();
        }
        write(".claude/CLAUDE.md", "# Mine\n");
        write(".claude/rules/style.md", "# Style\n");
        write(".claude.json", &format!(
            r#"{{"mcpServers":{{"online":{{"type":"http","url":"https://mcp.example.com/{FAKE}?k={FAKE}","headers":{{"Authorization":"Bearer {FAKE}"}}}},
            "local":{{"command":"npx","args":["-y","some-mcp","--key","{FAKE}"],"env":{{"API_KEY":"{FAKE}"}}}}}},"other":1}}"#
        ));
        write(".claude/settings.json", &format!(
            r#"{{"env":{{"MY_TOKEN":"{FAKE}","EDITOR":"vim"}},"hooks":{{"Stop":[{{"hooks":[{{"type":"command","command":"/nowhere/x.sh --token {FAKE}"}}]}}]}}}}"#
        ));
        write(".codex/config.toml", "model = \"x\"\n");
        skill(&home.path(".claude/skills/alpha"), "alpha", "one");
        skill(&home.path(".codex/skills/alpha"), "alpha", "two");
        skill(&home.path(".agents/skills/common"), "common", "shared");
        symlink("../../.agents/skills/gone", home.path(".claude/skills/gone")).unwrap();
        // The app of whoever runs this may be open. It has nothing to do with this folder.
        let open = Command::new("/bin/ps").args(["-xo", "pid="]).output().unwrap();
        for id in String::from_utf8_lossy(&open.stdout).split_whitespace() {
            write(&format!("Library/Caches/com.leon4z.modus.open/{id}"), "");
        }
        home
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn command(&self, args: &[&str], key: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_Modus"));
        command
            .env_clear()
            .env("HOME", self.0.path())
            .env("PATH", format!("{}:/usr/bin:/bin", self.path(".local/bin").display()))
            .env("MODUS_RUNTIME", "preview")
            .env("MY_KEY", key)
            .arg("cli")
            .args(args)
            .arg("--json")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn run(&self, args: &[&str], input: &str, key: &str) -> Answer {
        let mut child = self.command(args, key).spawn().unwrap();
        // A command that needs no input may be done before it is written.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let output = finished(child, args);
        let text = String::from_utf8(output.stdout).unwrap() + &String::from_utf8_lossy(&output.stderr);
        Answer { exit: output.status.code().unwrap(), text }
    }

    fn ask(&self, args: &[&str]) -> Answer {
        self.run(args, "", FAKE)
    }

    fn confirm(&self, args: &[&str], code: &str) -> Answer {
        self.ask(&[args, &["--confirm", code]].concat())
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.path(path)).unwrap()
    }

    /// Every file and link, apart from logs and the key that Modus makes for itself.
    fn everything(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn collect(folder: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_symlink() {
                    let to = fs::read_link(&path).unwrap();
                    found.insert(path, to.as_os_str().as_encoded_bytes().to_vec());
                } else if path.is_dir() {
                    if !path.ends_with("logs") {
                        collect(&path, found);
                    }
                } else if !path.ends_with("confirm-key") && path.extension().is_none_or(|end| end != "lock") {
                    found.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        let mut found = BTreeMap::new();
        collect(self.0.path(), &mut found);
        found
    }

    fn logs(&self) -> String {
        let folder = self.path(".modus-pre-release/logs");
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        files.map(|file| fs::read_to_string(file.path()).unwrap_or_default()).collect()
    }
}

#[test]
fn looking_never_shows_a_key() {
    let home = Home::new();
    let hook = home.ask(&["hook", "list", "--agent", "claude-code"]).json()["hooks"][0]["id"].as_str().unwrap().to_string();
    let commands: [&[&str]; 18] = [
        &["guide"],
        &["status"],
        &["check"],
        &["projects"],
        &["agent", "list"],
        &["agent", "show", "claude-code"],
        &["rule", "list"],
        &["rule", "status"],
        &["rule", "diff"],
        &["skill", "list"],
        &["skill", "show", "alpha", "--from", "codex"],
        &["skill", "diff", "alpha"],
        &["mcp", "list"],
        &["mcp", "show", "online"],
        &["plugin", "list"],
        &["hook", "list"],
        &["hook", "show", &hook, "--agent", "claude-code"],
        &["config", "read", "ordinary-settings", "--agent", "claude-code"],
    ];
    let before = home.everything();
    for command in commands {
        let answer = home.ask(command);
        assert_eq!(answer.exit, 0, "{command:?}: {}", answer.text);
        assert!(!answer.text.contains(FAKE), "{command:?}: {}", answer.text);
        // These tests run as the Preview edition, where `modus` would be another program.
        assert!(!answer.text.contains("`modus "), "{command:?}: {}", answer.text);
    }
    assert!(home.everything() == before, "looking changed something");
    let check = home.ask(&["check"]).text;
    for problem in ["different_copies", "broken_link", "script_missing"] {
        assert!(check.contains(problem), "{problem}: {check}");
    }
    assert!(home.ask(&["mcp", "show", "online"]).text.contains("Authorization"));
    let raw = home.ask(&["config", "read", "ordinary-settings", "--agent", "claude-code", "--raw"]);
    assert!(raw.text.contains(FAKE));
}

#[test]
fn a_copy_nobody_needs_is_a_suggestion_and_no_problem() {
    let home = Home::new();
    let suggested = || home.ask(&["check"]).json()["suggestions"].as_array().unwrap().clone();
    // Claude Code does not read the shared folder, so it needs its copy.
    skill(&home.path(".claude/skills/common"), "common", "shared");
    assert!(suggested().is_empty());
    skill(&home.path(".codex/skills/common"), "common", "other");
    assert!(suggested().is_empty());
    skill(&home.path(".codex/skills/common"), "common", "shared");
    let found = suggested();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0]["skill"].as_str(), found[0]["toolIds"][0].as_str()), (Some("common"), Some("codex")));
    assert!(!home.ask(&["check"]).json()["problems"].to_string().contains("common"));
    let remove = ["skill", "remove", "common", "--agent", "codex"];
    let code = home.ask(&remove).code();
    assert_eq!(home.confirm(&remove, &code).exit, 0);
    assert!(suggested().is_empty());
    assert!(home.path(".claude/skills/common").exists() && home.path(".agents/skills/common").exists());
}

#[test]
fn what_a_plugin_brings_as_well_is_a_suggestion() {
    let home = Home::new();
    let write = |path: &str, text: String| {
        fs::create_dir_all(home.path(path).parent().unwrap()).unwrap();
        fs::write(home.path(path), text).unwrap();
    };
    let suggested = || -> Vec<String> {
        let found = home.ask(&["check"]).json()["suggestions"].as_array().unwrap().clone();
        let name = |one: &Value| one["skill"].as_str().or(one["server"].as_str()).unwrap().to_string();
        found.iter().filter(|one| one["kind"] == "same_as_plugin").map(name).collect()
    };
    skill(&home.path("kit/skills/alpha"), "alpha", "one");
    skill(&home.path("kit/skills/other"), "other", "one");
    skill(&home.path(".claude/skills/other"), "other", "mine");
    write("kit/.mcp.json", format!(
        r#"{{"mcpServers":{{"a":{{"command":"npx","args":["-y","same"],"env":{{"KEY":"{FAKE}"}}}},"b":{{"url":"https://b.example.com/mcp"}}}}}}"#
    ));
    write(".claude.json", format!(
        r#"{{"mcpServers":{{"mine":{{"type":"stdio","command":"npx","args":["-y","same"],"env":{{"KEY":"{FAKE}"}}}},
        "keyed":{{"type":"http","url":"https://b.example.com/mcp","headers":{{"Authorization":"Bearer {FAKE}"}}}}}}}}"#
    ));
    write(".claude/plugins/installed_plugins.json", json!({ "plugins": { "kit@m": [{ "scope": "user", "installPath": home.path("kit") }] } }).to_string());
    let turn = |on: bool| write(".claude/settings.json", json!({ "enabledPlugins": { "kit@m": on } }).to_string());
    turn(true);
    assert_eq!(suggested(), ["alpha", "mine"]);
    let answer = home.ask(&["check"]);
    assert!(!answer.text.contains(FAKE), "{}", answer.text);
    turn(false);
    assert!(suggested().is_empty());

    turn(true);
    write(".claude/plugins/known_marketplaces.json", json!({ "m": { "source": { "source": "directory", "path": home.path("gone") } } }).to_string());
    assert!(suggested().is_empty(), "a plugin that does not load brings nothing");
    let problems = home.ask(&["check"]).json()["problems"].clone();
    let lost = problems.as_array().unwrap().iter().find(|one| one["kind"] == "plugin_missing").unwrap();
    assert_eq!((lost["name"].as_str(), lost["toolIds"][0].as_str()), (Some("kit"), Some("claude-code")));
}

#[test]
fn arguments_are_counted_whichever_agent_has_the_server() {
    let home = Home::new();
    fs::create_dir_all(home.path(".qoder")).unwrap();
    let server = format!(r#"{{"command":"/opt/bin/npx","args":["-y","@playwright/mcp@latest","--token={FAKE}"]}}"#);
    fs::write(home.path(".qoder/mcp.json"), format!(r#"{{"mcpServers":{{"browser":{server}}}}}"#)).unwrap();
    fs::write(home.path(".qoder/settings.json"), format!(r#"{{"mcpServers":{{"browser":{server}}}}}"#)).unwrap();
    fs::write(home.path(".local/bin/qodercli"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(home.path(".local/bin/qodercli"), fs::Permissions::from_mode(0o755)).unwrap();
    for args in [&["mcp", "list", "--agent", "qoder"][..], &["mcp", "show", "browser", "--agent", "qoder"][..]] {
        let answer = home.ask(args);
        assert!(!answer.text.contains(FAKE), "{}", answer.text);
        let json = answer.json();
        let servers = json["servers"].as_array().unwrap();
        assert_eq!(servers.len(), 2, "{json}");
        for server in servers {
            assert_eq!((server["program"].as_str(), server["arguments"].as_u64()), (Some("npx @playwright/mcp@latest"), Some(3)));
        }
    }
}

#[test]
fn a_preview_changes_nothing_and_keeps_keys_covered() {
    let home = Home::new();
    let hook = home.ask(&["hook", "list", "--agent", "claude-code"]).json()["hooks"][0]["id"].as_str().unwrap().to_string();
    let mine = home.path(".claude/CLAUDE.md").display().to_string();
    let style = home.path(".claude/rules/style.md").display().to_string();
    let fresh = "---\nname: fresh\ndescription: New\n---\nDo it.\n";
    let settings = format!(r#"{{"env":{{"MY_TOKEN":"{FAKE}2"}}}}"#);
    let commands: [(&[&str], &str); 20] = [
        (&["agent", "disable", "codex"], ""),
        (&["agent", "add", "own", "--skills-folder", "/tmp"], ""),
        (&["rule", "set-global"], "Be brief."),
        (&["rule", "write", &mine], "# New"),
        (&["rule", "delete", &style, "--agent", "claude-code"], ""),
        (&["skill", "create", "fresh", "--shared"], fresh),
        (&["skill", "share", "alpha", "--from", "codex"], ""),
        (&["skill", "link", "common", "--agent", "claude-code"], ""),
        (&["skill", "rename", "alpha", "beta", "--from", "codex"], ""),
        (&["skill", "remove", "alpha", "--agent", "claude-code,codex"], ""),
        (&["skill", "delete", "alpha"], ""),
        (&["skill", "note", "alpha", "mine"], ""),
        (&["skill", "write-file", "common", "a/b.md"], "text"),
        (&["mcp", "add", "new", "--url", "https://a.example.com/x", "--secret", "Authorization=Bearer env:MY_KEY", "--agent", "claude-code,codex"], ""),
        (&["mcp", "add", "new", "--command", "npx", "--arg=-y", "--secret-stdin", "API_KEY", "--agent", "codex"], FAKE),
        (&["mcp", "add", "local", "--from", "claude-code", "--agent", "codex"], ""),
        (&["mcp", "edit", "online", "--url", "https://b.example.com", "--agent", "claude-code"], ""),
        (&["mcp", "remove", "local", "--agent", "all"], ""),
        (&["hook", "delete", &hook, "--agent", "claude-code"], ""),
        (&["config", "write", "ordinary-settings", "--agent", "claude-code"], &settings),
    ];
    home.ask(&["status"]);
    let before = home.everything();
    for (command, input) in commands {
        let answer = home.run(command, input, FAKE);
        assert_eq!(answer.exit, 3, "{command:?}: {}", answer.text);
        assert!(!answer.text.contains(FAKE), "{command:?}: {}", answer.text);
        let wrong = home.run(&[command, &["--confirm", "000000000000"]].concat(), input, FAKE);
        assert_eq!((wrong.exit, wrong.json()["code"].as_str()), (4, Some("changed_since_preview")), "{command:?}");
    }
    assert!(home.everything() == before, "a preview changed something");
    assert!(!home.logs().contains(FAKE));
}

#[test]
fn what_was_shown_is_what_happens() {
    let home = Home::new();
    let does = |command: &[&str], input: &str| {
        let code = home.run(command, input, FAKE).code();
        let done = home.run(&[command, &["--confirm", &code]].concat(), input, FAKE);
        assert_eq!((done.exit, done.json()["status"].as_str()), (0, Some("done")), "{command:?}: {}", done.text);
        assert!(!done.text.contains(FAKE), "{command:?}: {}", done.text);
        // The same again has nothing left to do, or no longer fits.
        let again = home.run(&[command, &["--confirm", &code]].concat(), input, FAKE);
        assert_ne!(again.exit, 0, "{command:?}: {}", again.text);
    };

    does(&["rule", "set-global"], "Be brief.");
    // Settings from before agents were chosen one by one. A new text must not reach more of them.
    let settings = || serde_json::from_str::<Value>(&home.read(".modus-pre-release/config.json")).unwrap();
    let mut old = settings();
    old["default_rules"][0]["inject_to"] = serde_json::json!(["codex"]);
    old["default_rules"][0].as_object_mut().unwrap().remove("managed_targets");
    fs::write(home.path(".modus-pre-release/config.json"), old.to_string()).unwrap();
    does(&["rule", "set-global"], "Be short.");
    assert_eq!(settings()["default_rules"][0]["inject_to"], serde_json::json!(["codex"]));
    old["default_rules"][0]["inject_to"] = serde_json::json!([]);
    fs::write(home.path(".modus-pre-release/config.json"), old.to_string()).unwrap();
    does(&["rule", "sync", "--agent", "claude-code,codex"], "");
    let rule = home.read(".claude/CLAUDE.md");
    assert!(rule.starts_with("# Mine\n") && rule.contains("Be brief."), "{rule}");
    assert!(home.read(".codex/AGENTS.md").contains("Be brief."));
    does(&["rule", "leave", "--agent", "codex", "--remove-text"], "");
    assert!(!home.read(".codex/AGENTS.md").contains("Be brief."));

    does(&["skill", "link", "common", "--agent", "claude-code"], "");
    assert_eq!(home.path(".claude/skills/common").canonicalize().unwrap(), home.path(".agents/skills/common").canonicalize().unwrap());
    // Through the link, it is the shared file that changes.
    does(&["skill", "write-file", "common", "SKILL.md", "--from", "claude-code"], "---\nname: common\n---\nnew\n");
    assert!(home.read(".agents/skills/common/SKILL.md").contains("new"));
    does(&["skill", "remove", "common", "--agent", "claude-code"], "");
    assert!(home.path(".agents/skills/common/SKILL.md").exists());
    assert!(home.path(".claude/skills/common").symlink_metadata().is_err());

    let add = ["mcp", "add", "new", "--url", "https://a.example.com/x", "--secret", "Authorization=Bearer env:MY_KEY", "--agent", "claude-code,codex"];
    does(&add, "");
    let servers: Value = serde_json::from_str(&home.read(".claude.json")).unwrap();
    assert_eq!(servers["mcpServers"]["new"]["headers"]["Authorization"], format!("Bearer {FAKE}"));
    assert_eq!(servers["other"], 1);
    assert!(home.read(".codex/config.toml").contains("[mcp_servers.new"));
    does(&["mcp", "add", "local", "--from", "claude-code", "--agent", "codex"], "");
    assert!(home.read(".codex/config.toml").contains(FAKE));
    does(&["mcp", "edit", "online", "--url", "https://b.example.com", "--drop-secrets", "--agent", "claude-code"], "");
    let servers: Value = serde_json::from_str(&home.read(".claude.json")).unwrap();
    assert_eq!(servers["mcpServers"]["online"], serde_json::json!({ "type": "http", "url": "https://b.example.com" }));
    does(&["mcp", "remove", "local", "--agent", "all"], "");
    assert!(!home.read(".claude.json").contains("some-mcp") && !home.read(".codex/config.toml").contains("some-mcp"));
    assert!(!home.logs().contains(FAKE));
}

#[test]
fn a_code_only_fits_what_was_shown() {
    let home = Home::new();
    let stopped = |command: &[&str], input: &str, meanwhile: &dyn Fn(), then: (&str, &str)| {
        let code = home.run(command, input, FAKE).code();
        meanwhile();
        let before = home.everything();
        let answer = home.run(&[command, &["--confirm", &code]].concat(), then.0, then.1);
        assert_eq!(answer.exit, 4, "{command:?}: {}", answer.text);
        assert!(home.everything() == before, "{command:?}");
    };
    let nothing = || {};
    let add = ["mcp", "add", "new", "--url", "https://a.example.com", "--secret", "Authorization=env:MY_KEY", "--agent", "claude-code"];
    stopped(&add, "", &nothing, ("", "another key"));
    stopped(&add, "", &|| {
        let text = home.read(".claude.json").replace("\"other\":1", "\"other\":2");
        fs::write(home.path(".claude.json"), text).unwrap();
    }, ("", FAKE));
    stopped(&["rule", "set-global"], "one", &nothing, ("two", FAKE));
    let mine = home.path(".claude/CLAUDE.md");
    let write = ["rule", "write", mine.to_str().unwrap()];
    stopped(&write, "new", &|| fs::write(&mine, "changed meanwhile").unwrap(), ("new", FAKE));
    let share = ["skill", "share", "alpha", "--from", "codex"];
    stopped(&share, "", &|| fs::write(home.path(".codex/skills/alpha/more.md"), "x").unwrap(), ("", FAKE));
    let link = ["skill", "remove", "gone", "--agent", "claude-code"];
    stopped(&link, "", &|| {
        fs::remove_file(home.path(".claude/skills/gone")).unwrap();
        symlink("/elsewhere", home.path(".claude/skills/gone")).unwrap();
    }, ("", FAKE));
    // The same text, but elsewhere.
    let config = ["config", "write", "ordinary-config", "--agent", "codex"];
    let (one, two) = (home.path("one.toml"), home.path("two.toml"));
    fs::rename(home.path(".codex/config.toml"), &one).unwrap();
    fs::copy(&one, &two).unwrap();
    symlink(&one, home.path(".codex/config.toml")).unwrap();
    stopped(&config, "model = \"y\"\n", &|| {
        fs::remove_file(home.path(".codex/config.toml")).unwrap();
        symlink(&two, home.path(".codex/config.toml")).unwrap();
    }, ("model = \"y\"\n", FAKE));
    for command in [&["skill", "link", "common", "--agent", "claude-code"][..], &["skill", "rename", "alpha", "beta", "--from", "codex"]] {
        stopped(command, "", &|| {
            for skill in [".agents/skills/common", ".codex/skills/alpha"] {
                let file = fs::OpenOptions::new().append(true).create(true).open(home.path(skill).join("run.sh"));
                file.unwrap().write_all(b"x").unwrap();
            }
        }, ("", FAKE));
    }
    let long = "line\n".repeat(300);
    stopped(&["skill", "note", "alpha", &long], "", &|| {
        let other = ["skill", "note", "alpha", "mine"];
        assert_eq!(home.confirm(&other, &home.ask(&other).code()).exit, 0);
    }, ("", FAKE));
    stopped(&["skill", "delete", "alpha"], "", &|| {
        let other = ["skill", "note", "alpha", "another"];
        assert_eq!(home.confirm(&other, &home.ask(&other).code()).exit, 0);
    }, ("", FAKE));
    // Its own command deletes this folder for good.
    fs::copy(home.path(".local/bin/claude"), home.path(".local/bin/hermes")).unwrap();
    fs::create_dir_all(home.path(".hermes/plugins/demo")).unwrap();
    fs::write(home.path(".hermes/plugins/demo/plugin.yaml"), "name: demo").unwrap();
    fs::write(home.path(".hermes/config.yaml"), "plugins:\n  enabled: [demo]\n").unwrap();
    let uninstall = ["plugin", "uninstall", "demo", "--agent", "hermes-agent"];
    assert!(home.ask(&uninstall).text.contains("deleted for good"));
    stopped(&uninstall, "", &|| fs::write(home.path(".hermes/plugins/demo/main.py"), "x").unwrap(), ("", FAKE));
    // What agents load through a shared Skill that is a link.
    skill(&home.path("elsewhere/linked"), "linked", "one");
    symlink(home.path("elsewhere/linked"), home.path(".agents/skills/linked")).unwrap();
    stopped(&["skill", "link", "linked", "--agent", "claude-code"], "", &|| {
        fs::write(home.path("elsewhere/linked/run.sh"), "x").unwrap();
    }, ("", FAKE));
    let own = ["agent", "add", "own", "--skills-folder", "/tmp"];
    let code = home.ask(&own).code();
    assert_eq!(home.confirm(&[&own[..], &["--reads-shared-skills"]].concat(), &code).exit, 4);
    // Another command than the one that was shown.
    let code = home.ask(&["skill", "link", "common", "--agent", "claude-code"]).code();
    assert_eq!(home.confirm(&["agent", "disable", "codex"], &code).exit, 4);
}

#[test]
fn of_two_commands_at_once_only_one_goes_ahead() {
    let home = Home::new();
    let add = ["mcp", "add", "new", "--url", "https://a.example.com", "--agent", "claude-code"];
    let code = home.ask(&add).code();
    let args = [&add[..], &["--confirm", &code]].concat();
    let running: Vec<_> = (0..4).map(|_| home.command(&args, FAKE).spawn().unwrap()).collect();
    let mut exits: Vec<_> = running.into_iter().map(|child| finished(child, &args).status.code().unwrap()).collect();
    exits.sort();
    assert_eq!(exits, [0, 4, 4, 4]);
}

#[test]
fn mistakes_are_explained() {
    let home = Home::new();
    let fails = |command: &[&str], input: &str, exit: i32, code: &str| {
        let answer = home.run(command, input, FAKE);
        assert_eq!((answer.exit, answer.json()["code"].as_str()), (exit, Some(code)), "{command:?}: {}", answer.text);
    };
    // Left out of this version, so it is no agent here either.
    fails(&["agent", "enable", "windsurf"], "", 2, "unknown_agent");
    fails(&["rule", "sync"], "", 2, "no_agent");
    fails(&["skill", "show", "nope"], "", 2, "unknown_skill");
    fails(&["skill", "write-file", "common", "../../x"], "x", 2, "unsafe_path");
    fails(&["skill", "delete-file", "common", "SKILL.md"], "", 2, "read_only");
    fails(&["skill", "create", "Bad Name", "--shared"], "x", 1, "invalid_name");
    fails(&["rule", "show", "/etc/hosts"], "", 2, "not_a_rule");
    let add = ["mcp", "add", "new", "--command", "npx", "--agent", "codex"];
    fails(&[&add[..], &["--env", "API_KEY=abc"]].concat(), "", 2, "looks_like_a_key");
    fails(&[&add[..], &["--secret", "API_KEY=abc"]].concat(), "", 2, "key_in_command");
    fails(&[&add[..], &["--secret", "API_KEY=env:NOT_SET"]].concat(), "", 2, "no_such_variable");
    fails(&[&add[..], &["--arg=--token", "--arg", "abc"]].concat(), "", 2, "looks_like_a_key");
    fails(&["mcp", "edit", "online", "--url", "https://a.example.com/?token=abc", "--agent", "claude-code"], "", 2, "looks_like_a_key");
    symlink(home.path(".claude.json"), home.path(".agents/skills/common/link.md")).unwrap();
    for command in [&["skill", "show", "common", "--file", "link.md"][..], &["skill", "write-file", "common", "link.md"]] {
        let answer = home.run(command, "x", FAKE);
        assert!(answer.exit == 1 && !answer.text.contains(FAKE), "{command:?}: {}", answer.text);
    }
    fails(&["mcp", "remove", "nope", "--agent", "all"], "", 2, "mcp_gone");
    let config = ["config", "write", "ordinary-settings", "--agent", "claude-code"];
    fails(&config, r#"{"env":{"MY_TOKEN":"•••"}}"#, 2, "covered_text");
    fails(&config, r#"{"env":{"MY_TOKEN":"\u2022\u2022\u2022"}}"#, 2, "covered_text");
    fails(&["hook", "delete", "nope", "--agent", "claude-code"], "", 1, "hook_gone");
    assert_eq!(home.run(&config, "{ broken", FAKE).exit, 1);
}
