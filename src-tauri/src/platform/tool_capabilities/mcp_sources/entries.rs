// Purpose: Add or remove one MCP entry in its source text and prove that nothing else changed.

use super::{
    candidate_paths, cordis, json_mcp_servers, source_text, uses_nested_mcp, ToolCapability,
    ToolCapabilityFormat,
};
use crate::platform::tool_capabilities::{
    normalize_jsonc, parse_json_value_for_format, strip_jsonc_comments,
};
use serde::Serialize;
use serde_json::Value;
use std::ops::Range;

pub(crate) const EXISTS: &str = "mcp_exists";
pub(crate) const NOT_PRESERVED: &str = "mcp_not_preserved";
const UNREADABLE: &str = "mcp_unreadable";
const GONE: &str = "mcp_gone";

/// One step from the root of a file to something in it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    Key(String),
    Index(usize),
}

impl Step {
    pub fn of<'a>(&self, value: &'a Value) -> Option<&'a Value> {
        match self {
            Step::Key(key) => value.get(key),
            Step::Index(index) => value.get(index),
        }
    }

    fn of_mut<'a>(&self, value: &'a mut Value) -> Option<&'a mut Value> {
        match self {
            Step::Key(key) => value.get_mut(key),
            Step::Index(index) => value.get_mut(index),
        }
    }

    fn remove_from(&self, value: &mut Value) -> Option<Value> {
        match (self, value) {
            (Step::Key(key), Value::Object(map)) => map.remove(key),
            (Step::Index(index), Value::Array(list)) if *index < list.len() => {
                Some(list.remove(*index))
            }
            _ => None,
        }
    }
}

/// Where the entries live. A file without any gets the section its tool reads.
fn section(capability: &ToolCapability, content: &str) -> Result<Vec<String>, String> {
    let raw = &capability.source_path;
    if uses_nested_mcp(capability, content) {
        return Ok(vec!["mcp".into(), "servers".into()]);
    }
    let value = value(&capability.format, content)?;
    if let Some((_, path)) = json_mcp_servers(&value, raw) {
        return Ok(path);
    }
    let mut candidates = candidate_paths(raw);
    let path = match capability.format {
        _ if candidates.len() == 1 => candidates.remove(0),
        ToolCapabilityFormat::Toml | ToolCapabilityFormat::Yaml => vec!["mcp_servers".into()],
        _ => vec!["mcpServers".into()],
    };
    Ok(path)
}

pub(crate) fn value(format: &ToolCapabilityFormat, content: &str) -> Result<Value, String> {
    let empty = content.trim().is_empty();
    match format {
        _ if empty => Ok(Value::Object(Default::default())),
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => {
            parse_json_value_for_format(format, content).map_err(|_| UNREADABLE.to_string())
        }
        ToolCapabilityFormat::Toml => {
            let value: toml::Value = content.parse().map_err(|_| UNREADABLE)?;
            serde_json::to_value(value).map_err(|_| UNREADABLE.into())
        }
        ToolCapabilityFormat::Yaml => {
            match serde_yaml::from_str(content).map_err(|_| UNREADABLE)? {
                Value::Null => Ok(Value::Object(Default::default())),
                value => Ok(value),
            }
        }
        _ => Err(UNREADABLE.into()),
    }
}

/// One entry as the file has it, secrets included.
pub(crate) fn read(capability: &ToolCapability, content: &str, name: &str) -> Result<Value, String> {
    if let Some(source) = cordis::Source::for_capability(capability) {
        let mut entries = source.entries(content).map_err(|_| UNREADABLE)?;
        return entries.values.remove(name).ok_or_else(|| GONE.into());
    }
    let path = section(capability, content)?;
    let whole = value(&capability.format, content)?;
    let servers = path.iter().try_fold(&whole, |value, key| value.get(key));
    let entry = servers.and_then(|servers| servers.get(name));
    entry.cloned().ok_or_else(|| GONE.into())
}

pub(crate) fn insert(
    capability: &ToolCapability,
    content: &str,
    name: &str,
    entry: &Value,
) -> Result<String, String> {
    if let Some(source) = cordis::Source::for_capability(capability) {
        return source.insert(content, name, entry);
    }
    let path = section(capability, content)?;
    let mut expected = value(&capability.format, content)?;
    let mut servers = &mut expected;
    for key in &path {
        let object = servers.as_object_mut().ok_or(UNREADABLE)?;
        let next = object.entry(key.clone()).or_insert(Value::Null);
        if next.is_null() {
            *next = Value::Object(Default::default());
        }
        servers = next;
    }
    let servers = servers.as_object_mut().ok_or(UNREADABLE)?;
    if servers.contains_key(name) {
        return Err(EXISTS.into());
    }
    servers.insert(name.to_string(), entry.clone());
    let saved = match capability.format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => {
            insert_json(content, &path, name, entry)?
        }
        ToolCapabilityFormat::Toml => source_text::insert_toml(content, &path, name, entry)?,
        ToolCapabilityFormat::Yaml => source_text::insert_yaml(content, &path, name, entry)?,
        _ => return Err(UNREADABLE.into()),
    };
    unchanged_otherwise(capability, &saved, &expected)?;
    Ok(saved)
}

pub(crate) fn remove(
    capability: &ToolCapability,
    content: &str,
    name: &str,
) -> Result<String, String> {
    if let Some(source) = cordis::Source::for_capability(capability) {
        return source.remove(content, name);
    }
    let path = section(capability, content)?;
    let mut expected = value(&capability.format, content)?;
    let servers = path
        .iter()
        .try_fold(&mut expected, |value, key| value.get_mut(key));
    servers
        .and_then(Value::as_object_mut)
        .and_then(|servers| servers.remove(name))
        .ok_or("MCP server configuration was not found")?;
    let saved = match capability.format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => {
            let mut steps: Vec<_> = path.iter().cloned().map(Step::Key).collect();
            steps.push(Step::Key(name.to_string()));
            remove_json(content, &steps)?
        }
        ToolCapabilityFormat::Toml => source_text::remove_toml(content, &path, name)?,
        ToolCapabilityFormat::Yaml => source_text::remove_yaml(content, &path, name)?,
        _ => return Err(UNREADABLE.into()),
    };
    unchanged_otherwise(capability, &saved, &expected)?;
    Ok(saved)
}

/// Removes whatever `path` leads to, in any file, and proves that nothing else changed.
pub(crate) fn remove_at(
    format: &ToolCapabilityFormat,
    content: &str,
    path: &[Step],
) -> Result<String, String> {
    // What held only this entry can read as empty, as null or as missing.
    fn trimmed(mut value: Value, mut holders: &[Step]) -> Value {
        while let Some((step @ Step::Key(_), above)) = holders.split_last() {
            let holder = above.iter().try_fold(&mut value, |value, step| step.of_mut(value));
            let Some(holder) = holder else { break };
            match step.of(holder) {
                Some(Value::Array(list)) if !list.is_empty() => break,
                Some(Value::Object(map)) if !map.is_empty() => break,
                _ => step.remove_from(holder),
            };
            holders = above;
        }
        value
    }
    let (last, holders) = path.split_last().ok_or(NOT_PRESERVED)?;
    let mut expected = value(format, content)?;
    holders
        .iter()
        .try_fold(&mut expected, |value, step| step.of_mut(value))
        .and_then(|holder| last.remove_from(holder))
        .ok_or(NOT_PRESERVED)?;
    let saved = match format {
        ToolCapabilityFormat::Json | ToolCapabilityFormat::Jsonc => remove_json(content, path)?,
        ToolCapabilityFormat::Toml => source_text::remove_toml_at(content, path)?,
        ToolCapabilityFormat::Yaml => source_text::remove_yaml_at(content, path)?,
        _ => return Err(NOT_PRESERVED.into()),
    };
    let after = value(format, &saved).map_err(|_| NOT_PRESERVED)?;
    if trimmed(after, holders) == trimmed(expected, holders) {
        Ok(saved)
    } else {
        Err(NOT_PRESERVED.into())
    }
}

fn unchanged_otherwise(
    capability: &ToolCapability,
    saved: &str,
    expected: &Value,
) -> Result<(), String> {
    // An emptied section can read as missing or as null. Neither changes what a tool loads.
    fn trimmed(value: &Value) -> Value {
        match value {
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(key, value)| (key.clone(), trimmed(value)))
                    .filter(|(key, value)| !is_section(key) || !is_empty(value))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    fn is_section(key: &str) -> bool {
        matches!(key, "mcpServers" | "mcp_servers" | "mcp" | "servers")
    }
    fn is_empty(value: &Value) -> bool {
        value.is_null() || value.as_object().is_some_and(|map| map.is_empty())
    }
    let saved = value(&capability.format, saved).map_err(|_| NOT_PRESERVED)?;
    if saved == *expected || trimmed(&saved) == trimmed(expected) {
        Ok(())
    } else {
        Err(NOT_PRESERVED.into())
    }
}

// ── JSON ───────────────────────────────────────────────────────────

struct Member {
    /// Empty for an item of a list.
    key: Range<usize>,
    value: Range<usize>,
}

/// The members of the object or list that starts at `at`, and where it closes.
/// `text` has comments blanked and is known to be valid.
fn members(text: &str, at: usize) -> Option<(Vec<Member>, usize)> {
    let bytes = text.as_bytes();
    let skip = |mut i: usize, also: &[u8]| {
        while bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_whitespace() || also.contains(b))
        {
            i += 1;
        }
        i
    };
    let string = |mut i: usize| {
        i += 1;
        while *bytes.get(i)? != b'"' {
            i += if bytes[i] == b'\\' { 2 } else { 1 };
        }
        Some(i + 1)
    };
    let mut found = Vec::new();
    let close = match *bytes.get(at)? {
        b'{' => b'}',
        b'[' => b']',
        _ => return None,
    };
    let mut i = skip(at + 1, b",");
    while *bytes.get(i)? != close {
        let key = if close == b'}' { i..string(i)? } else { i..i };
        let start = skip(key.end, if close == b'}' { b":" } else { b"" });
        let mut depth = 0usize;
        let mut end = start;
        loop {
            match *bytes.get(end)? {
                b'"' => {
                    end = string(end)?;
                    if depth == 0 {
                        break;
                    }
                    continue;
                }
                b'{' | b'[' => depth += 1,
                b'}' | b']' if depth == 0 => break,
                b'}' | b']' => {
                    depth -= 1;
                    if depth == 0 {
                        end += 1;
                        break;
                    }
                }
                b',' if depth == 0 => break,
                b if depth == 0 && b.is_ascii_whitespace() => break,
                _ => {}
            }
            end += 1;
        }
        found.push(Member {
            key,
            value: start..end,
        });
        i = skip(end, b",");
    }
    Some((found, i))
}

fn key_of(text: &str, member: &Member) -> Option<String> {
    serde_json::from_str(&text[member.key.clone()]).ok()
}

fn position(text: &str, inside: &[Member], step: &Step) -> Option<usize> {
    match step {
        Step::Key(name) => inside
            .iter()
            .position(|member| key_of(text, member).as_ref() == Some(name)),
        Step::Index(index) => (*index < inside.len()).then_some(*index),
    }
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The whitespace before `at`, when nothing else is on its line.
fn indent_at(text: &str, at: usize) -> Option<&str> {
    let before = &text[line_start(text, at)..at];
    before
        .bytes()
        .all(|b| matches!(b, b' ' | b'\t'))
        .then_some(before)
}

fn insert_json(
    content: &str,
    path: &[String],
    name: &str,
    entry: &Value,
) -> Result<String, String> {
    let mut content = content.to_string();
    if content.trim().is_empty() {
        content = "{}\n".into();
    }
    let blank = strip_jsonc_comments(&content).map_err(|_| UNREADABLE)?;
    let root = blank.find('{').ok_or(UNREADABLE)?;
    let (root_members, _) = members(&blank, root).ok_or(UNREADABLE)?;
    let unit = root_members
        .first()
        .and_then(|member| indent_at(&content, member.key.start))
        .filter(|indent| !indent.is_empty())
        .unwrap_or("  ")
        .to_string();
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    // Follow the path as far as the file has it. What is missing becomes part of the new entry.
    let mut object = root;
    let mut missing = path;
    while let Some((key, rest)) = missing.split_first() {
        let (inside, _) = members(&blank, object).ok_or(UNREADABLE)?;
        let Some(next) = inside
            .iter()
            .find(|member| key_of(&blank, member).as_deref() == Some(key))
        else {
            break;
        };
        if !blank[next.value.clone()].starts_with('{') {
            return Err(NOT_PRESERVED.into());
        }
        object = next.value.start;
        missing = rest;
    }
    let mut keys = missing.iter().map(String::as_str).chain([name]);
    let first = keys.next().unwrap_or(name);
    let rest: Vec<&str> = keys.collect();
    let value = rest.iter().rev().fold(entry.clone(), |value, key| {
        Value::Object([(key.to_string(), value)].into_iter().collect())
    });

    let (inside, close) = members(&blank, object).ok_or(UNREADABLE)?;
    let outer = indent_at(&content, close)
        .or_else(|| {
            let start = line_start(&content, object);
            let line = &content[start..object];
            Some(&line[..line.len() - line.trim_start().len()])
        })
        .unwrap_or_default()
        .to_string();
    let indent = inside
        .first()
        .and_then(|member| indent_at(&content, member.key.start))
        .map_or_else(|| format!("{outer}{unit}"), str::to_string);
    let key = serde_json::to_string(first).map_err(|_| UNREADABLE)?;
    let text = format!("{key}: {}", pretty(&value, &unit)?)
        .lines()
        .map(|line| format!("{indent}{line}"))
        .collect::<Vec<_>>()
        .join(newline);

    let Some(last) = inside.last() else {
        // Comments in an otherwise empty object stay above the new entry.
        let body = content[object + 1..close].trim_end();
        let next = format!("{body}{newline}{text}{newline}{outer}");
        content.replace_range(object + 1..close, &next);
        return Ok(content);
    };
    let end = last.value.end;
    let comma = blank[end..close].trim_start().starts_with(',');
    // A comment at the end of the line belongs to the entry before.
    let rest = &blank[end..close];
    let line = rest.find('\n').unwrap_or(rest.len());
    let alone = rest[..line].trim_matches([' ', '\t', '\r', ',']).is_empty();
    let at = if alone && line < rest.len() {
        end + rest[..line].trim_end_matches('\r').len()
    } else {
        end
    };
    let trailing = if comma && at > end { "," } else { "" };
    let tail = if at == end && line == rest.len() {
        format!("{newline}{outer}")
    } else {
        String::new()
    };
    let mut saved = content[..end].to_string();
    if !comma || at == end {
        saved.push(',');
    }
    saved.push_str(&content[end..at]);
    saved.push_str(newline);
    saved.push_str(&text);
    saved.push_str(trailing);
    if tail.is_empty() {
        saved.push_str(&content[at..]);
    } else {
        saved.push_str(content[at..close].trim_end());
        saved.push_str(&tail);
        saved.push_str(&content[close..]);
    }
    Ok(saved)
}

/// Writes the fields in the order people expect: how it connects first, secrets later.
pub(super) struct Ordered<'a>(pub &'a Value);

pub(super) fn ordered(map: &serde_json::Map<String, Value>) -> Vec<(&String, &Value)> {
    const FIRST: [&str; 9] = [
        "id",
        "name",
        "type",
        "transport",
        "serverName",
        "command",
        "args",
        "url",
        "serverUrl",
    ];
    let mut fields: Vec<_> = map.iter().collect();
    fields.sort_by_key(|(key, _)| FIRST.iter().position(|first| first == key).unwrap_or(9));
    fields
}

impl Serialize for Ordered<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Value::Object(map) => {
                serializer.collect_map(ordered(map).into_iter().map(|(k, v)| (k, Ordered(v))))
            }
            Value::Array(items) => serializer.collect_seq(items.iter().map(Ordered)),
            other => other.serialize(serializer),
        }
    }
}

fn pretty(value: &Value, unit: &str) -> Result<String, String> {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(unit.as_bytes());
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    Ordered(value)
        .serialize(&mut serializer)
        .map_err(|_| UNREADABLE)?;
    String::from_utf8(out).map_err(|_| UNREADABLE.into())
}

fn remove_json(content: &str, path: &[Step]) -> Result<String, String> {
    let (last, path) = path.split_last().ok_or(NOT_PRESERVED)?;
    // Trailing commas are blanked here, so an entry is followed by at most one that counts.
    normalize_jsonc(content).map_err(|_| UNREADABLE)?;
    let blank = strip_jsonc_comments(content).map_err(|_| UNREADABLE)?;
    let mut object = blank.find(['{', '[']).ok_or(UNREADABLE)?;
    for step in path {
        let (inside, _) = members(&blank, object).ok_or(UNREADABLE)?;
        let next = position(&blank, &inside, step).ok_or(NOT_PRESERVED)?;
        object = inside[next].value.start;
    }
    let (inside, close) = members(&blank, object).ok_or(UNREADABLE)?;
    let at = position(&blank, &inside, last).ok_or(NOT_PRESERVED)?;
    let member = &inside[at];
    let comma = |from: usize| {
        let rest = &blank[from..close];
        let gap = rest.len() - rest.trim_start().len();
        rest[gap..].starts_with(',').then_some(from + gap)
    };
    let mut start = member.key.start;
    let mut end = comma(member.value.end).map_or(member.value.end, |comma| comma + 1);
    if indent_at(content, start).is_some() {
        start = line_start(content, start);
        let rest = &content[end..];
        let blanks = rest.len() - rest.trim_start_matches([' ', '\t', '\r']).len();
        if rest[blanks..].starts_with('\n') {
            end += blanks + 1;
        }
    }
    let mut saved = content.to_string();
    saved.replace_range(start..end, "");
    // The entry before is the last one now, and strict JSON has no comma there.
    if at + 1 == inside.len() && at > 0 && comma(member.value.end).is_none() {
        let before = comma(inside[at - 1].value.end).ok_or(NOT_PRESERVED)?;
        saved.replace_range(before..before + 1, "");
    }
    Ok(saved)
}
