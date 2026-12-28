// Purpose: Shared MCP source parsing and fragment helpers for declared tool capabilities.

use super::skills::{McpServerActivationState, McpServerInfo};
use super::{
    parse_json_value_for_format, ToolCapability, ToolCapabilityAccess, ToolCapabilityFormat,
    ToolCapabilityKind, ToolCapabilityScope,
};
use serde_json::{Map as JsonMap, Value as JsonValue};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) mod antigravity_json;
pub(crate) mod cordis;
pub(crate) mod entries;
pub(crate) mod indent;
mod source_text;

#[derive(Default)]
pub(crate) struct ParsedMcpSource {
    pub servers: Vec<McpServerInfo>,
    pub has_warnings: bool,
}

const DEFAULT_MCP_LOCATORS: &[&[&str]] = &[
    &["mcpServers"],
    &["mcp_servers"],
    &["mcp", "servers"],
    &["mcp", "mcpServers"],
    &["mcp"],
];

pub fn concrete_source_path(raw: &str) -> Option<PathBuf> {
    let source = raw.split('#').next().unwrap_or("").trim();
    if source.is_empty() || source.contains('*') {
        return None;
    }
    let expanded = PathBuf::from(shellexpand::tilde(source).to_string());
    if expanded.is_absolute() {
        Some(expanded)
    } else {
        std::env::current_dir().ok().map(|cwd| cwd.join(expanded))
    }
}

fn source_locator(raw: &str) -> Option<String> {
    let (_, locator) = raw.split_once('#')?;
    let locator = locator.trim();
    if locator.is_empty() {
        return None;
    }
    let locator = locator
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(locator)
        .trim();
    if locator.is_empty() {
        None
    } else {
        Some(locator.to_string())
    }
}

fn locator_segments(locator: &str) -> Vec<String> {
    locator
        .split('.')
        .map(|segment| segment.trim())
        .filter(|segment| !segment.is_empty())
        .map(|segment| segment.to_string())
        .collect()
}

fn candidate_paths(raw_source_path: &str) -> Vec<Vec<String>> {
    if let Some(locator) = source_locator(raw_source_path) {
        let segments = locator_segments(&locator);
        if !segments.is_empty() {
            return vec![segments];
        }
    }
    DEFAULT_MCP_LOCATORS
        .iter()
        .map(|path| path.iter().map(|segment| segment.to_string()).collect())
        .collect()
}

fn json_value_at_path<'a>(value: &'a JsonValue, path: &[String]) -> Option<&'a JsonValue> {
    let mut current = value;
    for segment in path {
        current = current.get(segment)?;
    }
    Some(current)
}

fn json_mcp_servers<'a>(
    value: &'a JsonValue,
    raw_source_path: &str,
) -> Option<(&'a JsonMap<String, JsonValue>, Vec<String>)> {
    for path in candidate_paths(raw_source_path) {
        if let Some(servers) = json_value_at_path(value, &path).and_then(|value| value.as_object())
        {
            return Some((servers, path));
        }
    }
    None
}

fn parse_mcp_server(name: &str, value: &JsonValue) -> McpServerInfo {
    let server_type = value
        .get("type")
        .and_then(|value| value.as_str())
        .map(|kind| match kind {
            // What OpenCode and GitHub Copilot call them.
            "local" => "stdio",
            "remote" => "http",
            other => other,
        })
        .unwrap_or_else(|| {
            // Most tools leave the type out and tell the two apart by `url`.
            if value.get("url").is_some() { "http" } else { "stdio" }
        })
        .to_string();
    let words = |field: &str| -> Vec<String> {
        let items = value.get(field).and_then(|value| value.as_array());
        let items = items.into_iter().flatten().filter_map(|item| item.as_str());
        items.map(String::from).collect()
    };
    // OpenCode keeps the program and its arguments in one list.
    let mut listed = words("command").into_iter();
    let command = value
        .get("command")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string())
        .or_else(|| listed.next());
    let args = listed.chain(words("args")).collect();
    let mut env_keys: Vec<String> = value
        .get("env")
        .or_else(|| value.get("environment"))
        .and_then(|value| value.as_object())
        .map(|env| env.keys().cloned().collect())
        .unwrap_or_default();
    env_keys.sort();
    let url = value
        .get("url")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string());
    let description = value
        .get("description")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string());
    let enabled = value
        .get("enabled")
        .and_then(|value| value.as_bool())
        .unwrap_or_else(|| {
            !value
                .get("disabled")
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
        });

    McpServerInfo {
        name: name.to_string(),
        server_type,
        command,
        args,
        env_keys,
        url,
        enabled,
        activation_state: if enabled {
            McpServerActivationState::Enabled
        } else {
            McpServerActivationState::Disabled
        },
        description,
        address_key: address_key(value),
    }
}

pub(crate) fn address_key(server: &JsonValue) -> Option<String> {
    let address = ["url", "serverUrl", "httpUrl"]
        .iter()
        .find_map(|key| server.get(key).and_then(JsonValue::as_str))?;
    if address.contains("${") {
        return None;
    }
    let mut url = reqwest::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    url.set_fragment(None);
    let path = url.path().trim_end_matches('/').to_string();
    url.set_path(&path);
    Some(format!("{:x}", Sha256::digest(url.as_str())))
}

fn parse_servers_from_json_value(
    value: &JsonValue,
    raw_source_path: &str,
) -> Result<Vec<McpServerInfo>, String> {
    if let Some((servers, _)) = json_mcp_servers(value, raw_source_path) {
        return Ok(servers
            .iter()
            .map(|(name, server)| parse_mcp_server(name, server))
            .collect());
    }
    // A server section of the wrong type is a broken file, not a file without servers.
    let broken = candidate_paths(raw_source_path)
        .iter()
        .any(|path| json_value_at_path(value, path).is_some_and(|section| !section.is_null()));
    if broken {
        return Err("malformed: invalid MCP server section".into());
    }
    Ok(vec![])
}

pub fn parse_mcp_servers_for_capability(
    capability: &ToolCapability,
) -> Result<Vec<McpServerInfo>, String> {
    Ok(parse_mcp_source_for_capability(capability)?.servers)
}

pub(crate) fn parse_mcp_source_for_capability(
    capability: &ToolCapability,
) -> Result<ParsedMcpSource, String> {
    if capability.kind != ToolCapabilityKind::Mcp
        || capability.scope == ToolCapabilityScope::Project
        || !matches!(
            capability.access,
            ToolCapabilityAccess::Writable
                | ToolCapabilityAccess::ReadOnly
                | ToolCapabilityAccess::Readable
        )
    {
        return Ok(ParsedMcpSource::default());
    }
    let Some(path) = concrete_source_path(&capability.source_path) else {
        return Ok(ParsedMcpSource::default());
    };
    if !path.exists() {
        return Ok(ParsedMcpSource::default());
    }
    let content = fs::read_to_string(&path).map_err(|_| "unreadable: MCP source".to_string())?;
    parse_mcp_source_content(capability, &content)
}

pub(crate) fn parse_mcp_source_content(capability: &ToolCapability, content: &str) -> Result<ParsedMcpSource, String> {
    if matches!(capability.id.as_str(), "grok-tui-mcp" | "trae-cli-mcp") {
        return parse_client_toml(content, capability.id == "trae-cli-mcp");
    }
    if capability.id == "shared-mcp-config" {
        let value = parse_json_value_for_format(&capability.format, content)?;
        if !value.is_object() || value.get("mcpServers").is_some_and(|map| !map.is_object()) {
            return Err("malformed: invalid shared MCP configuration".into());
        }
        let mut result = ParsedMcpSource::default();
        if let Some((entries, _)) = json_mcp_servers(&value, &capability.source_path) {
            for (name, entry) in entries {
                if entry.is_object() {
                    result.servers.push(safe_literal_summary(name, entry));
                } else {
                    result.has_warnings = true;
                }
            }
        }
        return Ok(result);
    }
    if is_pi_mcp_config(capability) {
        let mut result = ParsedMcpSource::default();
        for (name, raw) in json_mcp_entries(content, "mcpServers")? {
            let Ok(value) = serde_json::from_str::<JsonValue>(raw.get()) else {
                result.has_warnings = true;
                continue;
            };
            if !value.is_object() {
                result.has_warnings = true;
                continue;
            }
            let mut summary = safe_literal_summary(&name, &value);
            match pi_transport(&value) {
                Ok(transport) => summary.server_type = transport.into(),
                Err(_) => {
                    summary.server_type = "unknown".into();
                    result.has_warnings = true;
                }
            }
            result.servers.push(summary);
        }
        return Ok(result);
    }
    if let Some(key) = jsonc_mcp_key(&capability.format, &capability.source_path) {
        let normalized = super::normalize_jsonc(content)?;
        let (entries, nested) = json_mcp_section(&normalized, &key)?;
        let mut result = ParsedMcpSource::default();
        for (name, entry) in entries {
            let value: JsonValue =
                serde_json::from_str(entry.get()).map_err(|_| "malformed: MCP entry")?;
            if !value.is_object() {
                result.has_warnings = true;
                continue;
            }
            let mut summary = safe_literal_summary(&name, &value);
            if key == "mcp"
                || matches!(
                    capability.id.as_str(),
                    "qoder-cli-mcp" | "cursor-desktop-mcp"
                )
            {
                let disabled = value.get("disabled").and_then(JsonValue::as_bool) == Some(true);
                summary.enabled = if nested || capability.id == "qoder-cli-mcp" {
                    !disabled
                } else {
                    value
                        .get("enabled")
                        .and_then(JsonValue::as_bool)
                        .unwrap_or(!disabled)
                };
                summary.activation_state = if summary.enabled {
                    McpServerActivationState::Enabled
                } else {
                    McpServerActivationState::Disabled
                };
            }
            if let Some(env) = value.get("environment").and_then(JsonValue::as_object) {
                summary.env_keys = env.keys().cloned().collect();
            }
            result.servers.push(summary);
        }
        return Ok(result);
    }
    if let Some(source) = cordis::Source::for_capability(capability) {
        let entries = source.entries(content)?;
        return Ok(ParsedMcpSource {
            servers: entries.values.iter().map(|(name, value)| {
                let mut summary = safe_literal_summary(name, value);
                summary.server_type = value.get("transport").and_then(JsonValue::as_str)
                    .unwrap_or("stdio").to_string();
                summary
            }).collect(),
            has_warnings: entries.has_warnings,
        });
    }
    if is_antigravity_mcp(capability) {
        let entries = antigravity_json::servers(content)?;
        let mut result = ParsedMcpSource::default();
        for (name, value) in entries {
            let Ok(value) = serde_json::from_str::<JsonValue>(value.get()) else {
                result.has_warnings = true;
                continue;
            };
            if !value.is_object() {
                result.has_warnings = true;
                continue;
            }
            let mut summary = safe_literal_summary(&name, &value);
            let has_address = value.get("url").is_some() || value.get("serverUrl").is_some();
            if has_address {
                summary.server_type = "streamable-http".to_string();
            } else {
                summary.server_type = "stdio".to_string();
            }
            match antigravity_address(&value) {
                Ok(address) => summary.url = address.and_then(safe_http_origin),
                Err(_) => {
                    result.has_warnings = true;
                    summary.url = None;
                }
            }
            result.servers.push(summary);
        }
        return Ok(result);
    }
    Ok(ParsedMcpSource {
        servers: parse_generic_mcp_content(&capability.format, &capability.source_path, content)?,
        has_warnings: false,
    })
}

pub(crate) fn validate_trae_config(content: &str) -> Result<(), String> {
    if parse_client_toml(content, true)?.has_warnings {
        return Err("malformed: invalid TRAE CLI MCP server".into());
    }
    Ok(())
}

fn valid_trae_server(server: &toml::Value) -> bool {
    let text = |key: &str| {
        server
            .get(key)
            .and_then(toml::Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    };
    let transport = (text("command") && server.get("url").is_none())
        || (text("url") && server.get("command").is_none());
    transport
        && server.get("enabled").is_none_or(toml::Value::is_bool)
        && server.get("args").is_none_or(|args| {
            args.as_array()
                .is_some_and(|a| a.iter().all(toml::Value::is_str))
        })
        && ["env", "http_headers"].iter().all(|key| {
            server.get(*key).is_none_or(|values| {
                values
                    .as_table()
                    .is_some_and(|v| v.values().all(toml::Value::is_str))
            })
        })
}

fn parse_client_toml(content: &str, trae: bool) -> Result<ParsedMcpSource, String> {
    let config: toml::Value = content.parse().map_err(|_| "malformed: invalid TOML")?;
    let mut result = ParsedMcpSource::default();
    let Some(servers) = config.get("mcp_servers") else {
        return Ok(result);
    };
    let disabled = (!trae)
        .then(|| config.get("disabled_mcp_servers"))
        .flatten()
        .and_then(toml::Value::as_array);
    for (name, server) in servers.as_table().ok_or("malformed: invalid mcp_servers")? {
        if !server.is_table() || (trae && !valid_trae_server(server)) {
            result.has_warnings = true;
            continue;
        }
        let value =
            serde_json::to_value(server).map_err(|_| "malformed: invalid TOML MCP entry")?;
        let mut summary = safe_literal_summary(name, &value);
        summary.enabled = value.get("enabled").and_then(JsonValue::as_bool) != Some(false)
            && !disabled
                .is_some_and(|list| list.iter().any(|id| id.as_str() == Some(name.as_str())));
        summary.activation_state = if summary.enabled {
            McpServerActivationState::Enabled
        } else {
            McpServerActivationState::Disabled
        };
        result.servers.push(summary);
    }
    Ok(result)
}

fn client_toml_path() -> [String; 1] {
    ["mcp_servers".to_string()]
}

fn client_toml_fragment(content: &str, name: &str) -> Result<String, String> {
    source_text::toml_fragment(content, &client_toml_path(), name)
}

pub(crate) fn replace_client_toml_fragment(
    content: &str,
    name: &str,
    next: &str,
) -> Result<String, String> {
    source_text::replace_toml(content, &client_toml_path(), name, next, false)
}

fn safe_http_origin(value: &str) -> Option<String> {
    if value.contains("${") {
        return None;
    }
    let url = reqwest::Url::parse(value).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

fn safe_literal_summary(name: &str, value: &JsonValue) -> McpServerInfo {
    let mut summary = parse_mcp_server(name, value);
    summary.command = summary.command.and_then(|command| {
        if command.contains("${") || command.chars().any(char::is_whitespace) {
            return None;
        }
        Path::new(&command).file_name()?.to_str().map(str::to_owned)
    });
    summary.args.clear();
    summary.description = None;
    // Being listed does not prove that the client loads it. An explicit switch-off is certain.
    if summary.enabled {
        summary.activation_state = McpServerActivationState::Unknown;
    }
    summary.url = summary.url.as_deref().and_then(safe_http_origin);
    summary
}

pub(crate) fn is_antigravity_mcp(capability: &ToolCapability) -> bool {
    capability.id == "antigravity-mcp"
}

pub(crate) fn is_pi_mcp_config(capability: &ToolCapability) -> bool {
    capability.id == "pi-mcp-config"
}

// Pi uses a URL in preference to a command when the transport is implicit.
// Never evaluate environment references or shell-backed values during inspection.
fn pi_transport(value: &JsonValue) -> Result<&'static str, &'static str> {
    for field in ["env", "headers"] {
        if value.get(field).is_some_and(|map| {
            !map.as_object()
                .is_some_and(|items| items.values().all(JsonValue::is_string))
        }) {
            return Err("Pi MCP environment and header values must be strings");
        }
    }
    let kind = value.get("type").map(|v| v.as_str().unwrap_or_default());
    match kind {
        Some("http" | "streamable-http") | None if value.get("url").is_some() => {
            let url = value["url"]
                .as_str()
                .and_then(|s| reqwest::Url::parse(s).ok());
            if !url.is_some_and(|url| matches!(url.scheme(), "http" | "https")) {
                return Err("Pi MCP requires an HTTP or HTTPS URL");
            }
            Ok("streamable-http")
        }
        Some("stdio") | None
            if value
                .get("command")
                .and_then(JsonValue::as_str)
                .is_some_and(|s| !s.trim().is_empty()) =>
        {
            if value.get("args").is_some_and(|args| {
                !args
                    .as_array()
                    .is_some_and(|items| items.iter().all(JsonValue::is_string))
            }) {
                return Err("Pi MCP arguments must be an array of strings");
            }
            Ok("stdio")
        }
        _ => Err("Pi MCP requires a stdio command or a streamable HTTP URL"),
    }
}

pub(crate) fn replace_pi_fragment(content: &str, name: &str, next: &str) -> Result<String, String> {
    let range = json_mcp_range(content, "mcpServers", name)?;
    let next = next.trim();
    unique_object(next)?;
    let value = serde_json::from_str(next).map_err(|_| "Invalid Pi MCP entry")?;
    pi_transport(&value)?;
    let mut saved = content.to_owned();
    saved.replace_range(range, next);
    Ok(saved)
}

fn antigravity_address(value: &JsonValue) -> Result<Option<&str>, String> {
    let read = |key| value.get(key).map(|url| {
        url.as_str().filter(|url| !url.trim().is_empty())
            .ok_or_else(|| "Antigravity MCP address must be a non-empty string".to_string())
    }).transpose();
    let url = read("url")?;
    let server_url = read("serverUrl")?;
    if matches!((url, server_url), (Some(url), Some(server_url)) if url != server_url) {
        return Err("Antigravity MCP entry has conflicting HTTP addresses".to_string());
    }
    Ok(url.or(server_url))
}

pub(crate) fn validate_antigravity_fragment(content: &str) -> Result<(), String> {
    let value: JsonValue = serde_json::from_str(content).map_err(|_| "Antigravity MCP entry must be valid JSON")?;
    if !value.is_object() {
        return Err("Antigravity MCP entry must be a JSON object".to_string());
    }
    antigravity_address(&value).map(|_| ())
}

fn parse_generic_mcp_content(
    format: &ToolCapabilityFormat,
    raw_source_path: &str,
    content: &str,
) -> Result<Vec<McpServerInfo>, String> {
    match format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => {
            let value = parse_json_value_for_format(format, content)
                .map_err(|error| format!("malformed: {}", error))?;
            parse_servers_from_json_value(&value, raw_source_path)
        }
        ToolCapabilityFormat::Unknown => {
            let value: JsonValue =
                serde_json::from_str(content).map_err(|error| format!("malformed: {}", error))?;
            parse_servers_from_json_value(&value, raw_source_path)
        }
        ToolCapabilityFormat::Toml => {
            let value: toml::Value = content
                .parse()
                .map_err(|error: toml::de::Error| format!("malformed: {}", error))?;
            let json =
                serde_json::to_value(value).map_err(|error| format!("malformed: {}", error))?;
            parse_servers_from_json_value(&json, raw_source_path)
        }
        ToolCapabilityFormat::Yaml => {
            let value: serde_yaml::Value =
                serde_yaml::from_str(content).map_err(|error| format!("malformed: {}", error))?;
            let json =
                serde_json::to_value(value).map_err(|error| format!("malformed: {}", error))?;
            parse_servers_from_json_value(&json, raw_source_path)
        }
        _ => Ok(vec![]),
    }
}

fn toml_value_at_path<'a>(value: &'a toml::Value, path: &[String]) -> Option<&'a toml::Value> {
    let mut current = value;
    for segment in path {
        current = current.get(segment)?;
    }
    Some(current)
}

fn jsonc_mcp_key(format: &ToolCapabilityFormat, path: &str) -> Option<String> {
    if *format != ToolCapabilityFormat::Jsonc {
        return None;
    }
    source_locator(path).filter(|key| matches!(key.as_str(), "mcp" | "mcpServers" | "servers"))
}

type JsonEntries<'a> = std::collections::BTreeMap<String, &'a serde_json::value::RawValue>;

fn unique_object(normalized: &str) -> Result<JsonEntries<'_>, String> {
    use serde::de::{MapAccess, Visitor};
    use serde::Deserializer;

    // A name may recur across files, but cannot identify one of two entries in the same file.
    struct Entries;
    impl<'de> Visitor<'de> for Entries {
        type Value = JsonEntries<'de>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("MCP entries with unique names")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut result = JsonEntries::new();
            while let Some((key, raw)) = map.next_entry()? {
                if result.insert(key, raw).is_some() {
                    return Err(serde::de::Error::custom("duplicate MCP name"));
                }
            }
            Ok(result)
        }
    }
    let mut input = serde_json::Deserializer::from_str(normalized);
    let entries = (&mut input).deserialize_map(Entries)
        .map_err(|_| "malformed: invalid or ambiguous MCP configuration")?;
    input.end().map_err(|_| "malformed: trailing data in MCP configuration")?;
    Ok(entries)
}

// In V1 a server can itself be named "servers". Only descend into a
// server map, never the command or environment of a single V1 entry.
fn json_mcp_section<'a>(normalized: &'a str, key: &str) -> Result<(JsonEntries<'a>, bool), String> {
    let entries = json_mcp_entries(normalized, key)?;
    if key == "mcp" {
        if let Some(section) = entries.get("servers") {
            let inner = unique_object(section.get())?;
            let legacy = inner.iter().any(|(field, raw)| match field.as_str() {
                "type" | "url" | "command" | "enabled" => !raw.get().starts_with('{'),
                _ => false,
            });
            if !legacy {
                if !inner.values().all(|raw| raw.get().starts_with('{')) {
                    return Err("malformed: ambiguous OpenCode MCP configuration".into());
                }
                return Ok((inner, true));
            }
        }
    }
    Ok((entries, false))
}

pub(crate) fn uses_nested_mcp(capability: &ToolCapability, full: &str) -> bool {
    jsonc_mcp_key(&capability.format, &capability.source_path).as_deref() == Some("mcp")
        && super::normalize_jsonc(full)
            .and_then(|text| json_mcp_section(&text, "mcp").map(|(_, nested)| nested))
            .unwrap_or(false)
}

fn json_mcp_entries<'a>(normalized: &'a str, key: &str) -> Result<JsonEntries<'a>, String> {
    match unique_object(normalized)?.get(key) {
        Some(section) => unique_object(section.get()),
        None => Ok(JsonEntries::new()),
    }
}

// The normalized copy keeps offsets into the original, including non-ASCII comments.
fn json_mcp_range(
    normalized: &str,
    key: &str,
    name: &str,
) -> Result<std::ops::Range<usize>, String> {
    let (entries, _) = json_mcp_section(normalized, key)?;
    let raw = entries
        .get(name)
        .ok_or("MCP server configuration was not found")?
        .get();
    let start = raw.as_ptr() as usize - normalized.as_ptr() as usize;
    Ok(start..start + raw.len())
}

/// The section that currently holds the servers. Sources without a locator can have several candidates.
pub(crate) fn server_section(capability: &ToolCapability, content: &str) -> String {
    let raw = &capability.source_path;
    let path = match capability.format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => {
            parse_json_value_for_format(&capability.format, content).ok()
        }
        ToolCapabilityFormat::Yaml => serde_yaml::from_str(content).ok(),
        ToolCapabilityFormat::Toml => {
            return source_text::toml_path(raw, content)
                .unwrap_or_default()
                .join(".");
        }
        _ => None,
    }
    .and_then(|value: JsonValue| json_mcp_servers(&value, raw).map(|(_, path)| path));
    path.unwrap_or_default().join(".")
}

pub fn extract_server_fragment(
    format: &ToolCapabilityFormat,
    raw_source_path: &str,
    content: &str,
    server_name: &str,
) -> Result<String, String> {
    match format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => {
            let range = source_text::json_range(format, raw_source_path, content, server_name)?;
            Ok(content[range].to_string())
        }
        ToolCapabilityFormat::Toml => {
            let path = source_text::toml_path(raw_source_path, content)?;
            source_text::toml_fragment(content, &path, server_name)
        }
        ToolCapabilityFormat::Yaml => {
            source_text::yaml_fragment(raw_source_path, content, server_name)
        }
        _ => Err("Unsupported MCP configuration format".to_string()),
    }
}

/// One entry below `section`, for files no tool declares, such as those of a project.
pub(crate) fn entry_at(
    format: &ToolCapabilityFormat,
    section: &[String],
    content: &str,
    name: &str,
) -> Result<String, String> {
    match format {
        ToolCapabilityFormat::Toml => source_text::toml_fragment(content, section, name),
        _ => source_text::json_range_at(section, content, name)
            .map(|range| content[range].to_string()),
    }
}

pub(crate) fn replace_entry_at(
    format: &ToolCapabilityFormat,
    section: &[String],
    content: &str,
    name: &str,
    next: &str,
) -> Result<String, String> {
    match format {
        ToolCapabilityFormat::Toml => source_text::replace_toml(content, section, name, next, true),
        _ => {
            let range = source_text::json_range_at(section, content, name)?;
            source_text::replace_json_range(format, content, range, next)
        }
    }
}

pub(crate) fn extract_capability_fragment(
    capability: &ToolCapability,
    content: &str,
    name: &str,
) -> Result<String, String> {
    if matches!(capability.id.as_str(), "grok-tui-mcp" | "trae-cli-mcp") {
        return client_toml_fragment(content, name);
    }
    if is_pi_mcp_config(capability) {
        return Ok(content[json_mcp_range(content, "mcpServers", name)?].to_owned());
    }
    if is_antigravity_mcp(capability) {
        return Ok(antigravity_json::original(content, name)?.get().to_string());
    }
    if let Some(source) = cordis::Source::for_capability(capability) {
        return source.fragment(content, name).map(|(_, text)| text);
    }
    extract_server_fragment(&capability.format, &capability.source_path, content, name)
}

pub fn replace_server_fragment(
    format: &ToolCapabilityFormat,
    raw_source_path: &str,
    full_content: &str,
    server_name: &str,
    fragment_content: &str,
) -> Result<String, String> {
    match format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => source_text::replace_json(
            format,
            raw_source_path,
            full_content,
            server_name,
            fragment_content,
        ),
        ToolCapabilityFormat::Toml => {
            let path = source_text::toml_path(raw_source_path, full_content)?;
            source_text::replace_toml(full_content, &path, server_name, fragment_content, true)
        }
        ToolCapabilityFormat::Yaml => source_text::replace_yaml(
            raw_source_path,
            full_content,
            server_name,
            fragment_content,
        ),
        _ => Err("Unsupported MCP configuration format for saving".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool_capabilities::{
        ToolCapabilitySourceConfidence, ToolCapabilitySourceKind, ToolSourceDiagnosticState,
    };

    fn mcp_capability(path: String, format: ToolCapabilityFormat) -> ToolCapability {
        ToolCapability {
            id: "mcp".to_string(),
            kind: ToolCapabilityKind::Mcp,
            scope: ToolCapabilityScope::Global,
            access: ToolCapabilityAccess::ReadOnly,
            format,
            source_path: path,
            label: "MCP".to_string(),
            diagnostics: vec![ToolSourceDiagnosticState::Loaded],
            source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
            notes: String::new(),
            source_kind: ToolCapabilitySourceKind::FeatureSource,
            primary_config_dir: None,
            supporting_sources: vec![],
            action_evidence: vec![],
        }
    }

    #[test]
    fn address_key_matches_only_the_same_full_address() {
        let key = |value: JsonValue| parse_mcp_server("kb", &value).address_key;
        let base = key(serde_json::json!({"url": "https://kb.example.com/mcp"}));
        assert!(base.as_ref().is_some_and(|key| !key.contains("example")));
        assert_eq!(base, key(serde_json::json!({"serverUrl": "https://KB.example.com/mcp/"})));
        for other in ["https://kb.example.com/other", "https://kb.example.com/mcp?project=a"] {
            assert_ne!(base, key(serde_json::json!({ "url": other })));
        }
        assert_eq!(None, key(serde_json::json!({"url": "https://${HOST}/mcp"})));
        assert_eq!(None, key(serde_json::json!({"command": "npx"})));
    }

    #[test]
    fn server_section_of_the_wrong_type_is_malformed_not_empty() {
        let read = |content: &str| {
            parse_generic_mcp_content(&ToolCapabilityFormat::Json, "/tmp/mcp.json#mcpServers", content)
        };
        assert!(read(r#"{"mcpServers": []}"#).is_err_and(|error| error.starts_with("malformed:")));
        assert!(read(r#"{"mcpServers": null}"#).unwrap().is_empty());
        assert!(read("{}").unwrap().is_empty());
        // Codex declares its file without naming the section.
        let codex = |content: &str| {
            parse_generic_mcp_content(&ToolCapabilityFormat::Toml, "/tmp/config.toml", content)
        };
        assert!(codex("mcp_servers = \"oops\"").is_err_and(|error| error.starts_with("malformed:")));
        assert!(codex("model = \"x\"").unwrap().is_empty());
    }

    #[test]
    fn parses_json_locator_without_env_values() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        fs::write(
            &path,
            r#"{"mcpServers":{"demo":{"command":"node","env":{"API_KEY":"secret"}}}}"#,
        )
        .unwrap();
        let servers = parse_mcp_servers_for_capability(&mcp_capability(
            format!("{}#mcpServers", path.to_string_lossy()),
            ToolCapabilityFormat::Json,
        ))
        .unwrap();

        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "demo");
        assert_eq!(servers[0].env_keys, vec!["API_KEY".to_string()]);
        assert!(!format!("{servers:?}").contains("secret"));
    }

    #[test]
    fn jsonc_mcp_rejects_ambiguous_names_and_preserves_neighbor_bytes() {
        let source = r#"{"mcp":{/* 中文 */"one":{}, "two":{"keep":1.234567890123456789},}}"#;
        let replace = |raw: &str, fragment: &str| {
            replace_server_fragment(&ToolCapabilityFormat::Jsonc, "#mcp", raw, "one", fragment)
        };
        let value = r#"{"enabled":false}"#;
        assert_eq!(replace(source, value).unwrap(), source.replace("{}", value));
        assert!(replace(source, "{} // comment }").is_err());
        assert!(replace(source, "// note\n{}").is_err());
        assert!(replace(source, "/* note */ {}").is_err());
        assert!(replace(source, "{/* note */}").is_ok());
        assert!(replace(r#"{"mcp":{"one":{},"one":{}}}"#, value).is_err());
        assert!(replace(r#"{"mcp":{"one":{}},"mcp":{}}"#, value).is_err());
        let capability = mcp_capability("test.json#mcp".into(), ToolCapabilityFormat::Jsonc);
        let parsed = parse_mcp_source_content(&capability,
            r#"{"mcp":{"one":{"type":"remote","url":"https://example.org/private-path","environment":{"NAME":"private-value"}}}}"#,
        ).unwrap();
        assert_eq!(parsed.servers[0].env_keys, ["NAME"]);
        assert!(!format!("{:?}", parsed.servers).contains("private-"));
    }

    #[test]
    fn opencode_v1_servers_is_a_name_and_v2_servers_is_a_map() {
        let cap = mcp_capability("opencode.jsonc#mcp".into(), ToolCapabilityFormat::Jsonc);
        let single = r#"{"mcp":{"servers":{"enabled":false,"type":"local","command":["test"]}}}"#;
        let server = &parse_mcp_source_content(&cap, single).unwrap().servers[0];
        assert_eq!(server.name, "servers");
        assert_eq!((server.server_type.as_str(), server.command.as_deref()), ("stdio", Some("test")));
        assert!(!server.enabled);
        assert!(!uses_nested_mcp(&cap, single));
        let nested =
            r#"{"mcp":{"servers":{"type":{"disabled":true},"servers":{"disabled":false}}}}"#;
        let parsed = parse_mcp_source_content(&cap, nested).unwrap();
        assert_eq!(parsed.servers.len(), 2);
        assert!(parsed
            .servers
            .iter()
            .any(|s| s.name == "type" && !s.enabled));
        assert!(uses_nested_mcp(&cap, nested));
        for bad in [
            r#"{"mcp":{"servers":{"x":{},"x":{}}}}"#,
            r#"{"mcp":{"servers":{"x":false}}}"#,
        ] {
            assert!(parse_mcp_source_content(&cap, bad).is_err());
        }
    }

    #[test]
    fn parses_jsonc_locator_and_fragment_roundtrip() {
        let content = r#"{
  // OpenCode user config
  "mcp": {
    "demo": {
      "command": "node",
      "args": [
        "server.js",
      ],
    },
    "other": {
      "command": "python"
    },
  },
}"#;
        let servers = {
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join("opencode.jsonc");
            fs::write(&path, content).unwrap();
            parse_mcp_servers_for_capability(&mcp_capability(
                format!("{}#mcp", path.to_string_lossy()),
                ToolCapabilityFormat::Jsonc,
            ))
            .unwrap()
        };

        assert_eq!(servers.len(), 2);
        assert!(servers.iter().any(|server| server.name == "demo"));

        let fragment =
            extract_server_fragment(&ToolCapabilityFormat::Jsonc, "#mcp", content, "demo").unwrap();
        assert!(fragment.contains("\"server.js\""));
        assert!(!fragment.contains("python"));

        let saved = replace_server_fragment(
            &ToolCapabilityFormat::Jsonc,
            "#mcp",
            content,
            "demo",
            r#"{
  // edited fragment
  "command": "deno",
}"#,
        )
        .unwrap();
        assert!(saved.contains("\"command\": \"deno\""));
        assert!(saved.contains("\"command\": \"python\""));
        assert!(!saved.contains("\"command\": \"node\""));
    }

    #[test]
    fn parses_toml_bracket_locator_and_fragment_roundtrip() {
        let content = r#"
[mcp.demo]
command = "node"

[mcp.other]
command = "python"
"#;
        let servers = {
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join("config.toml");
            fs::write(&path, content).unwrap();
            parse_mcp_servers_for_capability(&mcp_capability(
                format!("{}#[mcp]", path.to_string_lossy()),
                ToolCapabilityFormat::Toml,
            ))
            .unwrap()
        };

        assert_eq!(servers.len(), 2);
        assert!(servers.iter().any(|server| server.name == "demo"));

        let fragment =
            extract_server_fragment(&ToolCapabilityFormat::Toml, "#[mcp]", content, "demo")
                .unwrap();
        assert!(fragment.contains("[mcp.demo]"));
        assert!(!fragment.contains("python"));

        let saved = replace_server_fragment(
            &ToolCapabilityFormat::Toml,
            "#[mcp]",
            content,
            "demo",
            r#"[mcp.demo]
command = "deno"
"#,
        )
        .unwrap();
        assert!(saved.contains("command = \"deno\""));
        assert!(saved.contains("command = \"python\""));
        assert!(!saved.contains("command = \"node\""));
    }

    #[test]
    fn untyped_entry_with_a_url_is_reported_as_http() {
        let kind = |text| parse_mcp_server("x", &serde_json::from_str(text).unwrap()).server_type;
        assert_eq!(kind(r#"{"url":"https://example.com/mcp"}"#), "http");
        assert_eq!(kind(r#"{"command":"node"}"#), "stdio");
        assert_eq!(kind(r#"{"type":"sse","url":"https://example.com"}"#), "sse");
    }

    #[test]
    fn concrete_source_path_keeps_project_relative_paths() {
        let path = concrete_source_path(".cursor/mcp.json").expect("expected relative path");

        assert!(path.ends_with(".cursor/mcp.json"));
    }

    #[test]
    fn trae_invalid_transport_does_not_hide_other_entries() {
        let text = "[mcp_servers.broken]\nenabled=false\n[mcp_servers.good]\ncommand='test'\n";
        let parsed = parse_client_toml(text, true).unwrap();
        assert!(parsed.has_warnings);
        assert_eq!(parsed.servers.len(), 1);
        assert_eq!(parsed.servers[0].name, "good");
        assert!(validate_trae_config(text).is_err());
    }

    #[test]
    fn grok_toml_surrounding_and_inline_entries() {
        for source in [
            "x = 'a'\n[foo]\nx=3\n[mcp_servers.one]\ncommand='one'\n[mcp_servers.same]\ncommand='before'\n[mcp_servers.same.env]\nK='ok'\n[mcp_servers.two]\ncommand='two'\n",
            "[mcp_servers]\nsame = { command='before', env = { K='ok' } }\nother={command='two'}\n",
            "mcp_servers = { same = {command='before'}, other={ command='two'} }\n",
            "mcp_servers.same.command='before'\nmcp_servers.other.command='two'\n",
            "[mcp_servers.'a.b']\ncommand='one'\n[mcp_servers.same]\ncommand='before'\n\n[other]\nx=1\n"
        ] {
            let snippet = client_toml_fragment(source, "same").unwrap();
            let saved = replace_client_toml_fragment(source, "same", &snippet.replace("before", "after")).unwrap();
            assert_eq!(saved, source.replace("before", "after"));
        }
    }
}
