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

    /// Previews a change, makes it, and checks that it cannot be made twice.
    fn does(&self, command: &[&str], input: &str) {
        let code = self.run(command, input, FAKE).code();
        let confirmed = [command, &["--confirm", &code]].concat();
        let done = self.run(&confirmed, input, FAKE);
        assert_eq!((done.exit, done.json()["status"].as_str()), (0, Some("done")), "{command:?}: {}", done.text);
        assert!(!done.text.contains(FAKE), "{command:?}: {}", done.text);
        // The same again has nothing left to do, or no longer fits.
        let again = self.run(&confirmed, input, FAKE);
        assert_ne!(again.exit, 0, "{command:?}: {}", again.text);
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
    let does = |command: &[&str], input: &str| home.does(command, input);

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
    let done: Vec<_> = running.into_iter().map(|child| finished(child, &args)).collect();
    let went_ahead = done.iter().filter(|output| output.status.code() == Some(0)).count();
    // On a slow Mac the last ones may give up waiting for their turn. They have changed nothing either.
    let held_back = done.iter().filter(|output| {
        output.status.code() == Some(4) || String::from_utf8_lossy(&output.stdout).contains(r#""code": "busy""#)
    });
    assert_eq!((went_ahead, held_back.count()), (1, 3), "{done:?}");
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

/// Hermes Agent with the members `coder` and `writer`, OpenClaw with `main` and `helper`.
fn with_members() -> Home {
    let home = Home::new();
    for program in ["hermes", "openclaw"] {
        let path = home.path(&format!(".local/bin/{program}"));
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    for folder in [".hermes", ".hermes/profiles/coder", ".hermes/profiles/writer", ".openclaw/workspace", ".openclaw/workspace-helper"] {
        fs::create_dir_all(home.path(folder)).unwrap();
        fs::write(home.path(folder).join("SOUL.md"), "me").unwrap();
    }
    fs::write(home.path(".openclaw/openclaw.json"), r#"{"agents":{"list":[{"id":"main"},{"id":"helper"}]}}"#).unwrap();
    home
}

#[test]
fn a_command_changes_only_the_member_it_names() {
    let home = with_members();
    let text = "---\nname: fresh\ndescription: Test\n---\nDo it.\n";
    let places = [
        ("hermes-agent", ".hermes/skills"),
        ("hermes-agent:coder", ".hermes/profiles/coder/skills"),
        ("openclaw", ".openclaw/skills"),
        ("openclaw:main", ".openclaw/workspace/skills"),
        ("openclaw:helper", ".openclaw/workspace-helper/skills"),
    ];
    for (at, (agent, _)) in places.iter().enumerate() {
        home.does(&["skill", "create", "fresh", "--agent", agent], text);
        let there: Vec<_> = places.iter().filter(|(_, folder)| home.path(folder).join("fresh").exists()).map(|place| place.0).collect();
        assert_eq!(there, places[..=at].iter().map(|place| place.0).collect::<Vec<_>>());
    }
    assert!(!home.path(".hermes/profiles/writer/skills").exists());

    // Each of them has its own text, and a change stays where it was made.
    home.does(&["skill", "write-file", "fresh", "SKILL.md", "--from", "hermes-agent:coder"], &format!("{text}coder\n"));
    assert!(home.read(".hermes/profiles/coder/skills/fresh/SKILL.md").contains("coder"));
    assert_eq!(home.read(".hermes/skills/fresh/SKILL.md"), text);

    // What a command without a member would remove is what it always was.
    let paths = |args: &[&str]| {
        let plan = home.ask(args);
        plan.code();
        plan.json()["changes"].as_array().unwrap().iter().map(|step| step["target"].as_str().unwrap().replace(&home.path("").display().to_string(), "")).collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(paths(&["skill", "remove", "fresh", "--agent", "hermes-agent"]), [".hermes/skills/fresh"].map(String::from).into());
    assert_eq!(paths(&["skill", "remove", "fresh", "--agent", "hermes-agent:coder"]), [".hermes/profiles/coder/skills/fresh"].map(String::from).into());
    assert_eq!(paths(&["skill", "delete", "fresh"]), [".hermes/skills/fresh", ".openclaw/skills/fresh"].map(String::from).into());
}

#[test]
fn a_skill_only_a_member_has_is_never_picked_for_the_agent() {
    let home = with_members();
    skill(&home.path(".hermes/profiles/coder/skills/own"), "own", "x");
    for args in [&["skill", "delete", "own"][..], &["skill", "rename", "own", "other"], &["skill", "write-file", "own", "a.md"]] {
        let answer = home.run(args, "x", FAKE);
        assert!(answer.exit != 0 && answer.exit != 3 && answer.text.contains("hermes-agent:coder"), "{}", answer.text);
    }
    assert!(home.ask(&["skill", "list", "--agent", "hermes-agent:coder"]).text.contains("own"));
    assert!(!home.ask(&["skill", "list", "--agent", "hermes-agent"]).text.contains("own"));

    // From one member to the agent and to the other member, as a copy.
    home.does(&["skill", "copy", "own", "--from", "hermes-agent:coder", "--agent", "hermes-agent,hermes-agent:writer"], "");
    for folder in [".hermes/skills/own", ".hermes/profiles/writer/skills/own"] {
        assert!(home.path(folder).join("SKILL.md").is_file() && !home.path(folder).is_symlink());
    }
    // OpenClaw may be set to use certain Skills only, and a folder it shares with other agents is only looked at.
    fs::write(home.path(".openclaw/openclaw.json"), r#"{"agents":{"defaults":{"skills":["common"]},"list":[{"id":"main"},{"id":"helper","skills":["own"]}]}}"#).unwrap();
    for (agent, noted) in [("openclaw:main", true), ("openclaw:helper", false)] {
        let plan = home.ask(&["skill", "copy", "own", "--from", "hermes-agent:coder", "--agent", agent]);
        assert_eq!((plan.exit, plan.text.contains("only uses the Skills its settings name")), (3, noted), "{}", plan.text);
    }
    skill(&home.path(".openclaw/workspace/.agents/skills/seen"), "seen", "x");
    assert!(home.ask(&["skill", "list", "--agent", "openclaw:main"]).text.contains("seen"));
    assert!(home.ask(&["skill", "remove", "seen", "--agent", "openclaw:main"]).exit != 3);
    assert!(home.ask(&["agent", "list"]).text.contains("openclaw:helper"));

    // From the folder all of them read, and from one that Modus only looks at.
    skill(&home.path(".openclaw/skills/public"), "public", "x");
    for (name, from) in [("public", "openclaw"), ("seen", "openclaw:main")] {
        home.does(&["skill", "copy", name, "--from", from, "--agent", "openclaw:helper"], "");
    }
    assert_eq!(home.ask(&["skill", "list", "--agent", "all:main"]).json()["code"], "unknown_agent");

    // Who loses the shared one: a link that leads nowhere is no copy, a folder is.
    fs::create_dir_all(home.path(".openclaw/workspace/skills")).unwrap();
    symlink(home.path("nowhere"), home.path(".openclaw/workspace/skills/common")).unwrap();
    skill(&home.path(".openclaw/workspace-helper/skills/common"), "common", "own");
    let plan = home.ask(&["skill", "delete", "common"]).text;
    assert!(plan.contains("OpenClaw · main") && !plan.contains("OpenClaw · helper"), "{plan}");

    // A link to the shared folder goes away alone.
    home.does(&["skill", "link", "common", "--agent", "hermes-agent:coder"], "");
    assert!(home.path(".hermes/profiles/coder/skills/common").is_symlink() && !home.path(".hermes/skills/common").exists());
    home.does(&["skill", "remove", "common", "--agent", "hermes-agent:coder"], "");
    assert!(home.path(".agents/skills/common/SKILL.md").exists() && home.path(".hermes/profiles/coder/skills/common").symlink_metadata().is_err());
}

#[test]
fn a_member_that_borrows_a_folder_or_is_gone_is_not_changed() {
    let home = with_members();
    fs::create_dir_all(home.path(".hermes/skills")).unwrap();
    symlink(home.path(".hermes/skills"), home.path(".hermes/profiles/coder/skills")).unwrap();
    let text = "---\nname: fresh\ndescription: Test\n---\nDo it.\n";
    for (agent, why) in [("hermes-agent:coder", "member_linked"), ("hermes-agent:nobody", "unknown_agent")] {
        let answer = home.run(&["skill", "create", "fresh", "--agent", agent], text, FAKE);
        assert_eq!(answer.json()["code"], why, "{}", answer.text);
    }
    assert!(fs::read_dir(home.path(".hermes/skills")).unwrap().next().is_none());
    // A workspace can lead to the folder that all agents of OpenClaw read. That is theirs, as ever.
    fs::write(home.path(".openclaw/openclaw.json"), r#"{"agents":{"list":[{"id":"main","workspace":"~/.openclaw"},{"id":"helper"}]}}"#).unwrap();
    skill(&home.path(".openclaw/skills/public"), "public", "x");
    fs::create_dir_all(home.path(".openclaw/workspace-helper")).unwrap();
    symlink(home.path(".openclaw/skills"), home.path(".openclaw/workspace-helper/skills")).unwrap();
    for agent in ["openclaw:main", "openclaw:helper"] {
        assert_eq!(home.ask(&["skill", "remove", "public", "--agent", agent]).json()["code"], "member_linked");
    }
    for command in [&["skill", "write-file", "public", "a.md"][..], &["skill", "rename", "public", "other"], &["skill", "delete-file", "public", "a.md"]] {
        let answer = home.run(&[command, &["--from", "openclaw:main"]].concat(), "x", FAKE);
        assert_eq!(answer.json()["code"], "member_linked", "{command:?}: {}", answer.text);
    }
    home.does(&["skill", "write-file", "public", "a.md", "--from", "openclaw"], "x");
    // The member was there for the preview and is gone for the change.
    let args = ["skill", "create", "fresh", "--agent", "hermes-agent:writer"];
    let code = home.run(&args, text, FAKE).code();
    fs::remove_dir_all(home.path(".hermes/profiles/writer")).unwrap();
    let answer = home.run(&[&args[..], &["--confirm", &code]].concat(), text, FAKE);
    assert!(answer.exit != 0, "{}", answer.text);
    assert!(!home.path(".hermes/profiles/writer").exists() && !home.path(".hermes/skills/fresh").exists());
}

#[test]
fn only_chosen_members_get_the_global_rule() {
    let home = with_members();
    let soul = |who: &str| home.read(&if who.is_empty() { ".hermes/SOUL.md".into() } else { format!(".hermes/profiles/{who}/SOUL.md") });
    home.does(&["rule", "set-global"], "Be kind.");
    home.does(&["rule", "leave", "--agent", "all"], "");
    home.does(&["rule", "join", "--agent", "hermes-agent:coder"], "");
    assert_eq!(soul("coder"), "me");
    // Nobody but the chosen member, although the default one has stopped.
    home.does(&["rule", "sync", "--agent", "all"], "");
    assert!(soul("coder").starts_with("me\n") && soul("coder").contains("Be kind."));
    assert_eq!([soul(""), soul("writer")], ["me", "me"]);
    assert!(!home.path(".openclaw/workspace/AGENTS.md").exists());

    // A new text is out of date for it alone, and no outside edit.
    home.does(&["rule", "set-global"], "Be brave.");
    let check = home.ask(&["check"]).json();
    let rules = check["problems"].as_array().unwrap().iter().filter(|problem| problem["kind"] == "rule");
    assert_eq!(rules.map(|problem| problem["toolIds"][0].as_str().unwrap()).collect::<Vec<_>>(), ["hermes-agent:coder"]);
    let plan = home.ask(&["rule", "sync", "--agent", "hermes-agent:coder"]);
    assert!(plan.exit == 3 && !plan.text.contains("outside Modus"), "{}", plan.text);
    home.does(&["rule", "sync", "--agent", "hermes-agent:coder"], "");
    assert!(soul("coder").contains("Be brave.") && !soul("coder").contains("Be kind."));

    // What was changed by hand stays when the text is to go.
    let mine = soul("coder").replace("Be brave.", "Be mine.");
    fs::write(home.path(".hermes/profiles/coder/SOUL.md"), &mine).unwrap();
    assert_eq!(home.ask(&["rule", "leave", "--remove-text", "--agent", "hermes-agent:coder"]).json()["code"], "rule_changed_block");
    assert_eq!(soul("coder"), mine);
    home.does(&["rule", "sync", "--agent", "hermes-agent:coder"], "");

    // `all` does not take the rule from members, and says so.
    home.does(&["rule", "join", "--agent", "hermes-agent"], "");
    let plan = home.ask(&["rule", "leave", "--agent", "all"]);
    assert!(plan.text.contains("still get the global rule") && plan.text.contains("hermes-agent:coder"), "{}", plan.text);
    home.does(&["rule", "leave", "--remove-text", "--agent", "hermes-agent:coder"], "");
    assert_eq!(soul("coder").trim(), "me");
    let diff = home.ask(&["rule", "diff"]).text;
    assert!(!diff.contains("coder"), "{diff}");
}

#[test]
fn the_rule_file_of_a_member_has_one_owner() {
    let home = with_members();
    home.does(&["rule", "set-global"], "Be kind.");
    let code = |args: &[&str]| home.ask(args).json()["code"].clone();
    // The file of the first OpenClaw agent is the one Modus has always written for OpenClaw.
    assert_eq!(code(&["rule", "join", "--agent", "openclaw:main"]), "rule_member_is_default");
    // The folder of another one can be a project, so nothing is created there.
    assert_eq!(code(&["rule", "join", "--agent", "openclaw:helper"]), "rule_member_file_missing");
    let file = ".openclaw/workspace-helper/AGENTS.md";
    fs::write(home.path(file), "project\n").unwrap();
    home.does(&["rule", "join", "--agent", "openclaw:helper"], "");
    home.does(&["rule", "sync", "--agent", "openclaw:helper"], "");
    assert!(home.read(file).starts_with("project\n") && home.read(file).contains("Be kind."));
    assert!(!home.path(".openclaw/workspace/AGENTS.md").exists());

    // The user sent the rule of the agent to the file of a member, so the member is done with it.
    let coder = home.path(".hermes/profiles/coder/SOUL.md").display().to_string();
    home.does(&["rule", "target", "--agent", "hermes-agent", &coder], "");
    assert_eq!(code(&["rule", "join", "--agent", "hermes-agent:coder"]), "rule_member_with_agent");
    home.does(&["rule", "target", "--agent", "hermes-agent", "--reset"], "");

    // A file that leads to that of another member is not written through.
    fs::remove_file(home.path(".hermes/profiles/writer/SOUL.md")).unwrap();
    symlink(&coder, home.path(".hermes/profiles/writer/SOUL.md")).unwrap();
    assert_eq!(code(&["rule", "join", "--agent", "hermes-agent:writer"]), "rule_unsafe_path");

    // The member was there for the preview and is gone for the change. Its place in the list stays.
    home.does(&["rule", "join", "--agent", "hermes-agent:coder"], "");
    let args = ["rule", "sync", "--agent", "hermes-agent:coder"];
    let agreed = home.ask(&args).code();
    fs::remove_dir_all(home.path(".hermes/profiles/coder")).unwrap();
    assert!(home.ask(&[&args[..], &["--confirm", &agreed]].concat()).exit != 0);
    assert_eq!(home.read(".hermes/SOUL.md"), "me");
    assert!(!home.path(".hermes/profiles/coder").exists());
    fs::create_dir_all(home.path(".hermes/profiles/coder")).unwrap();
    fs::write(home.path(".hermes/profiles/coder/SOUL.md"), "back").unwrap();
    home.does(&args, "");
    assert!(home.read(".hermes/profiles/coder/SOUL.md").contains("Be kind."));
}

#[test]
fn settings_of_one_member_stay_its_own() {
    let home = with_members();
    let config = |who: &str| fs::read_to_string(home.path(&format!(".hermes/{who}config.yaml"))).unwrap_or_default();
    for who in ["", "profiles/coder/", "profiles/writer/"] {
        fs::write(home.path(&format!(".hermes/{who}config.yaml")), format!("# {who}\nmodel: x\n")).unwrap();
    }
    let writer = config("profiles/writer/");
    home.does(&["mcp", "add", "docs", "--url", "https://a.example/mcp", "--agent", "hermes-agent,hermes-agent:coder"], "");
    assert!(config("").contains("a.example") && config("profiles/coder/").contains("a.example"));
    home.does(&["mcp", "edit", "docs", "--url", "https://b.example/mcp", "--agent", "hermes-agent:coder"], "");
    assert!(config("").contains("a.example") && config("profiles/coder/").contains("b.example"));
    let list = home.ask(&["mcp", "list"]).json();
    let owners: Vec<_> = list["servers"].as_array().unwrap().iter().filter(|server| server["name"] == "docs").map(|server| server["agent"].as_str().unwrap()).collect();
    assert_eq!(owners, ["hermes-agent", "hermes-agent:coder"]);
    // `all` is what it always was.
    home.does(&["mcp", "remove", "docs", "--agent", "all"], "");
    assert!(!config("").contains("docs") && config("profiles/coder/").contains("b.example"));
    let gone = home.ask(&["mcp", "remove", "docs", "--agent", "hermes-agent"]);
    assert_eq!(gone.json()["code"], "mcp_gone", "{}", gone.text);

    let files = home.ask(&["config", "list", "--agent", "hermes-agent:coder"]).json();
    let id = files["files"][0]["id"].as_str().unwrap().to_string();
    home.does(&["config", "write", &id, "--agent", "hermes-agent:coder"], "model: y\n");
    assert_eq!(config("profiles/coder/"), "model: y\n");
    assert!(config("").contains("model: x"));
    assert_eq!(config("profiles/writer/"), writer);

    // What all agents of OpenClaw share is changed for OpenClaw.
    for args in [&["mcp", "add", "docs", "--url", "https://a.example/mcp", "--agent", "openclaw:main"][..], &["config", "list", "--agent", "openclaw:main"], &["plugin", "list", "--agent", "openclaw:main"]] {
        assert_eq!(home.ask(args).json()["code"], "members_share", "{args:?}");
    }
    // Settings that lead to those of another member are only shown.
    fs::remove_file(home.path(".hermes/profiles/writer/config.yaml")).unwrap();
    symlink(home.path(".hermes/config.yaml"), home.path(".hermes/profiles/writer/config.yaml")).unwrap();
    let before = config("");
    for args in [&["mcp", "add", "docs", "--url", "https://a.example/mcp", "--agent", "hermes-agent:writer"][..], &["config", "write", &id, "--agent", "hermes-agent:writer"]] {
        let answer = home.run(args, "model: z\n", FAKE);
        assert!(answer.exit != 0 && answer.exit != 3, "{}", answer.text);
    }
    assert_eq!(config(""), before);
    assert_eq!(home.ask(&["config", "list", "--agent", "hermes-agent:writer"]).json()["files"][0]["editable"], false);
}

#[test]
fn a_plugin_is_removed_from_the_member_it_was_shown_for() {
    let home = with_members();
    for who in ["", "profiles/coder/"] {
        let folder = home.path(&format!(".hermes/{who}plugins/notes"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("plugin.yaml"), "name: notes\n").unwrap();
        fs::write(home.path(&format!(".hermes/{who}config.yaml")), "plugins:\n  enabled: [notes]\n").unwrap();
    }
    // Stands for the real one: `-p` names the profile, and `default` is the main folder.
    let program = "#!/bin/sh\necho \"$@\" >> \"$HOME/ran\"\n[ \"$2\" = default ] && at=\"$HOME/.hermes\" || at=\"$HOME/.hermes/profiles/$2\"\n[ \"$3 $4\" = 'plugins remove' ] && rm -r \"$at/plugins/$5\"\n";
    fs::write(home.path(".local/bin/hermes"), program).unwrap();
    let listed = home.ask(&["plugin", "list"]).json();
    let owners: Vec<_> = listed["plugins"].as_array().unwrap().iter().filter(|plugin| plugin["name"] == "notes").map(|plugin| plugin["agent"].as_str().unwrap()).collect();
    assert_eq!(owners, ["hermes-agent", "hermes-agent:coder"]);
    home.does(&["plugin", "uninstall", "notes", "--agent", "hermes-agent:coder"], "");
    assert!(home.path(".hermes/plugins/notes").exists() && !home.path(".hermes/profiles/coder/plugins/notes").exists());
    assert_eq!(home.ask(&["plugin", "uninstall", "notes", "--agent", "hermes-agent:coder"]).json()["code"], "not_installed");
    home.does(&["plugin", "uninstall", "notes", "--agent", "hermes-agent"], "");
    assert!(!home.path(".hermes/plugins/notes").exists());
    assert_eq!(home.read("ran"), "-p coder plugins remove notes\n-p default plugins remove notes\n");
}

#[test]
fn hooks_and_skills_are_shown_for_one_member() {
    let home = with_members();
    let hook = "---\nname: x\nmetadata: {\"openclaw\":{\"events\":[\"command:new\"]}}\n---\n";
    for folder in [".openclaw/hooks/common", ".openclaw/workspace-helper/hooks/mine"] {
        fs::create_dir_all(home.path(folder)).unwrap();
        fs::write(home.path(folder).join("HOOK.md"), hook).unwrap();
    }
    skill(&home.path(".openclaw/skills/public"), "public", "x");
    skill(&home.path(".openclaw/workspace-helper/skills/public"), "public", "own");
    skill(&home.path(".openclaw/workspace-helper/skills/other"), "other", "x");
    fs::write(home.path(".openclaw/openclaw.json"), r#"{"agents":{"list":[{"id":"main"},{"id":"helper","skills":["public"]}]}}"#).unwrap();
    let show = |who: &str| home.ask(&["agent", "show", who]).json()["loads"].clone();
    let names = |items: &serde_json::Value, key: &str| items.as_array().unwrap().iter().map(|item| item[key].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names(&show("openclaw:main")["hooks"], "command"), ["common"]);
    let helper = show("openclaw:helper");
    assert_eq!(names(&helper["hooks"], "command"), ["common", "mine"]);
    let state = |name: &str, folder: &str| {
        let skills = helper["skills"].as_array().unwrap();
        let found = skills.iter().find(|skill| skill["name"] == name && skill["path"].as_str().unwrap().contains(folder));
        found.map(|skill| (skill["state"].as_str().unwrap().to_string(), skill["reason"].as_str().unwrap_or_default().to_string())).unwrap()
    };
    assert_ne!(state("public", "workspace-helper").0, "blocked");
    assert_eq!(state("public", ".openclaw/skills").0, "blocked");
    assert_eq!(state("other", "workspace-helper"), ("blocked".into(), "not_allowed".into()));

    // The shared hook is changed for OpenClaw, its own one goes for the member alone.
    let id = |name: &str| {
        let hooks = helper["hooks"].as_array().unwrap();
        hooks.iter().find(|hook| hook["command"] == name).unwrap()["id"].as_str().unwrap().to_string()
    };
    for (name, agent, shared) in [("common", "openclaw:helper", true), ("common", "openclaw", false), ("mine", "openclaw:helper", false)] {
        let plan = home.ask(&["hook", "delete", &id(name), "--agent", agent]);
        assert_eq!((plan.exit == 3, plan.text.contains("members_share")), (!shared, shared), "{}", plan.text);
    }
}

#[test]
fn a_member_never_reaches_what_belongs_to_another() {
    let home = with_members();
    let at = |path: &str| home.path(path).display().to_string();
    // The global rule of the agent goes to a file of `coder`, which is no business of `writer`.
    home.does(&["rule", "set-global"], "Be kind.");
    let coder = at(".hermes/profiles/coder/SOUL.md");
    home.does(&["rule", "target", "--agent", "hermes-agent", &coder], "");
    let answer = home.run(&["rule", "write", &coder, "--agent", "hermes-agent:writer"], "mine", FAKE);
    assert!(answer.exit != 0 && answer.exit != 3, "{}", answer.text);
    let loads = home.ask(&["agent", "show", "hermes-agent:writer"]).json()["loads"].to_string();
    assert!(!loads.contains("profiles/coder"), "{loads}");

    // One settings file for two members, outside of both.
    fs::write(home.path("shared.yaml"), "model: x\n").unwrap();
    for who in ["coder", "writer"] {
        symlink(home.path("shared.yaml"), home.path(&format!(".hermes/profiles/{who}/config.yaml"))).unwrap();
    }
    let add = |who: &str| home.ask(&["mcp", "add", "docs", "--url", "https://a.example/mcp", "--agent", who]);
    assert_ne!(add("hermes-agent:writer").exit, 3);
    let list = |who: &str| home.ask(&["config", "list", "--agent", who]).json()["files"][0]["editable"].clone();
    assert_eq!([list("hermes-agent:coder"), list("hermes-agent:writer")], [true, false]);

    // Two whole profiles in one folder outside, where the settings file is still to be made.
    fs::create_dir(home.path("outside")).unwrap();
    fs::write(home.path("outside/profile.yaml"), "x: 1\n").unwrap();
    for who in ["coder", "writer"] {
        fs::remove_dir_all(home.path(&format!(".hermes/profiles/{who}"))).unwrap();
        symlink(home.path("outside"), home.path(&format!(".hermes/profiles/{who}"))).unwrap();
    }
    assert_ne!(add("hermes-agent:writer").exit, 3);
    assert_eq!(add("hermes-agent:coder").exit, 3);
}

#[test]
fn an_openclaw_member_shows_its_rules_and_what_all_share() {
    let home = with_members();
    fs::write(home.path(".openclaw/workspace-helper/AGENTS.md"), "helper").unwrap();
    fs::write(home.path(".openclaw/workspace/AGENTS.md"), "main").unwrap();
    let settings = r#"{"agents":{"list":[{"id":"main"},{"id":"helper"},{"id":"root","workspace":"~/.openclaw"}]},"mcp":{"servers":{"docs":{"command":"x"}}}}"#;
    fs::write(home.path(".openclaw/openclaw.json"), settings).unwrap();
    fs::create_dir_all(home.path(".openclaw/hooks/common")).unwrap();
    fs::write(home.path(".openclaw/hooks/common/HOOK.md"), "---\nname: x\nmetadata: {\"openclaw\":{\"events\":[\"command:new\"]}}\n---\n").unwrap();
    let show = |who: &str| home.ask(&["agent", "show", who]).json()["loads"].clone();
    let helper = show("openclaw:helper");
    let rules = helper["rules"].to_string();
    assert!(rules.contains("workspace-helper/AGENTS.md") && !rules.contains("workspace/AGENTS.md"), "{helper}");
    assert!(helper["mcp"].to_string().contains("docs"), "{helper}");
    // Its own rule file can be changed in its name.
    let file = home.path(".openclaw/workspace-helper/AGENTS.md").display().to_string();
    home.does(&["rule", "write", &file, "--agent", "openclaw:helper"], "new");
    assert_eq!(home.read(".openclaw/workspace-helper/AGENTS.md").trim(), "new");

    // A workspace inside that of another agent is still its own.
    fs::create_dir(home.path(".openclaw/workspace/nested")).unwrap();
    fs::write(home.path(".openclaw/workspace/nested/AGENTS.md"), "nested").unwrap();
    fs::write(home.path(".openclaw/openclaw.json"), settings.replace(r#"{"id":"helper"}"#, r#"{"id":"helper"},{"id":"nested","workspace":"~/.openclaw/workspace/nested"}"#)).unwrap();
    let nested = home.path(".openclaw/workspace/nested/AGENTS.md").display().to_string();
    let answer = home.run(&["rule", "write", &nested, "--agent", "openclaw:main"], "x", FAKE);
    assert!(answer.exit != 0 && answer.exit != 3, "{}", answer.text);
    assert_eq!(home.run(&["rule", "write", &nested, "--agent", "openclaw:nested"], "x", FAKE).exit, 3);

    // The folder of this one is that of OpenClaw itself, which makes the shared hooks no less shared.
    let hook = show("openclaw:root")["hooks"][0]["id"].as_str().unwrap().to_string();
    let plan = home.ask(&["hook", "delete", &hook, "--agent", "openclaw:root"]);
    assert_eq!(plan.json()["code"], "members_share", "{}", plan.text);
}
