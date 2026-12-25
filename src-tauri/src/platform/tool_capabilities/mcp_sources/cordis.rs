// Purpose: Read and edit literal MCP declarations in the two DeepSeek Harness patches.

use super::entries::{EXISTS, NOT_PRESERVED};
use super::source_text::{byte_offset, yaml_lines};
use super::ToolCapability;
use saphyr::{MarkedYaml as Yaml, Scalar, YamlData, YamlLoader};
use saphyr_parser::{Event, Parser, ScalarStyle, Span, SpannedEventReceiver, Tag};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) enum Source {
    Desktop,
    Home,
}

#[derive(Default)]
pub(super) struct Entries {
    pub values: BTreeMap<String, Value>,
    pub has_warnings: bool,
    spans: BTreeMap<String, Span>,
}

impl Source {
    pub(crate) fn for_capability(capability: &ToolCapability) -> Option<Self> {
        match capability.id.as_str() {
            "dsh-mcp-desktop" => Some(Self::Desktop),
            "dsh-mcp-home" => Some(Self::Home),
            _ => None,
        }
    }

    pub(super) fn entries(&self, content: &str) -> Result<Entries, String> {
        let documents = parse(content)?;
        match documents.as_slice() {
            []
            | [Yaml {
                data: YamlData::Value(Scalar::Null),
                ..
            }] => Ok(Entries::default()),
            [Yaml {
                data: YamlData::Sequence(rows),
                ..
            }] => Ok(match self {
                Self::Desktop => desktop_entries(rows),
                Self::Home => home_entries(rows),
            }),
            _ => Err("malformed: expected one Cordis patch sequence".to_string()),
        }
    }
}

fn parse(content: &str) -> Result<Vec<Yaml<'_>>, String> {
    let mut loader = LiteralLoader(YamlLoader::default());
    loader.0.early_parse(false);
    Parser::new_from_str(content)
        .load(&mut loader, true)
        .map_err(|_| "malformed: Cordis patch YAML")?;
    if loader.0.error().is_some() {
        return Err("malformed: Cordis patch YAML".to_string());
    }
    Ok(loader.0.into_documents())
}

pub(crate) fn validate_patch(content: &str) -> Result<(), String> {
    // Unlike an MCP fragment, a complete patch can use anchors and aliases.
    // Validate its shape without emitting YAML or evaluating Cordis tags.
    let doc: serde_yaml::Value = serde_yaml::from_str(content)
        .map_err(|_| "Invalid Cordis patch YAML")?;
    if !doc.as_sequence().is_some_and(|rows| rows.iter().all(serde_yaml::Value::is_mapping)) {
        return Err("Expected a Cordis patch sequence of mappings".into());
    }
    Ok(())
}

struct LiteralLoader<'input>(YamlLoader<'input, Yaml<'input>>);

impl<'input> SpannedEventReceiver<'input> for LiteralLoader<'input> {
    fn on_event(&mut self, mut event: Event<'input>, span: Span) {
        // Cordis can evaluate tags and aliases. Preserve their presence without resolving them.
        let tag = || {
            Cow::Owned(Tag {
                handle: "!".to_string(),
                suffix: "non-literal".to_string(),
            })
        };
        match &mut event {
            Event::Alias(_) => {
                event = Event::Scalar(Cow::Borrowed(""), ScalarStyle::Plain, 0, Some(tag()))
            }
            Event::MappingStart(anchor, explicit_tag)
            | Event::SequenceStart(anchor, explicit_tag)
            | Event::Scalar(_, _, anchor, explicit_tag) => {
                if *anchor != 0 || explicit_tag.is_some() {
                    *explicit_tag = Some(tag());
                }
                *anchor = 0;
            }
            _ => {}
        }
        self.0.on_event(event, span);
    }
}

fn desktop_entries(rows: &[Yaml<'_>]) -> Entries {
    let mut entries = Entries::default();
    let mut manager = rows
        .iter()
        .filter(|row| has_value(row, "id", "mcp-manager"));
    let Some(row) = manager.next() else {
        return entries;
    };
    if manager.next().is_some() {
        entries.has_warnings = true;
        return entries;
    }
    let Some(Yaml {
        data: YamlData::Mapping(servers),
        ..
    }) = field(row, "config").and_then(|config| field(config, "servers"))
    else {
        entries.has_warnings = true;
        return entries;
    };
    let mut names = BTreeSet::new();
    for (name, config) in servers {
        insert_entry(&mut entries, &mut names, string(name), config);
    }
    entries
}

fn home_entries(rows: &[Yaml<'_>]) -> Entries {
    let mut entries = Entries::default();
    let mut names = BTreeSet::new();
    for row in rows {
        let Some(insert) = field(row, "insert") else {
            continue;
        };
        let YamlData::Sequence(clients) = &insert.data else {
            entries.has_warnings = true;
            continue;
        };
        for client in clients
            .iter()
            .filter(|row| has_value(row, "name", "@deepseek-ai/dsh-mcp-client"))
        {
            if let Some(config) = field(client, "config") {
                insert_entry(
                    &mut entries,
                    &mut names,
                    field(config, "serverName").and_then(string),
                    config,
                );
            } else {
                entries.has_warnings = true;
            }
        }
    }
    entries
}

fn field<'node, 'input>(node: &'node Yaml<'input>, key: &str) -> Option<&'node Yaml<'input>> {
    let YamlData::Mapping(mapping) = &node.data else {
        return None;
    };
    let mut matches = mapping
        .iter()
        .filter(|(name, _)| string(name).as_deref() == Some(key));
    let (_, value) = matches.next()?;
    matches.next().is_none().then_some(value)
}

fn has_value(node: &Yaml<'_>, key: &str, expected: &str) -> bool {
    field(node, key).and_then(string).as_deref() == Some(expected)
}

fn string(node: &Yaml<'_>) -> Option<String> {
    into_literal(node)?.as_str().map(str::to_owned)
}

fn insert_entry(
    entries: &mut Entries,
    names: &mut BTreeSet<String>,
    name: Option<String>,
    config: &Yaml<'_>,
) {
    // The native DSH MCP schema reserves server names of 1–32 ASCII name characters.
    let Some(name) = name.filter(|name| {
        (1..=32).contains(&name.len())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }) else {
        entries.has_warnings = true;
        return;
    };
    if !names.insert(name.clone()) {
        entries.values.remove(&name);
        entries.has_warnings = true;
        return;
    }
    let value = into_literal(config).filter(|value| {
        let field = match value.get("transport").and_then(Value::as_str) {
            Some("stdio") => "command",
            Some("streamable-http") => "url",
            _ => return false,
        };
        value
            .get(field)
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty() && !text.contains("${"))
    });
    if let Some(value) = value {
        entries.spans.insert(name.clone(), config.span);
        entries.values.insert(name, value);
    } else {
        entries.has_warnings = true;
    }
}

fn into_literal(node: &Yaml<'_>) -> Option<Value> {
    match &node.data {
        YamlData::Representation(value, style, None) => into_literal(
            &Yaml::value_from_cow_and_metadata(value.clone(), *style, None),
        ),
        YamlData::Value(Scalar::String(value)) => Some(Value::String(value.to_string())),
        YamlData::Value(Scalar::Integer(value)) => Some(Value::from(*value)),
        YamlData::Value(Scalar::FloatingPoint(value)) => {
            serde_json::Number::from_f64(value.0).map(Value::Number)
        }
        YamlData::Value(Scalar::Boolean(value)) => Some(Value::Bool(*value)),
        YamlData::Value(Scalar::Null) => Some(Value::Null),
        YamlData::Sequence(values) => values
            .iter()
            .map(into_literal)
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        YamlData::Mapping(mapping) => {
            let mut object = serde_json::Map::new();
            for (key, value) in mapping {
                let key = string(key)?;
                if key == "<<" || object.insert(key, into_literal(value)?).is_some() {
                    return None;
                }
            }
            Some(Value::Object(object))
        }
        _ => None,
    }
}

const INVALID: &str = "Invalid or ambiguous Cordis MCP entry";

impl Source {
    // Only the selected mapping is replaced. DSH patches may contain other plugins,
    // comments and executable tags which must never pass through a YAML emitter.
    pub(super) fn fragment(
        &self,
        content: &str,
        name: &str,
    ) -> Result<(std::ops::Range<usize>, String), String> {
        let entries = self.entries(content)?;
        let span = entries.spans.get(name).ok_or(INVALID)?;
        // saphyr's string parser counts characters, while str ranges use bytes.
        let offset = |index| {
            content
                .char_indices()
                .map(|(i, _)| i)
                .chain([content.len()])
                .nth(index)
                .ok_or(INVALID)
        };
        let start = offset(span.start.index())?;
        let mut end = offset(span.end.index())?;
        let raw = content.get(start..end).ok_or(INVALID)?;
        if raw.starts_with('{') {
            if content.as_bytes().get(end) != Some(&b'}') {
                return Err(INVALID.into());
            }
            end += 1;
        } else {
            let mut trimmed = raw.trim_end();
            while let Some((prefix, tail)) = trimmed.rsplit_once('\n') {
                if !tail.trim_start().starts_with('#') {
                    break;
                }
                trimmed = prefix.trim_end();
            }
            end = start + trimmed.len();
        }
        let fragment = content.get(start..end).ok_or(INVALID)?;
        let indent = content[..start].rsplit('\n').next().ok_or(INVALID)?;
        let text = if fragment.starts_with('{') {
            fragment.to_owned()
        } else {
            if !indent.trim().is_empty() {
                return Err(INVALID.into());
            }
            fragment
                .lines()
                .map(|line| line.strip_prefix(indent).unwrap_or(line))
                .collect::<Vec<_>>()
                .join("\n")
        };
        if literal_fragment(&text).as_ref() != Some(entries.values.get(name).ok_or(INVALID)?) {
            return Err(INVALID.into());
        }
        Ok((start..end, text))
    }

    pub(crate) fn replace(
        &self,
        content: &str,
        name: &str,
        fragment: &str,
    ) -> Result<String, String> {
        let (range, _) = self.fragment(content, name)?;
        let value = literal_fragment(fragment).ok_or(INVALID)?;
        if matches!(self, Self::Home)
            && value.get("serverName").and_then(Value::as_str) != Some(name)
        {
            return Err(INVALID.into());
        }
        validate_server(&value)?;
        let mut expected = self.entries(content)?.values;
        expected.insert(name.into(), value.clone());
        let mut updated = content.to_owned();
        let mut replacement = serde_json::to_string(&value).map_err(|_| INVALID)?;
        if content[range.clone()].starts_with('{')
            && !fragment.trim().contains(['\r', '\n'])
            && fragment.trim().starts_with('{')
            && fragment.trim().ends_with('}')
        {
            replacement = fragment.trim().to_owned();
        } else if !content[range.clone()].starts_with('{') {
            let indent = content[..range.start].rsplit('\n').next().ok_or(INVALID)?;
            if !indent.trim().is_empty() {
                return Err(INVALID.into());
            }
            let newline = if content.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            replacement = fragment
                .trim()
                .lines()
                .collect::<Vec<_>>()
                .join(&format!("{newline}{indent}"));
        }
        updated.replace_range(range, &replacement);
        if self.entries(&updated)?.values != expected {
            return Err(INVALID.into());
        }
        Ok(updated)
    }
}

const CLIENT: &str = "@deepseek-ai/dsh-mcp-client";

impl Source {
    /// Adds a client of its own to the user patch, which every profile loads.
    pub(super) fn insert(
        &self,
        content: &str,
        name: &str,
        entry: &Value,
    ) -> Result<String, String> {
        validate_server(entry)?;
        let mut expected = self.entries(content)?.values;
        if !matches!(self, Self::Home) {
            return Err(NOT_PRESERVED.into());
        }
        let id = format!("modus-mcp-{}", name.to_lowercase());
        if expected.contains_key(name) || content.contains(&id) {
            return Err(EXISTS.into());
        }
        expected.insert(name.into(), entry.clone());
        let newline = if content.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let row =
            serde_json::json!([{ "insert": [{ "id": id, "name": CLIENT, "config": entry }] }]);
        // An empty patch is written as `[]`. Anything after it would not parse.
        let base = match content.trim_end().strip_suffix("[]") {
            Some(before) if before.is_empty() || before.ends_with('\n') => before,
            _ => content,
        };
        let indent = parse(base)?
            .first()
            .and_then(|document| match &document.data {
                YamlData::Sequence(rows) => rows.first(),
                _ => None,
            })
            .and_then(|row| byte_offset(base, row.span.start.index()))
            .and_then(|start| base[..start].rsplit('\n').next())
            .map_or(0, |line| line.len() - line.trim_start().len());
        let gap = if base.is_empty() || base.ends_with('\n') {
            ""
        } else {
            newline
        };
        let lines = yaml_lines(&row, &" ".repeat(indent), newline)?;
        let saved = format!("{base}{gap}{lines}");
        self.unchanged_otherwise(content, &saved, &expected, 1)?;
        Ok(saved)
    }

    /// Only clients of the user patch that stand alone in their row, which is how Modus and the
    /// desktop app write them. Others need the whole file.
    pub(super) fn remove(&self, content: &str, name: &str) -> Result<String, String> {
        let mut expected = self.entries(content)?.values;
        expected.remove(name).ok_or(INVALID)?;
        let documents = parse(content)?;
        let Some(YamlData::Sequence(rows)) = documents.first().map(|document| &document.data)
        else {
            return Err(NOT_PRESERVED.into());
        };
        let alone = |row: &Yaml<'_>| {
            let YamlData::Mapping(fields) = &row.data else {
                return false;
            };
            let Some(YamlData::Sequence(clients)) = field(row, "insert").map(|node| &node.data)
            else {
                return false;
            };
            fields.len() == 1
                && clients.len() == 1
                && has_value(&clients[0], "name", CLIENT)
                && field(&clients[0], "config")
                    .is_some_and(|config| has_value(config, "serverName", name))
        };
        let at = rows
            .iter()
            .position(alone)
            .filter(|_| matches!(self, Self::Home))
            .ok_or(NOT_PRESERVED)?;
        let line = |row: &Yaml<'_>| {
            let start = byte_offset(content, row.span.start.index())?;
            Some(content[..start].rfind('\n').map_or(0, |i| i + 1))
        };
        let start = line(&rows[at]).ok_or(NOT_PRESERVED)?;
        let mut end = match rows.get(at + 1) {
            Some(next) => line(next).ok_or(NOT_PRESERVED)?,
            None => content.len(),
        };
        // Comments right above the next row describe it.
        while let Some(before) = content[start..end].trim_end_matches('\n').rfind('\n') {
            let last = content[start + before + 1..end].trim();
            if !last.is_empty() && !last.starts_with('#') {
                break;
            }
            end = start + before + 1;
        }
        let mut saved = content.to_string();
        saved.replace_range(start..end, "");
        if rows.len() == 1 {
            saved.push_str("[]\n");
        }
        self.unchanged_otherwise(content, &saved, &expected, -1)?;
        Ok(saved)
    }

    /// Other rows can hold tags that only Cordis understands, so they are compared as written.
    fn unchanged_otherwise(
        &self,
        before: &str,
        after: &str,
        expected: &BTreeMap<String, Value>,
        rows: isize,
    ) -> Result<(), String> {
        let count = |text: &str| -> Result<Vec<serde_yaml::Value>, String> {
            let value: serde_yaml::Value = serde_yaml::from_str(text).map_err(|_| NOT_PRESERVED)?;
            match value {
                serde_yaml::Value::Null => Ok(Vec::new()),
                serde_yaml::Value::Sequence(rows) => Ok(rows),
                _ => Err(NOT_PRESERVED.into()),
            }
        };
        let (longer, shorter) = match rows {
            1 => (count(after)?, count(before)?),
            _ => (count(before)?, count(after)?),
        };
        let mut rest = shorter.iter().peekable();
        for row in &longer {
            if rest.peek() == Some(&row) {
                rest.next();
            }
        }
        let same = longer.len() == shorter.len() + 1 && rest.next().is_none();
        if same && self.entries(after)?.values == *expected {
            Ok(())
        } else {
            Err(NOT_PRESERVED.into())
        }
    }
}

fn literal_fragment(content: &str) -> Option<Value> {
    let documents = parse(content).ok()?;
    let [node] = documents.as_slice() else {
        return None;
    };
    into_literal(node).filter(Value::is_object)
}

fn validate_server(value: &Value) -> Result<(), String> {
    let text = |field: &str| {
        value
            .get(field)
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
    };
    let map = |key: &str| {
        value.get(key).is_none_or(|m| {
            m.as_object()
                .is_some_and(|m| m.values().all(Value::is_string))
        })
    };
    let valid = match text("transport") {
        Some("stdio") => {
            text("command").is_some()
                && map("env")
                && value
                    .get("args")
                    .is_none_or(|v| v.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
                && value.get("cwd").is_none_or(Value::is_string)
                && !["url", "headers"].iter().any(|k| value.get(k).is_some())
        }
        Some("streamable-http") => {
            text("url").is_some_and(|v| {
                reqwest::Url::parse(v)
                    .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
            }) && map("headers")
                && !["command", "args", "env", "cwd"]
                    .iter()
                    .any(|k| value.get(k).is_some())
        }
        _ => false,
    };
    if valid && value.get("enabled").is_none_or(Value::is_boolean) {
        Ok(())
    } else {
        Err(INVALID.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_patch_accepts_native_yaml_anchors_and_map_tags() {
        for valid in ["- &base {id: session-title}\n- *base", "- !!map {id: session-title}", "- id: other\n  config: !!js placeholder()"] {
            validate_patch(valid).unwrap();
        }
    }

    #[test]
    fn multiline_flow_edits_remain_nested_in_cordis() {
        let original = "- id: mcp-manager\n  config:\n    servers:\n      example: {transport: stdio, command: node} # keep\n";
        let updated = Source::Desktop.replace(original, "example", "{\n  transport: stdio,\n  command: python3\n}").unwrap();
        assert!(updated.ends_with("} # keep\n"));
        assert_eq!(Source::Desktop.entries(&updated).unwrap().values["example"]["command"], "python3");
    }

    #[test]
    fn edits_only_one_literal_mapping_in_block_and_flow_styles() {
        let block = "# 中文\n- id: other\n  config: !!js example()\n- id: mcp-manager\n  config:\n    servers:\n      test:\n        transport: stdio\n        command: node # local\n        args: [a]\n      # keep\n      sibling: {transport: stdio, command: node}\n";
        let edited = Source::Desktop
            .replace(block, "test", "transport: stdio\ncommand: new\nargs: [a]\n")
            .unwrap();
        assert_eq!(edited, block.replace("node # local", "new"));
        let inline = "- insert:\n  - name: '@deepseek-ai/dsh-mcp-client'\n    config: {serverName: test, transport: stdio, command: node} # keep\n";
        let result = Source::Home
            .replace(
                inline,
                "test",
                "serverName: test\ntransport: stdio\ncommand: updated",
            )
            .unwrap();
        assert!(result.ends_with("} # keep\n"));
        assert_eq!(
            Source::Home.entries(&result).unwrap().values["test"]["command"],
            "updated"
        );
        for bad in [
            "transport: stdio\ncommand: x",
            "serverName: test\ntransport: stdio\ncommand: !!js eval()",
            "{serverName: test, transport: stdio, command: x, url: external}",
            "{serverName: test, transport: streamable-http, url: file:///x}",
            "{serverName: test, transport: stdio, command: x, args: bad}",
            "{serverName: test, transport: stdio, command: x, command: y}",
        ] {
            assert!(Source::Home.replace(inline, "test", bad).is_err());
        }
        for invalid in [
            "",
            "null",
            "{}",
            "- 1",
            "[]\n---\n[]",
            "- id: one\n  id: two",
        ] {
            assert!(validate_patch(invalid).is_err());
        }
    }

    #[test]
    fn desktop_keeps_literal_servers_and_ignores_executable_values_and_other_rows() {
        let entries = Source::Desktop
            .entries(
                r#"
- id: unrelated
  config: !!js some_unrelated_code()
- id: mcp-manager
  config:
    servers:
      literal: { transport: stdio, command: node }
      computed: { transport: stdio, command: !!js get_command() }
      missing: { transport: stdio }
      unresolved_url: { transport: streamable-http, url: 'https://${HOST}/mcp' }
      unresolved: &config { transport: !!js get_transport(), command: node }
      alias: *config
"#,
            )
            .unwrap();
        assert_eq!(entries.values.keys().collect::<Vec<_>>(), ["literal"]);
        assert!(entries.has_warnings);
    }

    #[test]
    fn user_overlay_preserves_independent_entries_and_reports_ambiguous_names() {
        let entries = Source::Home.entries(r#"
- insert:
    - name: another-plugin
      config: { serverName: ignored }
    - name: "@deepseek-ai/dsh-mcp-client"
      config: { serverName: duplicate, transport: stdio, command: node }
    - name: "@deepseek-ai/dsh-mcp-client"
      config: { serverName: independent, transport: streamable-http, url: "http://localhost:3320/mcp" }
- insert:
    - name: "@deepseek-ai/dsh-mcp-client"
      config: { serverName: duplicate, transport: stdio, command: python3 }
"#).unwrap();
        assert_eq!(entries.values.keys().collect::<Vec<_>>(), ["independent"]);
        assert!(entries.has_warnings);
        assert!(Source::Home.entries("- insert: [").is_err());
    }
}
