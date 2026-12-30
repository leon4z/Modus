// Purpose: Spell one MCP server the way each tool writes it.
// The field names come from what the tools' own commands write. See the notes of each tool.

use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Stdio,
    Http,
    Sse,
}

/// A server to add. Headers and environment values can hold secrets, so this has no `Debug`.
#[derive(Clone, Deserialize)]
pub struct NewServer {
    pub name: String,
    pub transport: Transport,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

pub(super) const NO_SSE: &str = "mcp_no_sse";

/// How a tool names the parts of an online server.
struct Remote {
    /// `type` or `transport`, with the words for Streamable HTTP and SSE. Empty words are left out.
    kind: Option<(&'static str, &'static str, &'static str)>,
    url: &'static str,
    headers: &'static str,
    sse: bool,
}

const TYPED: Remote = Remote {
    kind: Some(("type", "http", "sse")),
    url: "url",
    headers: "headers",
    sse: true,
};
const PLAIN: Remote = Remote {
    kind: None,
    ..TYPED
};

fn remote(tool: &str, source: &str) -> Option<Remote> {
    Some(match (tool, source) {
        (
            "claude-code" | "codebuddy" | "github-copilot" | "minimax-code" | "qoder" | "qoder-cn"
            | "workbuddy" | "workbuddy-ai" | "zcode",
            _,
        ) => TYPED,
        ("cursor", "cursor-desktop-mcp") | ("kiro", _) => PLAIN,
        ("codex", _) | (_, "trae-cli-mcp") => Remote {
            headers: "http_headers",
            sse: false,
            ..PLAIN
        },
        ("trae" | "trae-cn", _) => PLAIN,
        ("cursor", _) => Remote {
            kind: Some(("type", "", "sse")),
            ..TYPED
        },
        ("hermes-agent" | "kimi-code", _) => Remote {
            kind: Some(("transport", "", "sse")),
            ..TYPED
        },
        ("openclaw", _) => Remote {
            kind: Some(("transport", "streamable-http", "sse")),
            ..TYPED
        },
        ("deepseek-harness", _) => Remote {
            kind: Some(("transport", "streamable-http", "")),
            sse: false,
            ..TYPED
        },
        // One kind for both. OpenCode finds out which of them the address speaks.
        ("opencode", _) => Remote {
            kind: Some(("type", "remote", "remote")),
            ..TYPED
        },
        ("pi-agent", _) => Remote {
            sse: false,
            ..PLAIN
        },
        ("antigravity-2", _) => Remote {
            url: "serverUrl",
            sse: false,
            ..PLAIN
        },
        _ => return None,
    })
}

/// The fields a tool keeps the address, the request headers and the environment of a server in.
pub(super) struct Fields {
    pub url: &'static str,
    pub headers: &'static str,
    pub env: &'static str,
}

pub(super) fn fields(tool: &str, source: &str) -> Option<Fields> {
    remote(tool, source).map(|remote| Fields {
        url: remote.url,
        headers: remote.headers,
        env: env_field(tool),
    })
}

fn env_field(tool: &str) -> &'static str {
    if tool == "opencode" {
        "environment"
    } else {
        "env"
    }
}

/// Reads an entry whichever tool wrote it. The second part names fields no other tool would get.
pub(crate) fn read(name: &str, entry: &Value) -> Option<(NewServer, Vec<String>)> {
    let entry = entry.as_object()?;
    let text = |key: &str| entry.get(key).and_then(Value::as_str);
    let pairs = |keys: [&str; 2]| -> Option<BTreeMap<String, String>> {
        let found = keys.iter().find_map(|key| entry.get(*key)?.as_object());
        let own = |(key, value): (&String, &Value)| {
            let value = match value {
                Value::String(text) => text.clone(),
                Value::Number(_) | Value::Bool(_) => value.to_string(),
                _ => return None,
            };
            Some((key.clone(), value))
        };
        found.into_iter().flatten().map(own).collect()
    };
    let list = |value: Option<&Value>| -> Option<Vec<String>> {
        let items = value.and_then(Value::as_array).into_iter().flatten();
        items.map(|item| item.as_str().map(String::from)).collect()
    };
    let url = ["url", "serverUrl", "httpUrl"].iter().find_map(|key| text(key));
    let events = text("type") == Some("sse") || text("transport") == Some("sse");
    let (transport, command, args) = match (url, entry.get("command")) {
        (Some(_), _) if events => (Transport::Sse, String::new(), vec![]),
        (Some(_), _) => (Transport::Http, String::new(), vec![]),
        (None, Some(Value::String(command))) => {
            (Transport::Stdio, command.clone(), list(entry.get("args"))?)
        }
        (None, words @ Some(Value::Array(_))) => {
            let mut words = list(words)?.into_iter();
            (Transport::Stdio, words.next()?, words.collect())
        }
        _ => return None,
    };
    const KNOWN: [&str; 15] = [
        "type", "transport", "command", "args", "env", "environment", "url", "serverUrl", "httpUrl",
        "headers", "http_headers", "enabled", "disabled", "serverName", "tools",
    ];
    let more = entry.keys().filter(|key| !KNOWN.contains(&key.as_str())).cloned().collect();
    let server = NewServer {
        name: name.into(),
        transport,
        url: url.unwrap_or_default().into(),
        headers: pairs(["headers", "http_headers"])?,
        command,
        args,
        env: pairs(["env", "environment"])?,
    };
    Some((server, more))
}

/// Whether two entries do the same with the same keys. Fields Modus does not know could matter.
pub(crate) fn same((one, more): &(NewServer, Vec<String>), (other, others): &(NewServer, Vec<String>)) -> bool {
    more.is_empty()
        && others.is_empty()
        && one.transport == other.transport
        && one.url.trim_end_matches('/') == other.url.trim_end_matches('/')
        && (&one.command, &one.args) == (&other.command, &other.args)
        && (&one.headers, &one.env) == (&other.headers, &other.env)
}

/// Whether Modus knows how this source spells a new entry.
pub(super) fn known(tool: &str, source: &str) -> bool {
    remote(tool, source).is_some()
}

pub(super) fn accepts(tool: &str, source: &str, transport: Transport) -> bool {
    remote(tool, source).is_some_and(|remote| transport != Transport::Sse || remote.sse)
}

pub(super) fn entry(tool: &str, source: &str, server: &NewServer) -> Result<Value, String> {
    let remote = remote(tool, source).ok_or("mcp_unsupported")?;
    let mut fields = Map::new();
    let mut put = |key: &str, value: Value| {
        fields.insert(key.to_string(), value);
    };
    if server.transport == Transport::Stdio {
        match tool {
            "opencode" => {
                put("type", "local".into());
                let command: Vec<&String> =
                    [&server.command].into_iter().chain(&server.args).collect();
                put("command", json!(command));
            }
            _ => {
                match tool {
                    "github-copilot" => put("type", "local".into()),
                    "deepseek-harness" => put("transport", "stdio".into()),
                    _ if matches!(remote.kind, Some(("type", "http", _))) => {
                        put("type", "stdio".into());
                    }
                    _ => {}
                }
                put("command", json!(server.command));
                put("args", json!(server.args));
            }
        }
        if !server.env.is_empty() {
            put(env_field(tool), json!(server.env));
        }
    } else {
        let sse = server.transport == Transport::Sse;
        if sse && !remote.sse {
            return Err(NO_SSE.into());
        }
        if let Some((key, http, events)) = remote.kind {
            let word = if sse { events } else { http };
            if !word.is_empty() {
                put(key, word.into());
            }
        }
        put(remote.url, json!(server.url));
        if !server.headers.is_empty() {
            put(remote.headers, json!(server.headers));
        }
    }
    match tool {
        "github-copilot" => put("tools", json!(["*"])),
        "deepseek-harness" => put("serverName", json!(server.name)),
        "opencode" | "hermes-agent" => put("enabled", true.into()),
        "cursor" if source != "cursor-desktop-mcp" => put("enabled", true.into()),
        _ => {}
    }
    Ok(Value::Object(fields))
}
