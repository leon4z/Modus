// Purpose: Check what adding and removing an MCP server writes for every built-in tool.
use super::*;
use crate::adapters::ToolCapabilityFormat;
use crate::platform::tool_capabilities::effective_capabilities::resolve_effective_capabilities;
use serde_json::json;

const TOOLS: [&str; 21] = [
    "antigravity-2",
    "claude-code",
    "codebuddy",
    "codex",
    "cursor",
    "deepseek-harness",
    "github-copilot",
    "hermes-agent",
    "kimi-code",
    "kiro",
    "minimax-code",
    "openclaw",
    "opencode",
    "pi-agent",
    "qoder",
    "qoder-cn",
    "trae",
    "trae-cn",
    "workbuddy",
    "workbuddy-ai",
    "zcode",
];

fn http() -> NewServer {
    serde_json::from_value(json!({
        "name": "web", "transport": "http", "url": "https://example.com/mcp",
        "headers": { "X-Key": "FAKE" },
    }))
    .unwrap()
}

fn stdio() -> NewServer {
    serde_json::from_value(json!({
        "name": "loc", "transport": "stdio", "command": "npx", "args": ["-y", "pkg"],
        "env": { "API_KEY": "FAKE" },
    }))
    .unwrap()
}

/// Every source a new entry can go to, with the tool it belongs to.
fn declared() -> Vec<(&'static str, ToolCapability)> {
    let registry = ToolRegistry::from_adapters_for_tests(crate::adapters::builtin_tool_adapters(
        Path::new("/tmp/modus-home"),
    ));
    let config = AppConfig::default();
    TOOLS
        .iter()
        .flat_map(|tool| {
            let adapter = registry
                .get_adapter(tool)
                .unwrap_or_else(|| panic!("{tool}"));
            let all = resolve_effective_capabilities(tool, &adapter.capabilities(), &config);
            let found: Vec<_> = all
                .into_iter()
                .filter(|capability| {
                    capability.kind == crate::adapters::ToolCapabilityKind::Mcp
                        && dialects::known(tool, &capability.id)
                        && !["launcher-mcp", "dsh-mcp-desktop", "shared-mcp-config"]
                            .contains(&capability.id.as_str())
                })
                .map(|capability| (*tool, capability))
                .collect();
            assert!(!found.is_empty(), "{tool}");
            found
        })
        .collect()
}

fn servers(capability: &ToolCapability, content: &str) -> Vec<String> {
    let parsed = mcp_sources::parse_mcp_source_content(capability, content).unwrap();
    assert!(!parsed.has_warnings, "{}", capability.id);
    let mut names: Vec<_> = parsed
        .servers
        .into_iter()
        .map(|server| server.name)
        .collect();
    names.sort();
    names
}

#[test]
fn every_tool_takes_new_entries_and_gives_them_back() {
    for (tool, capability) in declared() {
        let add = |content: &str, server: &NewServer| {
            let entry = dialects::entry(tool, &capability.id, server).unwrap();
            entries::insert(&capability, content, &server.name, &entry)
                .unwrap_or_else(|error| panic!("{tool} {}: {error}\n{content}", capability.id))
        };
        let first = add("", &http());
        let both = add(&first, &stdio());
        assert_eq!(servers(&capability, &both), ["loc", "web"], "{tool}");
        assert_eq!(
            entries::insert(
                &capability,
                &both,
                "web",
                &json!({ "url": "https://x.dev" })
            )
            .is_err(),
            true
        );
        let entry = dialects::entry(tool, &capability.id, &http()).unwrap();
        if capability.id != "dsh-mcp-home" {
            assert_eq!(
                entries::insert(&capability, &both, "web", &entry).unwrap_err(),
                entries::EXISTS
            );
        }
        assert_eq!(
            entries::remove(&capability, &both, "loc").unwrap(),
            first,
            "{tool}"
        );
        let none = entries::remove(&capability, &first, "web").unwrap();
        assert!(servers(&capability, &none).is_empty());
        // What is left can be added to again.
        assert_eq!(servers(&capability, &add(&none, &http())), ["web"]);
        if let Ok(folder) = std::env::var("MODUS_MCP_DUMP") {
            let folder = Path::new(&folder).join(tool);
            std::fs::create_dir_all(&folder).unwrap();
            let file = capability.source_path.split('#').next().unwrap();
            let file = Path::new(file).file_name().unwrap().to_str().unwrap();
            std::fs::write(folder.join(format!("{}__{file}", capability.id)), &both).unwrap();
        }
    }
}

#[test]
fn every_tool_takes_a_change_and_gives_a_server_to_others() {
    for (tool, capability) in declared() {
        let written = |server: &NewServer| {
            let entry = dialects::entry(tool, &capability.id, server).unwrap();
            let content = entries::insert(&capability, "", &server.name, &entry).unwrap();
            entries::read(&capability, &content, &server.name).unwrap()
        };
        let read = |entry: &Value, name: &str| {
            let (server, more) = dialects::read(name, entry).unwrap_or_else(|| panic!("{tool}: {entry}"));
            assert!(more.is_empty(), "{tool}: {more:?}");
            server
        };
        let (mut web, mut loc) = (written(&http()), written(&stdio()));
        let given = read(&web, "web");
        assert!((given.url, given.headers) == (http().url, http().headers), "{tool}");
        let given = read(&loc, "loc");
        assert!((given.args, given.env) == (stdio().args, stdio().env), "{tool}");

        let edit = Edit {
            url: Some("https://example.org/v2".into()),
            headers: [("X-New".to_string(), "FAKE2".to_string())].into(),
            ..Edit::default()
        };
        let kept = change(tool, &capability.id, &mut web, &edit).unwrap();
        assert_eq!(kept, ["X-Key"], "{tool}: an old key now goes to a new address");
        let given = read(&web, "web");
        assert_eq!((given.url.as_str(), given.headers.len()), ("https://example.org/v2", 2), "{tool}");
        let edit = Edit { drop_secrets: true, ..edit };
        assert!(change(tool, &capability.id, &mut web, &edit).unwrap().is_empty());
        assert_eq!(read(&web, "web").headers.into_keys().collect::<Vec<_>>(), ["X-New"], "{tool}");

        let edit = Edit { args: Some(vec!["other".into()]), remove: vec!["API_KEY".into()], ..Edit::default() };
        assert!(change(tool, &capability.id, &mut loc, &edit).unwrap().is_empty());
        let given = read(&loc, "loc");
        assert!(given.args == ["other"] && given.env.is_empty() && given.command == "npx", "{tool}");

        let wrong = |entry: &mut Value, edit: Edit| change(tool, &capability.id, entry, &edit).unwrap_err();
        assert_eq!(wrong(&mut loc, Edit { url: Some("https://a.dev".into()), ..Edit::default() }), "mcp_other_kind");
        assert_eq!(wrong(&mut web, Edit { url: Some("http://a.dev".into()), ..Edit::default() }), "mcp_invalid");
        assert_eq!(wrong(&mut web, Edit { remove: vec!["nope".into()], ..Edit::default() }), "mcp_no_such_value");
    }
}

#[test]
fn an_old_online_transport_is_refused_where_the_tool_has_none() {
    let mut server = http();
    server.transport = Transport::Sse;
    let refused: Vec<_> = declared()
        .into_iter()
        .filter(|(tool, capability)| {
            let refused = !dialects::accepts(tool, &capability.id, Transport::Sse);
            assert_eq!(
                dialects::entry(tool, &capability.id, &server).is_err(),
                refused
            );
            refused
        })
        .map(|(tool, capability)| format!("{tool}/{}", capability.id))
        .collect();
    assert_eq!(
        refused,
        [
            "antigravity-2/antigravity-mcp",
            "codex/mcp-config",
            "deepseek-harness/dsh-mcp-home",
            "pi-agent/pi-mcp-config",
        ]
    );
    // The command line of TRAE is only listed once its file exists.
    assert!(!dialects::accepts("trae", "trae-cli-mcp", Transport::Sse));
}

fn capability(id: &str, format: ToolCapabilityFormat, path: &str) -> ToolCapability {
    let (_, mut capability) = declared().remove(0);
    capability.id = id.into();
    capability.format = format;
    capability.source_path = path.into();
    capability
}

fn added(capability: &ToolCapability, content: &str) -> String {
    entries::insert(capability, content, "new", &json!({ "command": "x" })).unwrap()
}

#[test]
fn json_keeps_comments_commas_and_the_style_of_the_file() {
    let jsonc = capability("x", ToolCapabilityFormat::Jsonc, "/x/a.jsonc#mcpServers");
    let cases = [
        // The comment at the end of a line stays with its entry.
        (
            "{\n\t\"mcpServers\": {\n\t\t\"a\": {} // about a\n\t},\n\t\"z\": 1\n}\n",
            "{\n\t\"mcpServers\": {\n\t\t\"a\": {}, // about a\n\t\t\"new\": {\n\t\t\t\"command\": \"x\"\n\t\t}\n\t},\n\t\"z\": 1\n}\n",
        ),
        // A trailing comma is kept in place.
        (
            "{\n  \"mcpServers\": {\n    \"a\": {}, // a\n    // end\n  },\n}\n",
            "{\n  \"mcpServers\": {\n    \"a\": {}, // a\n    \"new\": {\n      \"command\": \"x\"\n    },\n    // end\n  },\n}\n",
        ),
        ("{\"z\":1}", "{\"z\":1,\n  \"mcpServers\": {\n    \"new\": {\n      \"command\": \"x\"\n    }\n  }\n}"),
        ("{ \"mcpServers\": {} }", "{ \"mcpServers\": {\n  \"new\": {\n    \"command\": \"x\"\n  }\n} }"),
    ];
    for (before, after) in cases {
        assert_eq!(added(&jsonc, before), after);
    }
    let windows = "{\r\n  \"mcpServers\": {\r\n    \"a\": {}\r\n  }\r\n}\r\n";
    let saved = added(&jsonc, windows);
    assert!(!saved.replace("\r\n", "").contains('\n'), "{saved:?}");
    for (before, _) in cases.iter().take(2) {
        let saved = added(&jsonc, before);
        let restored = entries::remove(&jsonc, &saved, "new").unwrap();
        // Only the comma after the last entry may differ, and only where commas may trail.
        let plain = |text: &str| text.replace(',', "");
        assert_eq!(plain(&restored), plain(before));
    }
    // A name that only appears inside a comment or a value is not an entry.
    let tricky = "{\n  // \"new\": {}\n  \"mcpServers\": {\n    \"a\": { \"args\": [\"\\\"new\\\": {}}\", \"{\"] }\n  }\n}\n";
    assert_eq!(servers(&jsonc, &added(&jsonc, tricky)), ["a", "new"]);
}

#[test]
fn strict_json_stays_valid_when_the_last_entry_goes() {
    let json = capability("x", ToolCapabilityFormat::Json, "/x/a.json");
    let content = "{\n  \"mcpServers\": {\n    \"a\": {},\n    \"b\": {}\n  }\n}\n";
    let left = entries::remove(&json, content, "b").unwrap();
    assert_eq!(left, "{\n  \"mcpServers\": {\n    \"a\": {}\n  }\n}\n");
    let left = entries::remove(&json, content, "a").unwrap();
    assert_eq!(left, "{\n  \"mcpServers\": {\n    \"b\": {}\n  }\n}\n");
    let one = "{\"mcpServers\":{\"a\":{},\"b\":{},\"c\":{}},\"z\":[1,2]}";
    for name in ["a", "b", "c"] {
        entries::remove(&json, one, name).unwrap();
    }
    assert!(entries::insert(&json, "{ broken", "a", &json!({})).is_err());
    assert!(entries::insert(&json, "{\"mcpServers\": []}", "a", &json!({})).is_err());
}

#[test]
fn toml_and_yaml_keep_everything_around_the_entry() {
    let toml = capability(
        "x",
        ToolCapabilityFormat::Toml,
        "/x/config.toml#mcp_servers",
    );
    let content = "# top\nmodel = \"x\" # keep\n\n[mcp_servers.a]\ncommand = \"a\"\n\n[mcp_servers.a.env]\nK = \"v\"\n\n# projects\n[projects.\"/a b\"]\ntrust = true\n";
    let saved = added(&toml, content);
    assert_eq!(
        saved,
        format!("{content}\n[mcp_servers.new]\ncommand = \"x\"\n")
    );
    let left = entries::remove(&toml, &saved, "a").unwrap();
    assert!(left.contains("# projects\n[projects.\"/a b\"]") && !left.contains("K = "));
    let inline = "mcp_servers = { a = { command = \"a\" } }\n";
    assert_eq!(servers(&toml, &added(&toml, inline)), ["a", "new"]);
    let dotted = "mcp_servers.a.command = \"a\"\n";
    assert!(
        entries::insert(&toml, dotted, "new", &json!({ "command": "x" }))
            .map_or(true, |saved| servers(&toml, &saved) == ["a", "new"])
    );

    let yaml = capability(
        "x",
        ToolCapabilityFormat::Yaml,
        "/x/config.yaml#mcp_servers",
    );
    let content = "# 顶部\nmodel: x\nmcp_servers: # here\n    # about a\n    a:\n        command: a\nz: [1]\n";
    let saved = added(&yaml, content);
    assert_eq!(
        saved,
        content.replace("# here\n", "# here\n    new:\n      command: x\n")
    );
    assert_eq!(entries::remove(&yaml, &saved, "new").unwrap(), content);
    for start in [
        "mcp_servers:\n",
        "mcp_servers: {}\nz: 1\n",
        "z: 1",
        "a: 1\nmcp_servers:",
        "# only a comment\n",
    ] {
        assert_eq!(servers(&yaml, &added(&yaml, start)), ["new"], "{start:?}");
    }
    let shared = "base: &b {command: a}\nmcp_servers: *b\n";
    assert!(entries::insert(&yaml, shared, "new", &json!({ "command": "x" })).is_err());
}

#[test]
fn the_user_patch_of_deepseek_harness_keeps_rows_with_code() {
    let (_, dsh) = declared()
        .into_iter()
        .find(|(_, capability)| capability.id == "dsh-mcp-home")
        .unwrap();
    let entry = dialects::entry("deepseek-harness", &dsh.id, &http()).unwrap();
    for content in [
        "- id: other\n  config: !!js example()\n# last\n- insert:\n    - name: another\n",
        "[]\n",
        "",
        "# note\n[]",
    ] {
        let saved = entries::insert(&dsh, content, "web", &entry).unwrap();
        assert_eq!(servers(&dsh, &saved), ["web"]);
        let left = entries::remove(&dsh, &saved, "web").unwrap();
        assert!(servers(&dsh, &left).is_empty());
        if content.contains("!!js") {
            assert_eq!(left, content);
        }
    }
    // A client that shares its row is left to the whole-file editor.
    let shared = "- insert:\n    - name: '@deepseek-ai/dsh-mcp-client'\n      config: {serverName: a, transport: stdio, command: x}\n    - name: other\n";
    assert_eq!(
        entries::remove(&dsh, shared, "a").unwrap_err(),
        entries::NOT_PRESERVED
    );
}

#[test]
fn names_and_addresses_are_checked_before_any_file_is_read() {
    assert!(check(&http()).is_ok() && check(&stdio()).is_ok());
    for name in ["", "a b", "-a", "a.b", "中", &"a".repeat(33)] {
        let mut server = http();
        server.name = name.into();
        assert_eq!(check(&server).unwrap_err(), "mcp_name");
    }
    for url in ["", "http://example.com", "file:///etc/passwd", "https://"] {
        let mut server = http();
        server.url = url.into();
        assert!(check(&server).is_err(), "{url}");
    }
    let mut server = stdio();
    server.env.insert("A".into(), "one\ntwo".into());
    assert!(check(&server).is_err());
}

#[test]
fn an_older_codebuddy_file_is_not_hidden_by_a_new_one() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join(".codebuddy/mcp.json");
    std::fs::create_dir(file.parent().unwrap()).unwrap();
    assert!(!hides_older_file("codebuddy", &file));
    std::fs::write(home.path().join(".codebuddy.json"), r#"{"mcpServers":{}}"#).unwrap();
    assert!(hides_older_file("codebuddy", &file));
    assert!(!hides_older_file("workbuddy", &file));
    std::fs::write(home.path().join(".codebuddy/.mcp.json"), "{}").unwrap();
    assert!(!hides_older_file("codebuddy", &file));
}

#[test]
fn a_new_file_never_leaves_the_home_through_a_link() {
    let root = tempfile::tempdir().unwrap();
    let (home, outside) = (root.path().join("home"), root.path().join("outside"));
    std::fs::create_dir_all(home.join("real")).unwrap();
    std::fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, home.join("out")).unwrap();
    std::os::unix::fs::symlink(home.join("real"), home.join("in")).unwrap();
    std::os::unix::fs::symlink(root.path().join("gone"), home.join("broken")).unwrap();
    let stays = |path: &str| Snapshot::stays_in(&home.join(path), &home);
    assert!(stays("real/new/mcp.json") && stays("in/mcp.json") && stays("mcp.json"));
    assert!(!stays("out/mcp.json") && !stays("out/new/mcp.json") && !stays("broken/mcp.json"));
    assert!(!Snapshot::is_direct(&home.join("in/mcp.json")));
}

#[test]
fn a_name_in_another_opencode_file_counts_as_taken() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join(".config/opencode");
    std::fs::create_dir_all(&folder).unwrap();
    let lower = r#"{"mcp":{"web":{"type":"remote","url":"https://other.dev"},"twin":{"type":"remote","url":"https://example.com/mcp"}}}"#;
    std::fs::write(folder.join("opencode.json"), lower).unwrap();
    std::fs::write(folder.join("opencode.jsonc"), "{}").unwrap();
    let adapter = crate::adapters::opencode::create(home.path());
    let registry = ToolRegistry::for_config_test(adapter, true);
    let config = AppConfig::default();
    let found = sources(&registry, "opencode", &config);
    assert_eq!(found.len(), 1);
    assert!(found[0].path.ends_with("opencode.jsonc"));
    let outcome = plan(&registry, "opencode", &found[0], &http(), &config);
    assert_eq!(outcome.err().unwrap(), entries::EXISTS);
    let mut server = http();
    server.name = "fresh".into();
    assert!(plan(&registry, "opencode", &found[0], &server, &config).is_ok());
    let names: Vec<_> = neighbours(&registry, "opencode", &found[0], &config)
        .unwrap()
        .into_iter()
        .map(|server| server.name)
        .collect();
    assert!(names.contains(&"twin".to_string()));
    std::fs::write(folder.join("opencode.json"), "{ broken").unwrap();
    let outcome = plan(&registry, "opencode", &found[0], &server, &config);
    assert_eq!(outcome.err().unwrap(), "mcp_unreadable");
}

#[test]
fn a_previewed_entry_starts_at_the_margin() {
    assert_eq!(
        outdented("{\n      \"a\": {\n        \"b\": 1\n      }\n    }"),
        "{\n  \"a\": {\n    \"b\": 1\n  }\n}"
    );
    assert_eq!(outdented("\n[a]\nurl = \"x\"\n"), "[a]\nurl = \"x\"");
}

