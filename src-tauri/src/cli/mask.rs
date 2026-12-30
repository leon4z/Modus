// Purpose: Keep keys, passwords and private addresses out of everything the command line prints.

use crate::domains::agents::masked;
use crate::platform::tool_capabilities::{mcp_sources::entries, ToolCapabilityFormat};
use serde_json::{Map, Value};

pub(super) const HIDDEN: &str = "•••";

/// The host only. The rest of an address can hold a key.
pub(super) fn host(address: &str) -> String {
    match reqwest::Url::parse(address) {
        Ok(url) => match url.host_str() {
            Some(host) => format!("{}://{host}{}", url.scheme(), url.port().map(|port| format!(":{port}")).unwrap_or_default()),
            None => HIDDEN.into(),
        },
        Err(_) => HIDDEN.into(),
    }
}

/// The name of the program and of the package it starts. Other arguments can hold keys.
pub(super) fn program(command: &str, args: &[String]) -> String {
    let mut words = command.split_whitespace();
    let name = words.next().unwrap_or_default();
    let name = name.rsplit('/').next().unwrap_or(name);
    let own: Vec<&str> = words.collect();
    let rest = own.into_iter().chain(args.iter().map(String::as_str));
    match package(name, rest) {
        Some(package) => format!("{name} {package}"),
        None => name.into(),
    }
}

fn package<'a>(program: &str, args: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    if !matches!(program, "npx" | "bunx" | "pnpx" | "uvx" | "pipx" | "npm" | "pnpm" | "bun" | "uv" | "yarn") {
        return None;
    }
    // An unknown option may take the next word as its value, so the search ends there.
    let word = args
        .skip_while(|word| matches!(*word, "-y" | "--yes" | "-p" | "--package" | "exec" | "dlx" | "run" | "x" | "tool"))
        .next()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "@/._-^~".contains(c);
    let named = !word.starts_with('-') && word.chars().all(plain) && word.len() <= 100;
    (named && masked(word) == word).then_some(word)
}

/// Whether a field with this name holds a secret.
pub(super) fn names_secret(name: &str) -> bool {
    let name: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    ["token", "secret", "passw", "pwd", "credential", "cookie", "authorization", "privatekey", "connectionstring", "webhook"]
        .iter()
        .any(|word| name.contains(word))
        || name.ends_with("key")
        || name.ends_with("auth")
        || name == "dsn"
}

fn text(value: &str) -> String {
    // `masked` puts everything on one line and shortens it, which only matters for a line that hides something.
    let line = |line: &str| {
        let one_line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.chars().count() <= 300 && masked(&one_line) == one_line {
            line.to_string()
        } else {
            marked(masked(line))
        }
    };
    value.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

/// `masked` also cuts text off. The mark tells that this is not the real value, so it is never written back.
fn marked(text: String) -> String {
    if text.contains(HIDDEN) {
        return text;
    }
    let text = text.replace("/…", &format!("/{HIDDEN}"));
    if text.contains(HIDDEN) { text } else { format!("{}{HIDDEN}", text.trim_end_matches('…')) }
}

/// The host, with a mark when there was more.
fn address(full: &str) -> String {
    let host = host(full);
    if host == HIDDEN || host == full.trim_end_matches('/') { host } else { format!("{host}/{HIDDEN}") }
}

/// Whether a file holds text that was covered, however it is written there.
pub(super) fn is_covered(format: &ToolCapabilityFormat, content: &str) -> bool {
    fn any(value: &Value) -> bool {
        match value {
            Value::String(text) => text.contains(HIDDEN),
            Value::Array(list) => list.iter().any(any),
            Value::Object(map) => map.iter().any(|(key, value)| key.contains(HIDDEN) || any(value)),
            _ => false,
        }
    }
    content.contains(HIDDEN) || parsed(format, content).is_ok_and(|value| any(&value))
}

/// Whether this should not be in a command. An address may have a path, but nothing in it that looks like a key.
pub(super) fn is_secret(text: &str) -> bool {
    let plain = |text: &str| masked(text) == text.split_whitespace().collect::<Vec<_>>().join(" ");
    match reqwest::Url::parse(text) {
        Ok(url) if url.has_host() => {
            !url.username().is_empty()
                || url.password().is_some()
                || url.path_segments().into_iter().flatten().any(|part| !plain(part))
                || url.query_pairs().any(|(name, value)| names_secret(&name) || !plain(&value))
        }
        _ => !plain(text),
    }
}

/// The first word that is a key, or the option whose value is one.
/// Only a plain option is named, because anything else could be the key itself.
pub(super) fn secret_word<'a>(words: &[&'a str]) -> Option<&'a str> {
    const ONE: &str = "One of the arguments";
    let option = |name: &str| name.starts_with('-') && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte)) && !is_secret(name);
    // A file, a folder or a variable that has the key is fine.
    let elsewhere = |name: &str| ["file", "path", "dir", "env"].iter().any(|end| name.to_ascii_lowercase().ends_with(end));
    words.iter().enumerate().find_map(|(at, word)| {
        if word.contains(char::is_whitespace) {
            let parts: Vec<&str> = word.split_whitespace().collect();
            return is_secret(word).then_some(ONE).or_else(|| secret_word(&parts));
        }
        let (name, own) = word.split_once('=').filter(|(name, _)| !name.contains("://")).map_or((*word, None), |(name, value)| (name, Some(value)));
        let value = own.or_else(|| words.get(at + 1).copied().filter(|next| !next.starts_with("--")));
        let count = |value: &str| name.ends_with("tokens") && value.bytes().all(|byte| byte.is_ascii_digit());
        let given = value.is_some_and(|value| !value.is_empty() && !value.starts_with('$') && !count(value));
        let named = if option(name) { name } else { ONE };
        if name.starts_with('-') && names_secret(name) && !elsewhere(name) && given {
            return Some(named);
        }
        is_secret(own.unwrap_or(word)).then_some(named)
    })
}

/// What a program printed, or a script, line by line.
pub(super) fn output(value: &str) -> String {
    text(value)
}

fn hide_all(value: &Value) -> Value {
    match value {
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), hide_all(value))).collect(),
        Value::Array(list) => list.iter().map(hide_all).collect(),
        Value::Null | Value::Bool(_) => value.clone(),
        _ => HIDDEN.into(),
    }
}

fn is_server(map: &Map<String, Value>) -> bool {
    map.get("command").is_some_and(Value::is_array)
        || ["url", "serverUrl", "httpUrl"].iter().any(|key| map.get(*key).is_some_and(Value::is_string))
        || (map.contains_key("command") && ["args", "env", "environment"].iter().any(|key| map.contains_key(*key)))
}

/// The same value with secrets covered, wherever they are.
pub(super) fn value(found: &Value) -> Value {
    match found {
        Value::Object(map) => {
            let server = is_server(map);
            let field = |(key, value): (&String, &Value)| {
                let shown = match (key.as_str(), value) {
                    ("env" | "environment" | "headers" | "http_headers", _) if server => hide_all(value),
                    ("args", _) if server => hide_all(value),
                    // The program itself, without what follows it in the list.
                    ("command", Value::Array(words)) if server => {
                        let mut words = words.iter();
                        words.next().cloned().into_iter().chain(words.map(hide_all)).collect()
                    }
                    ("url" | "serverUrl" | "httpUrl", Value::String(address)) if server => self::address(address).into(),
                    (_, Value::String(_) | Value::Object(_) | Value::Array(_)) if names_secret(key) => hide_all(value),
                    _ => self::value(value),
                };
                (key.clone(), shown)
            };
            map.iter().map(field).collect()
        }
        Value::Array(list) => list.iter().map(value).collect(),
        Value::String(found) => text(found).into(),
        other => other.clone(),
    }
}

/// A configuration file with secrets covered. Comments are left out, because they can hold anything.
pub(super) fn document(format: &ToolCapabilityFormat, content: &str) -> Result<String, String> {
    let found = value(&parsed(format, content)?);
    let written = match format {
        ToolCapabilityFormat::Toml => toml::to_string_pretty(&without_null(found)).map_err(|_| ()),
        ToolCapabilityFormat::Yaml => serde_yaml::to_string(&found).map_err(|_| ()),
        _ => serde_json::to_string_pretty(&found).map_err(|_| ()),
    };
    written.map(|text| text.trim_end().to_string()).map_err(|()| "config_unreadable".into())
}

fn parsed(format: &ToolCapabilityFormat, content: &str) -> Result<Value, String> {
    // Comments pass here even in plain JSON files, because some agents accept them.
    let lenient = if *format == ToolCapabilityFormat::Json { &ToolCapabilityFormat::Jsonc } else { format };
    entries::value(lenient, content).map_err(|_| "config_unreadable".into())
}

fn without_null(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            map.into_iter().filter(|(_, value)| !value.is_null()).map(|(key, value)| (key, without_null(value))).collect()
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nothing_that_may_be_a_key_is_left() {
        let found = value(&json!({
            "model": "opus", "maxTokens": 5, "theme": "dark",
            "env": { "ANTHROPIC_AUTH_TOKEN": "FAKE1", "ANTHROPIC_MODEL": "opus", "DSN": "postgres://u:FAKE2@h/db" },
            "providers": { "x": { "apiKey": "FAKE3", "credentials": { "id": "FAKE4" } } },
            "mcpServers": {
                "a": { "command": "npx", "args": ["-y", "pkg", "--org", "FAKE5"], "env": { "ORG": "FAKE6" } },
                "b": { "url": "https://user:FAKE7@host.example/FAKE8?k=FAKE9", "headers": { "X-Org": "FAKE10" } },
                "c": { "command": ["npx", "FAKE11"], "environment": { "A": "FAKE12" } },
                "d": { "type": "local", "command": ["npx", "pkg", "--token", "FAKE16"] },
            },
            "hooks": [{ "command": "curl -H 'Authorization: Bearer FAKE13' https://h.example/FAKE14" }],
            "note": "use sk-FAKE15abcdefghijk here",
        }));
        let text = found.to_string();
        assert!(!text.contains("FAKE"), "{text}");
        assert_eq!(found["model"], "opus");
        assert_eq!(found["maxTokens"], 5);
        assert_eq!(found["env"]["ANTHROPIC_MODEL"], "opus");
        assert_eq!(found["mcpServers"]["b"]["url"], "https://host.example/•••");
        assert_eq!(found["mcpServers"]["a"]["command"], "npx");
    }

    #[test]
    fn covered_text_is_known_however_it_is_written() {
        use ToolCapabilityFormat::Json;
        let long = "word ".repeat(200);
        for real in ["https://h.example/a", "see https://h.example/a", "sk-FAKE15abcdefghijk", &long] {
            let file = |key: &str| json!({ key: real, "a": 1 }).to_string();
            for file in [file("url"), file("note")] {
                assert!(!is_covered(&Json, &file));
                let read = document(&Json, &file).unwrap();
                assert!(is_covered(&Json, &read), "{read}");
                assert!(is_covered(&Json, &read.replace('•', "\\u2022")), "{read}");
            }
        }
        assert!(!is_covered(&Json, &document(&Json, r#"{"url":"https://h.example/","b":"c"}"#).unwrap()));
    }

    #[test]
    fn keys_are_noticed_among_arguments() {
        for words in [
            &["--token", "abc"][..],
            &["--api-key=abc"],
            &["pkg", "sk-FAKE15abcdefghijk"],
            &["https://h.example/mcp?api_key=abc"],
            &["https://user:abc@h.example"],
            &["--header", "Authorization: Bearer abc"],
            &["--token", "-abc"],
            &["--token abc=="],
            &["--token\tabc"],
            &["-abc_token=abc"],
        ] {
            let named = secret_word(words).unwrap_or_else(|| panic!("{words:?}"));
            assert!(named == "One of the arguments" || named.starts_with('-') && !named.contains(' '), "{named}");
        }
        for words in [
            &["-y", "mcp-remote", "https://h.example/mcp/v1?team=a"][..],
            &["--token", "$MY_TOKEN"],
            &["--max-tokens", "500"],
            &["--token-file", "/srv/me/token", "--credentials-file=/srv/me/key.json"],
            &["--verbose", "--token-file=", "/srv/me/some folder"],
            &["--header", "Authorization:${AUTH}"],
        ] {
            assert_eq!(secret_word(words), None, "{words:?}");
        }
    }

    #[test]
    fn a_program_is_named_without_its_other_arguments() {
        let args = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        assert_eq!(program("npx", &args(&["-y", "@a/b@latest", "--key", "FAKE"])), "npx @a/b@latest");
        assert_eq!(program("npx", &args(&["--token", "FAKE", "pkg"])), "npx");
        assert_eq!(program("/opt/bin/node", &args(&["server.js", "FAKE"])), "node");
        assert_eq!(program("sh -c FAKE", &[]), "sh");
        assert_eq!(host("https://h.example:8080/FAKE?x=1"), "https://h.example:8080");
        assert_eq!(host("${FAKE}"), HIDDEN);
    }

    #[test]
    fn a_file_keeps_its_format_and_loses_its_comments() {
        let toml = document(&ToolCapabilityFormat::Toml, "# FAKE\nmodel = \"x\"\n[a]\ntoken = \"FAKE\"\n").unwrap();
        assert!(toml.contains("model = \"x\"") && toml.contains("[a]") && !toml.contains("FAKE"), "{toml}");
        let json = document(&ToolCapabilityFormat::Jsonc, "{\"a\": 1, // FAKE\n}").unwrap();
        assert_eq!(json, "{\n  \"a\": 1\n}");
        assert!(document(&ToolCapabilityFormat::Json, "{ FAKE").is_err());
    }

    #[test]
    fn lines_of_output_stay_as_they_are_when_they_hide_nothing() {
        assert_eq!(output("a   b\n  c"), "a   b\n  c");
        assert!(!output("ok\nAPI_KEY=FAKE\n").contains("FAKE"));
    }
}
