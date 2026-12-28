// Purpose: Replace one MCP entry in its source text so that comments, order and other settings survive.

use super::entries::{ordered, Ordered, Step, NOT_PRESERVED};
use super::{
    candidate_paths, json_mcp_section, json_mcp_servers, jsonc_mcp_key, toml_value_at_path,
    unique_object,
};
use crate::platform::tool_capabilities::{
    normalize_jsonc, parse_json_value_for_format, ToolCapabilityFormat,
};
use saphyr::{MarkedYaml, SafelyIndex, YamlLoader};
use saphyr_parser::Parser;
use serde_json::Value as JsonValue;
use std::ops::Range;

const NOT_FOUND: &str = "MCP server configuration was not found";
const INVALID_YAML: &str = "Invalid YAML";
const YAML_NOT_PRESERVED: &str =
    "This YAML entry cannot be replaced on its own. Edit the whole file under Config files on the Agents page instead";

pub(super) fn json_range(
    format: &ToolCapabilityFormat,
    raw_source_path: &str,
    content: &str,
    name: &str,
) -> Result<Range<usize>, String> {
    let value = parse_json_value_for_format(format, content)?;
    if let Some(key) = jsonc_mcp_key(format, raw_source_path) {
        let normalized = normalize_jsonc(content)?;
        let (entries, _) = json_mcp_section(&normalized, &key)?;
        let raw = entries.get(name).ok_or(NOT_FOUND)?.get();
        let start = raw.as_ptr() as usize - normalized.as_ptr() as usize;
        return Ok(start..start + raw.len());
    }
    let (_, path) =
        json_mcp_servers(&value, raw_source_path).ok_or("MCP server collection was not found")?;
    json_range_at(&path, content, name)
}

pub(super) fn json_range_at(
    path: &[String],
    content: &str,
    name: &str,
) -> Result<Range<usize>, String> {
    let normalized = normalize_jsonc(content)?;
    let mut raw = normalized.as_str();
    for key in path.iter().map(String::as_str).chain([name]) {
        raw = unique_object(raw)?.get(key).ok_or(NOT_FOUND)?.get();
    }
    let start = raw.as_ptr() as usize - normalized.as_ptr() as usize;
    Ok(start..start + raw.len())
}

pub(super) fn replace_json(
    format: &ToolCapabilityFormat,
    raw_source_path: &str,
    content: &str,
    name: &str,
    next: &str,
) -> Result<String, String> {
    let range = json_range(format, raw_source_path, content, name)?;
    replace_json_range(format, content, range, next)
}

pub(super) fn replace_json_range(
    format: &ToolCapabilityFormat,
    content: &str,
    range: Range<usize>,
    next: &str,
) -> Result<String, String> {
    let fragment = next.trim();
    let normalized = normalize_jsonc(fragment)?;
    // Only the object belongs to the editable range. Outer comments would be
    // duplicated on the next save or consume a sibling on the same line.
    if !normalized.starts_with('{')
        || !normalized.ends_with('}')
        || !serde_json::from_str::<JsonValue>(&normalized).is_ok_and(|value| value.is_object())
    {
        return Err("MCP entry must be an object with comments inside it".into());
    }
    unique_object(&normalized)?;
    let mut saved = content.to_owned();
    saved.replace_range(range, fragment);
    // Strict JSON sources reject comments here.
    parse_json_value_for_format(format, &saved)?;
    Ok(saved)
}

pub(super) fn toml_path(raw_source_path: &str, content: &str) -> Result<Vec<String>, String> {
    let value: toml::Value = content.parse().map_err(|_| "Invalid TOML")?;
    candidate_paths(raw_source_path)
        .into_iter()
        .find(|path| toml_value_at_path(&value, path).is_some_and(toml::Value::is_table))
        .ok_or_else(|| "MCP server collection was not found".into())
}

fn toml_document(text: &str) -> Result<toml_edit::Document, String> {
    text.parse().map_err(|_| "Invalid TOML".into())
}

pub(super) fn toml_fragment(content: &str, path: &[String], name: &str) -> Result<String, String> {
    let doc = toml_document(content)?;
    let mut servers = doc.as_item();
    for key in path {
        servers = servers.get(key).ok_or("Missing TOML MCP entry")?;
    }
    let entry = servers
        .get(name)
        .filter(|entry| entry.is_table_like())
        .ok_or("Missing TOML MCP entry")?;
    // Do not carry unrelated top-level comments, credentials or tables into the editor.
    let mut section = toml_edit::Table::new();
    section.set_implicit(true);
    section.insert(name, entry.clone());
    for key in path.iter().skip(1).rev() {
        let mut parent = toml_edit::Table::new();
        parent.set_implicit(true);
        parent.insert(key, toml_edit::Item::Table(section));
        section = parent;
    }
    let mut fragment = toml_edit::Document::new();
    fragment.insert(
        path.first().ok_or("Missing TOML MCP entry")?,
        toml_edit::Item::Table(section),
    );
    Ok(fragment.to_string())
}

// Parsed fragment positions start at one. Keep the original positions of
// existing tables (including env and headers) among unrelated sections.
fn keep_table_positions(original: &toml_edit::Item, edited: &mut toml_edit::Item) {
    if let (Some(old), Some(new)) = (original.as_table(), edited.as_table_mut()) {
        if let Some(position) = old.position() {
            new.set_position(position);
        }
        for (key, child) in new.iter_mut() {
            if let Some(previous) = old.get(key.get()) {
                keep_table_positions(previous, child);
            } else if let Some(position) = old.position() {
                place_new_table(child, position);
            }
        }
    }
}

// A table added by the edit has no original position. Print it right after its parent.
fn place_new_table(item: &mut toml_edit::Item, position: usize) {
    if let Some(table) = item.as_table_mut() {
        table.set_position(position);
        for (_, child) in table.iter_mut() {
            place_new_table(child, position);
        }
    }
}

/// `bare` also accepts the fields of the entry without its table header.
pub(super) fn replace_toml(
    content: &str,
    path: &[String],
    name: &str,
    next: &str,
    bare: bool,
) -> Result<String, String> {
    let mut doc = toml_document(content)?;
    let fragment = toml_document(next)?;
    let mut selected = Some(fragment.as_item());
    for key in path.iter().map(String::as_str).chain([name]) {
        selected = selected
            .and_then(toml_edit::Item::as_table_like)
            .filter(|table| table.len() == 1)
            .and_then(|table| table.get(key));
    }
    let mut target = doc.as_item_mut();
    for key in path.iter().map(String::as_str).chain([name]) {
        target = target.get_mut(key).ok_or("Missing TOML MCP entry")?;
    }
    let edited: toml::Value = next.parse().map_err(|_| "Invalid TOML")?;
    let (mut replacement, edited) = match selected.filter(|item| item.is_table_like()) {
        Some(item) => {
            let mut value = &edited;
            for key in path.iter().map(String::as_str).chain([name]) {
                value = &value[key];
            }
            (item.clone(), value.clone())
        }
        None if bare
            && ["command", "type", "url"]
                .iter()
                .any(|key| fragment.contains_key(key)) =>
        {
            let mut table = fragment.as_table().clone();
            if let Some(original) = target.as_table() {
                *table.decor_mut() = original.decor().clone();
            }
            (toml_edit::Item::Table(table), edited)
        }
        None => return Err("Expected only the selected TOML MCP server table".into()),
    };
    let trailing = fragment.trailing().as_str().unwrap_or_default().trim_end();
    if !trailing.trim().is_empty() && !append_comment(&mut replacement, trailing) {
        return Err("Move the last comment above a setting of this MCP entry".into());
    }
    // Preserve sibling table order and reject edits that cannot stay in an inline table.
    keep_table_positions(target, &mut replacement);
    *target = replacement;
    let saved = doc.to_string();
    let mut expected: toml::Value = content.parse().map_err(|_| "Invalid TOML")?;
    let mut entry = &mut expected;
    for key in path.iter().map(String::as_str).chain([name]) {
        entry = entry.get_mut(key).ok_or("Missing TOML MCP entry")?;
    }
    *entry = edited;
    if saved.parse::<toml::Value>().ok().as_ref() != Some(&expected) {
        return Err("Cannot preserve unrelated TOML settings".into());
    }
    Ok(saved)
}

// A comment after the last setting belongs to the edited document, not to the entry itself.
fn append_comment(item: &mut toml_edit::Item, comment: &str) -> bool {
    if let Some(value) = item.as_value_mut() {
        let suffix = value
            .decor()
            .suffix()
            .and_then(|text| text.as_str())
            .unwrap_or_default();
        let suffix = format!("{suffix}\n{}", comment.trim_start_matches(['\r', '\n']));
        value.decor_mut().set_suffix(suffix);
        return true;
    }
    let Some(table) = item.as_table_mut() else {
        return false;
    };
    // Child tables are printed after the values of their parent.
    let key = table
        .iter()
        .filter(|(_, child)| !child.is_value())
        .last()
        .or_else(|| table.iter().last())
        .map(|(key, _)| key.to_owned());
    key.and_then(|key| table.get_mut(&key))
        .is_some_and(|child| append_comment(child, comment))
}

struct YamlEntry {
    range: Range<usize>,
    /// Indentation of a block mapping. Flow mappings such as `{command: node}` have none.
    indent: Option<String>,
}

fn yaml_path(raw_source_path: &str, content: &str) -> Result<Vec<String>, String> {
    let value: JsonValue = serde_yaml::from_str(content).map_err(|_| "Invalid YAML")?;
    json_mcp_servers(&value, raw_source_path)
        .map(|(_, path)| path)
        .ok_or_else(|| "MCP server collection was not found".into())
}

fn yaml_entry(content: &str, path: &[String], name: &str) -> Option<YamlEntry> {
    let mut loader = YamlLoader::<MarkedYaml>::default();
    Parser::new_from_str(content)
        .load(&mut loader, false)
        .ok()?;
    if loader.error().is_some() {
        return None;
    }
    let documents = loader.into_documents();
    let mut node = documents.first()?;
    for key in path.iter().map(String::as_str).chain([name]) {
        node = node.get(key)?;
    }
    // Saphyr offsets count characters, while Rust string ranges use bytes.
    let offset = |index| {
        content
            .char_indices()
            .map(|(i, _)| i)
            .chain([content.len()])
            .nth(index)
    };
    let start = offset(node.span.start.index())?;
    let end = offset(node.span.end.index())?;
    if content[start..].starts_with('{') {
        // The span of a flow mapping stops before its closing brace.
        return content[end..].starts_with('}').then(|| YamlEntry {
            range: start..end + 1,
            indent: None,
        });
    }
    let indent = content[..start].rsplit('\n').next()?;
    if !indent.chars().all(|c| c == ' ') {
        return None;
    }
    // Comments after the last field usually describe the next entry. In a block scalar the same
    // line is text, so check that the file means the same without it.
    let value: serde_yaml::Value = serde_yaml::from_str(content).ok()?;
    let mut text = content.get(start..end)?.trim_end();
    while let Some((before, last)) = text.rsplit_once('\n') {
        if !last.trim_start().starts_with('#') {
            break;
        }
        let mut without = content.to_owned();
        without.replace_range(start + before.len() + 1..start + text.len(), "");
        if serde_yaml::from_str(&without).ok().as_ref() != Some(&value) {
            break;
        }
        text = before.trim_end();
    }
    Some(YamlEntry {
        range: start..start + text.len(),
        indent: Some(indent.to_owned()),
    })
}

pub(super) fn yaml_fragment(
    raw_source_path: &str,
    content: &str,
    name: &str,
) -> Result<String, String> {
    let path = yaml_path(raw_source_path, content)?;
    if let Some(entry) = yaml_entry(content, &path, name) {
        let text = &content[entry.range];
        return Ok(match entry.indent {
            Some(indent) => text
                .lines()
                .map(|line| {
                    // A comment can be indented less than the entry.
                    line.strip_prefix(&indent)
                        .unwrap_or_else(|| line.trim_start_matches(' '))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            None => text.to_owned(),
        });
    }
    // An entry without its own text can be viewed, but replace_yaml rejects it.
    let mut full: serde_yaml::Value = serde_yaml::from_str(content).map_err(|_| INVALID_YAML)?;
    let value = yaml_value_mut(&mut full, &path, name).ok_or(NOT_FOUND)?;
    serde_yaml::to_string(value).map_err(|_| INVALID_YAML.into())
}

fn yaml_value_mut<'a>(
    root: &'a mut serde_yaml::Value,
    path: &[String],
    name: &str,
) -> Option<&'a mut serde_yaml::Value> {
    path.iter()
        .map(String::as_str)
        .chain([name])
        .try_fold(root, |value, key| value.get_mut(key))
}

pub(super) fn replace_yaml(
    raw_source_path: &str,
    content: &str,
    name: &str,
    next: &str,
) -> Result<String, String> {
    let path = yaml_path(raw_source_path, content)?;
    let entry = yaml_entry(content, &path, name).ok_or(YAML_NOT_PRESERVED)?;
    let fragment = next.trim();
    let replacement = match entry.indent {
        Some(indent) => {
            let newline = if content.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            next.trim_start_matches(['\r', '\n'])
                .trim_end()
                .lines()
                .enumerate()
                .map(|(i, line)| {
                    if i == 0 || line.is_empty() {
                        line.to_owned()
                    } else {
                        format!("{indent}{line}")
                    }
                })
                .collect::<Vec<_>>()
                .join(newline)
        }
        None if fragment.starts_with('{') && fragment.ends_with('}') => fragment.to_owned(),
        // JSON is valid inside a YAML flow mapping, block style is not.
        None => {
            let value: JsonValue = serde_yaml::from_str(next).map_err(|_| INVALID_YAML)?;
            serde_json::to_string(&value).map_err(|_| INVALID_YAML)?
        }
    };
    let mut saved = content.to_owned();
    saved.replace_range(entry.range, &replacement);
    // Parse the edit in place because an entry can refer to anchors elsewhere in the file.
    // Parser messages can quote configuration values, so they are not passed on.
    let mut before: serde_yaml::Value = serde_yaml::from_str(content).map_err(|_| INVALID_YAML)?;
    let mut after: serde_yaml::Value = serde_yaml::from_str(&saved).map_err(|_| INVALID_YAML)?;
    let edited = yaml_value_mut(&mut after, &path, name).ok_or(YAML_NOT_PRESERVED)?;
    if !edited.is_mapping() {
        return Err("MCP entry must be a YAML mapping".into());
    }
    *yaml_value_mut(&mut before, &path, name).ok_or(NOT_FOUND)? = edited.clone();
    // An anchor in this entry can be shared with other settings.
    if before != after {
        return Err(YAML_NOT_PRESERVED.into());
    }
    Ok(saved)
}

// ── Adding and removing ────────────────────────────────────────────
// `entries` checks afterwards that the file differs in this one entry only.

fn toml_item(value: &JsonValue) -> Option<toml_edit::Value> {
    Some(match value {
        JsonValue::String(text) => text.as_str().into(),
        JsonValue::Bool(on) => (*on).into(),
        JsonValue::Number(number) => number.as_i64()?.into(),
        JsonValue::Array(items) => items
            .iter()
            .map(toml_item)
            .collect::<Option<toml_edit::Array>>()?
            .into(),
        _ => return None,
    })
}

fn toml_entry(entry: &JsonValue) -> Option<toml_edit::Table> {
    let mut table = toml_edit::Table::new();
    for (key, value) in ordered(entry.as_object()?) {
        let item = match value {
            JsonValue::Object(_) => toml_edit::Item::Table(toml_entry(value)?),
            _ => toml_edit::value(toml_item(value)?),
        };
        table.insert(key, item);
    }
    Some(table)
}

pub(super) fn insert_toml(
    content: &str,
    path: &[String],
    name: &str,
    entry: &JsonValue,
) -> Result<String, String> {
    let table = toml_entry(entry).ok_or(NOT_PRESERVED)?;
    let mut doc = toml_document(content)?;
    let mut servers = Some(doc.as_item_mut());
    for key in path {
        servers = servers.and_then(|item| item.get_mut(key));
    }
    // An inline collection cannot be continued by a table further down.
    if let Some(inline) = servers.and_then(toml_edit::Item::as_inline_table_mut) {
        inline.insert(name, table.into_inline_table().into());
        return Ok(doc.to_string());
    }
    let mut section = toml_edit::Table::new();
    section.set_implicit(true);
    section.insert(name, toml_edit::Item::Table(table));
    for key in path.iter().skip(1).rev() {
        let mut parent = toml_edit::Table::new();
        parent.set_implicit(true);
        parent.insert(key, toml_edit::Item::Table(section));
        section = parent;
    }
    let mut addition = toml_edit::Document::new();
    addition.insert(
        path.first().ok_or(NOT_FOUND)?,
        toml_edit::Item::Table(section),
    );
    let gap = match content {
        "" => "",
        text if text.ends_with("\n\n") => "",
        text if text.ends_with('\n') => "\n",
        _ => "\n\n",
    };
    let mut text = format!("{gap}{}", addition.to_string().trim_start());
    if content.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    Ok(format!("{content}{text}"))
}

pub(super) fn remove_toml(content: &str, path: &[String], name: &str) -> Result<String, String> {
    let mut doc = toml_document(content)?;
    let mut servers = doc.as_item_mut();
    for key in path {
        servers = servers.get_mut(key).ok_or(NOT_FOUND)?;
    }
    servers
        .as_table_like_mut()
        .and_then(|table| table.remove(name))
        .ok_or(NOT_FOUND)?;
    Ok(with_line_breaks_of(content, doc.to_string()))
}

/// The TOML writer only knows plain line breaks. A file from Windows gets its own back.
fn with_line_breaks_of(content: &str, saved: String) -> String {
    let windows = content.contains("\r\n") && !content.replace("\r\n", "").contains('\n');
    if windows {
        saved.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        saved
    }
}

pub(super) fn remove_toml_at(content: &str, path: &[Step]) -> Result<String, String> {
    let (last, holders) = path.split_last().ok_or(NOT_PRESERVED)?;
    let mut doc = toml_document(content)?;
    let mut holder = doc.as_item_mut();
    for step in holders {
        holder = match step {
            Step::Key(key) => holder.get_mut(key.as_str()),
            Step::Index(index) => holder.get_mut(*index),
        }
        .ok_or(NOT_PRESERVED)?;
    }
    let removed = match last {
        Step::Key(key) => holder
            .as_table_like_mut()
            .and_then(|table| table.remove(key))
            .is_some(),
        Step::Index(index) => {
            if let Some(tables) = holder.as_array_of_tables_mut() {
                let there = *index < tables.len();
                there.then(|| tables.remove(*index));
                there
            } else if let Some(list) = holder.as_array_mut() {
                let there = *index < list.len();
                there.then(|| list.remove(*index));
                there
            } else {
                false
            }
        }
    };
    removed
        .then(|| with_line_breaks_of(content, doc.to_string()))
        .ok_or(NOT_PRESERVED.into())
}

/// Only whole lines go, so an entry that shares a line with another needs the whole file.
pub(super) fn remove_yaml_at(content: &str, path: &[Step]) -> Result<String, String> {
    let mut loader = YamlLoader::<MarkedYaml>::default();
    Parser::new_from_str(content)
        .load(&mut loader, false)
        .map_err(|_| INVALID_YAML)?;
    let documents = loader.into_documents();
    let mut node = documents.first().ok_or(NOT_PRESERVED)?;
    let mut begins = node;
    for step in path {
        (begins, node) = match step {
            Step::Key(name) => node.data.as_mapping().and_then(|mapping| {
                let mut entries = mapping.iter();
                entries.find(|(key, _)| key.data.as_str() == Some(name))
            }),
            Step::Index(index) => node
                .data
                .as_sequence()
                .and_then(|list| list.get(*index))
                .map(|item| (item, item)),
        }
        .ok_or(NOT_PRESERVED)?;
    }
    let first = byte_offset(content, begins.span.start.index()).ok_or(NOT_PRESERVED)?;
    let last = byte_offset(content, node.span.end.index()).ok_or(NOT_PRESERVED)?;
    let start = content[..first].rfind('\n').map_or(0, |i| i + 1);
    let lead = content[start..first].trim();
    if lead != if matches!(path.last(), Some(Step::Index(_))) { "-" } else { "" } {
        return Err(NOT_PRESERVED.into());
    }
    // A block ends where the next one starts, so comments in between belong to that one.
    let mut end = first + content[first..last.max(first)].trim_end().len();
    while let Some(line) = content[first..end].rfind('\n').map(|i| first + i + 1) {
        if !content[line..end].trim_start().starts_with('#') {
            break;
        }
        end = first + content[first..line].trim_end().len();
    }
    let end = content[end..]
        .find('\n')
        .map_or(content.len(), |i| end + i + 1);
    let mut saved = content.to_string();
    saved.replace_range(start..end, "");
    Ok(saved)
}

/// `value` as block YAML, with every line after `indent`.
pub(super) fn yaml_lines(value: &JsonValue, indent: &str, newline: &str) -> Result<String, String> {
    let text = serde_yaml::to_string(&Ordered(value)).map_err(|_| INVALID_YAML)?;
    Ok(text
        .lines()
        .map(|line| format!("{indent}{line}{newline}"))
        .collect())
}

/// Character offsets from the parser as byte offsets.
pub(super) fn byte_offset(content: &str, index: usize) -> Option<usize> {
    content
        .char_indices()
        .map(|(i, _)| i)
        .chain([content.len()])
        .nth(index)
}

/// Where a mapping has its key, its value and the end of the value.
fn yaml_key(content: &str, path: &[String]) -> Option<(usize, usize, usize)> {
    let mut loader = YamlLoader::<MarkedYaml>::default();
    Parser::new_from_str(content)
        .load(&mut loader, false)
        .ok()?;
    let documents = loader.into_documents();
    let mut node = documents.first()?;
    let mut found = None;
    for name in path {
        let mapping = node.data.as_mapping()?;
        let (key, value) = mapping
            .iter()
            .find(|(key, _)| key.data.as_str() == Some(name))?;
        found = Some((key, value));
        node = value;
    }
    let (key, value) = found?;
    Some((
        byte_offset(content, key.span.start.index())?,
        byte_offset(content, value.span.start.index())?,
        byte_offset(content, value.span.end.index())?,
    ))
}

pub(super) fn insert_yaml(
    content: &str,
    path: &[String],
    name: &str,
    entry: &JsonValue,
) -> Result<String, String> {
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let named = JsonValue::Object([(name.to_string(), entry.clone())].into_iter().collect());
    let Some((key, value, _)) = yaml_key(content, path) else {
        if path.len() != 1 {
            return Err(NOT_PRESERVED.into());
        }
        let gap = if content.is_empty() || content.ends_with('\n') {
            ""
        } else {
            newline
        };
        let lines = yaml_lines(&named, "  ", newline)?;
        return Ok(format!("{content}{gap}{}:{newline}{lines}", path[0]));
    };
    let line_end = content[key..]
        .find('\n')
        .map_or(content.len(), |i| key + i + 1);
    let header = content[key..line_end].trim_end();
    let header = header.split(" #").next().unwrap_or(header).trim_end();
    let mut saved = content.to_string();
    if header.ends_with(':') {
        // First in the section, so comments keep standing above the entries they describe.
        let indent = content.get(value..).filter(|_| value >= line_end);
        let indent = indent
            .and_then(|_| content[..value].rsplit('\n').next())
            .filter(|indent| !indent.is_empty() && indent.bytes().all(|b| b == b' '))
            .unwrap_or("  ");
        let gap = if saved[..line_end].ends_with('\n') {
            ""
        } else {
            newline
        };
        let lines = format!("{gap}{}", yaml_lines(&named, indent, newline)?);
        saved.insert_str(line_end, &lines);
    } else if let Some(at) = header.ends_with("{}").then(|| key + header.len() - 2) {
        let lines = yaml_lines(&named, "  ", newline)?;
        saved.replace_range(at..at + 2, &format!("{newline}{}", lines.trim_end()));
    } else {
        return Err(NOT_PRESERVED.into());
    }
    Ok(saved)
}

pub(super) fn remove_yaml(content: &str, path: &[String], name: &str) -> Result<String, String> {
    let entry = yaml_entry(content, path, name).ok_or(NOT_PRESERVED)?;
    let full: Vec<String> = path.iter().cloned().chain([name.to_string()]).collect();
    let (key, _, _) = yaml_key(content, &full).ok_or(NOT_PRESERVED)?;
    let start = content[..key].rfind('\n').map_or(0, |i| i + 1);
    if !content[start..key].bytes().all(|b| b == b' ') {
        return Err(NOT_PRESERVED.into());
    }
    let rest = &content[entry.range.end..];
    let end = rest
        .find('\n')
        .map_or(content.len(), |i| entry.range.end + i + 1);
    let mut saved = content.to_string();
    saved.replace_range(start..end, "");
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::super::{extract_server_fragment, replace_server_fragment};
    use super::*;

    #[test]
    fn codex_toml_keeps_comments_order_and_unrelated_settings() {
        let source = "# my model\nmodel = \"gpt\"\napproval_policy = \"never\" # keep\n\n# docs server\n[mcp_servers.docs]\ncommand = \"npx\" # runner\n\n[mcp_servers.other]\ncommand = \"python\"\n\n# work profile\n[profiles.work]\nmodel = \"x\"\n";
        let format = ToolCapabilityFormat::Toml;
        let text = extract_server_fragment(&format, "config.toml", source, "docs").unwrap();
        assert!(text.contains("[mcp_servers.docs]"));
        assert!(!text.contains("python") && !text.contains("model"));
        let replace =
            |next: &str| replace_server_fragment(&format, "config.toml", source, "docs", next);
        assert_eq!(replace(&text).unwrap(), source);
        assert_eq!(
            replace(&text.replace("npx", "node")).unwrap(),
            source.replace("npx", "node")
        );
        let added = replace(&format!("{text}\n[mcp_servers.docs.env]\nKEY = \"1\"\n")).unwrap();
        let position = |needle: &str| added.find(needle).unwrap();
        assert!(position("[mcp_servers.docs]") < position("[mcp_servers.docs.env]"));
        assert!(position("[mcp_servers.docs.env]") < position("[mcp_servers.other]"));
        assert!(replace("command = \"node\"")
            .unwrap()
            .contains("# docs server"));
        for end in [
            "# note",
            "[mcp_servers.docs.env]\nKEY = \"1\" # one\n# note\n# more",
        ] {
            let saved = replace(&format!("{}\n{end}\n", text.trim_end())).unwrap();
            assert!(saved.contains(end), "{saved}");
            assert!(saved.contains("# runner") && saved.contains("# work profile"));
        }
        for bad in [
            "[mcp_servers.other]\ncommand = \"x\"",
            "[mcp_servers.docs]\ncommand = \"x\"\n[profiles.x]\nmodel = \"y\"",
            "command = [",
        ] {
            assert!(replace(bad).is_err());
        }
    }

    #[test]
    fn json_keeps_key_order_numbers_and_neighbor_bytes() {
        let source = "{\n  \"z\": 1.234567890123456789,\n  \"mcpServers\": {\n    \"one\": {\n      \"command\": \"node\"\n    },\n    \"a\": {}\n  },\n  \"b\": true\n}\n";
        let format = ToolCapabilityFormat::Json;
        let replace =
            |next: &str| replace_server_fragment(&format, ".claude.json", source, "one", next);
        let text = extract_server_fragment(&format, ".claude.json", source, "one").unwrap();
        assert_eq!(replace(&text).unwrap(), source);
        assert_eq!(
            replace(&text.replace("node", "deno")).unwrap(),
            source.replace("node", "deno")
        );
        assert!(replace("{\"command\":\"x\" /* no comments in JSON */}").is_err());
        assert!(replace("[]").is_err());
        let nested = r#"{"mcp":{"servers":{"one":{"a":1},"two":{}}},"x":0}"#;
        assert_eq!(
            replace_server_fragment(&format, "x.json#mcp.servers", nested, "one", "{}").unwrap(),
            nested.replace(r#"{"a":1}"#, "{}")
        );
    }

    #[test]
    fn hermes_yaml_keeps_comments_and_unrelated_settings() {
        let source = "# 模型\nmodel: gpt # keep\nmcp_servers:\n  docs:\n    command: npx # runner\n    args:\n      - a\n    env: {KEY: \"1\"}\n  # other server\n  other:\n    command: python\nlast: 'yes'\n";
        let format = ToolCapabilityFormat::Yaml;
        let raw = "config.yaml#mcp_servers";
        for source in [source.to_string(), source.replace('\n', "\r\n")] {
            let text = extract_server_fragment(&format, raw, &source, "docs").unwrap();
            assert!(text.starts_with("command: npx # runner\nargs:\n  - a"));
            let replace = |next: &str| replace_server_fragment(&format, raw, &source, "docs", next);
            assert_eq!(replace(&text).unwrap(), source);
            assert_eq!(
                replace(&text.replace("npx", "node")).unwrap(),
                source.replace("npx", "node")
            );
            assert!(replace("text").is_err());
            assert!(replace("command: [").is_err());
        }
    }

    #[test]
    fn yaml_block_text_is_not_mistaken_for_comments() {
        let format = ToolCapabilityFormat::Yaml;
        let raw = "c.yaml#mcp_servers";
        let source = "mcp_servers:\n  docs:\n    env:\n      TEXT: |-\n        hello\n        # required\n    # real comment\n  other:\n    command: b\n";
        let text = extract_server_fragment(&format, raw, source, "docs").unwrap();
        assert_eq!(text, "env:\n  TEXT: |-\n    hello\n    # required");
        assert_eq!(
            replace_server_fragment(&format, raw, source, "docs", &text).unwrap(),
            source
        );
        assert_eq!(
            replace_server_fragment(&format, raw, source, "docs", "env: {TEXT: new}").unwrap(),
            "mcp_servers:\n  docs:\n    env: {TEXT: new}\n    # real comment\n  other:\n    command: b\n"
        );
    }

    #[test]
    fn unchanged_yaml_entries_keep_every_setting() {
        // Combine awkward field, comment and indentation styles in both positions.
        let fields = [
            "text: |\n    # body\n    x\n",
            "text: >+\n    a\n\n    # body\n\n",
            "text: \"a\n      b # c\"\n",
            "list:\n  - a # c\n  - {b: c}\n",
            "map: {a: {b: c}}\n",
            "'q k': 中文 # 注\n",
        ];
        let comments = ["", "# c\n", "  # c\n", "      # c\n", "\n"];
        for first in fields {
            for second in fields.iter().map(|f| {
                f.replace("text", "t2")
                    .replace("list", "l2")
                    .replace("map", "m2")
                    .replace("q k", "q2")
            }) {
                for middle in comments {
                    for last in comments {
                        let mut source = "mcp_servers:\n  docs:\n".to_string();
                        for line in first.lines() {
                            source.push_str(&if line.is_empty() {
                                "\n".into()
                            } else {
                                format!("    {line}\n")
                            });
                        }
                        source.push_str(middle);
                        for line in second.lines() {
                            source.push_str(&if line.is_empty() {
                                "\n".into()
                            } else {
                                format!("    {line}\n")
                            });
                        }
                        source.push_str(last);
                        source.push_str("  other:\n    command: b # keep\nlast: 1\n");
                        let Ok(before) = serde_yaml::from_str::<serde_yaml::Value>(&source) else {
                            continue;
                        };
                        let format = ToolCapabilityFormat::Yaml;
                        let raw = "c.yaml#mcp_servers";
                        let text = extract_server_fragment(&format, raw, &source, "docs").unwrap();
                        let saved = replace_server_fragment(&format, raw, &source, "docs", &text)
                            .unwrap_or_else(|error| panic!("{error}\n{source}"));
                        let after: serde_yaml::Value = serde_yaml::from_str(&saved).unwrap();
                        assert_eq!(after, before, "{source}\n---\n{saved}");
                        assert_eq!(saved.matches('#').count(), source.matches('#').count());
                    }
                }
            }
        }
    }

    #[test]
    fn yaml_flow_entries_and_shared_anchors_stay_safe() {
        let format = ToolCapabilityFormat::Yaml;
        let replace = |source: &str, name: &str, next: &str| {
            replace_server_fragment(&format, "c.yaml#mcp_servers", source, name, next)
        };
        let flow = "mcp_servers: {docs: {command: npx}, other: {command: b}} # keep\n";
        assert_eq!(
            replace(flow, "docs", "{command: node}").unwrap(),
            flow.replace("npx", "node")
        );
        assert!(replace(flow, "docs", "command: node\nargs: [a]")
            .unwrap()
            .ends_with("other: {command: b}} # keep\n"));
        let nested =
            "mcp_servers: {docs: {command: npx, env: {KEY: v} }, other: {command: b, env: {}}}\n";
        for name in ["docs", "other"] {
            let text =
                extract_server_fragment(&format, "c.yaml#mcp_servers", nested, name).unwrap();
            assert_eq!(replace(nested, name, &text).unwrap(), nested);
        }
        assert!(replace(flow, "docs", "{command: x}, extra: {command: y}").is_err());
        let alias = "defaults: &defaults {KEY: a}\nmcp_servers:\n  docs:\n    command: npx # keep\n    env: *defaults\n";
        let text = extract_server_fragment(&format, "c.yaml#mcp_servers", alias, "docs").unwrap();
        assert_eq!(text, "command: npx # keep\nenv: *defaults");
        assert_eq!(
            replace(alias, "docs", &text.replace("npx", "node")).unwrap(),
            alias.replace("npx", "node")
        );
        let error = replace(alias, "docs", "command: x\nprivate: 1\nprivate: 2").unwrap_err();
        assert!(!error.contains("private"));
        let shared = "mcp_servers:\n  docs: &base\n    command: npx\n  other: *base\n";
        // Editing either name through the shared mapping would change both servers.
        assert!(replace(shared, "docs", "command: node").is_err());
        assert!(replace(shared, "other", "command: node").is_err());
    }
}
