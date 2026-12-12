// Purpose: Read the verified literal MCP declarations in the two DeepSeek Harness patches.

use super::ToolCapability;
use saphyr::{Scalar, Yaml, YamlLoader};
use saphyr_parser::{Event, Parser, ScalarStyle, Span, SpannedEventReceiver, Tag};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub(super) enum Source {
    Desktop,
    Home,
}

#[derive(Default)]
pub(super) struct Entries {
    pub values: BTreeMap<String, Value>,
    pub has_warnings: bool,
}

impl Source {
    pub(super) fn for_capability(capability: &ToolCapability) -> Option<Self> {
        match capability.id.as_str() {
            "dsh-mcp-desktop" => Some(Self::Desktop),
            "dsh-mcp-home" => Some(Self::Home),
            _ => None,
        }
    }

    pub(super) fn entries(&self, content: &str) -> Result<Entries, String> {
        let mut loader = LiteralLoader(YamlLoader::default());
        loader.0.early_parse(false);
        Parser::new_from_str(content)
            .load(&mut loader, true)
            .map_err(|_| "malformed: Cordis patch YAML")?;
        if loader.0.error().is_some() {
            return Err("malformed: Cordis patch YAML".to_string());
        }
        let documents = loader.0.into_documents();
        match documents.as_slice() {
            [] | [Yaml::Value(Scalar::Null)] => Ok(Entries::default()),
            [Yaml::Sequence(rows)] => Ok(match self {
                Self::Desktop => desktop_entries(rows),
                Self::Home => home_entries(rows),
            }),
            _ => Err("malformed: expected one Cordis patch sequence".to_string()),
        }
    }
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
            | Event::SequenceStart(anchor, explicit_tag) => {
                *anchor = 0;
                if explicit_tag.is_some() {
                    *explicit_tag = Some(tag());
                }
            }
            Event::Scalar(_, _, anchor, _) => *anchor = 0,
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
    let Some(Yaml::Mapping(servers)) =
        field(row, "config").and_then(|config| field(config, "servers"))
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
        let Yaml::Sequence(clients) = insert else {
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
    let Yaml::Mapping(mapping) = node else {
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
        entries.values.insert(name, value);
    } else {
        entries.has_warnings = true;
    }
}

fn into_literal(node: &Yaml<'_>) -> Option<Value> {
    match node {
        Yaml::Representation(value, style, None) => into_literal(
            &Yaml::value_from_cow_and_metadata(value.clone(), *style, None),
        ),
        Yaml::Value(Scalar::String(value)) => Some(Value::String(value.to_string())),
        Yaml::Value(Scalar::Integer(value)) => Some(Value::from(*value)),
        Yaml::Value(Scalar::FloatingPoint(value)) => {
            serde_json::Number::from_f64(value.0).map(Value::Number)
        }
        Yaml::Value(Scalar::Boolean(value)) => Some(Value::Bool(*value)),
        Yaml::Value(Scalar::Null) => Some(Value::Null),
        Yaml::Sequence(values) => values
            .iter()
            .map(into_literal)
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        Yaml::Mapping(mapping) => {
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

#[cfg(test)]
mod tests {
    use super::*;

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
