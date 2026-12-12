// Purpose: Preserve untouched Antigravity JSON values and reject ambiguous server keys.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::fmt;

const INVALID_JSON: &str =
    "malformed: Antigravity MCP configuration must be a JSON object with unique keys";

#[derive(Default, Serialize)]
#[serde(transparent)]
struct Object(BTreeMap<String, Box<RawValue>>);

impl<'de> Deserialize<'de> for Object {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor;

        impl<'de> Visitor<'de> for ObjectVisitor {
            type Value = Object;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object with unique keys")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Object, M::Error> {
                let mut values = BTreeMap::new();
                while let Some((key, value)) = map.next_entry()? {
                    if values.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("duplicate JSON object key"));
                    }
                }
                Ok(Object(values))
            }
        }

        deserializer.deserialize_map(ObjectVisitor)
    }
}

pub(super) fn servers(content: &str) -> Result<BTreeMap<String, Box<RawValue>>, String> {
    let (_, Object(servers)) = parse(content)?;
    Ok(servers)
}

fn parse(content: &str) -> Result<(Object, Object), String> {
    let root: Object = serde_json::from_str(content).map_err(|_| INVALID_JSON)?;
    let servers = root
        .0
        .get("mcpServers")
        .map(|raw| serde_json::from_str(raw.get()))
        .transpose()
        .map_err(|_| INVALID_JSON)?
        .unwrap_or_default();
    Ok((root, servers))
}

pub(crate) fn original(content: &str, name: &str) -> Result<Box<RawValue>, String> {
    servers(content)?
        .remove(name)
        .ok_or_else(|| "MCP server configuration was not found".to_string())
}

pub(crate) fn replace(content: &str, name: &str, next: &str) -> Result<String, String> {
    let (mut root, mut entries) = parse(content)?;
    let _: Object = serde_json::from_str(next).map_err(|_| INVALID_JSON)?;
    let Some(entry) = entries.0.get_mut(name) else {
        return Err("MCP server configuration was not found".to_string());
    };
    *entry = RawValue::from_string(next.trim().to_owned()).map_err(|_| INVALID_JSON)?;
    let servers = serde_json::to_string_pretty(&entries).map_err(|_| INVALID_JSON)?;
    root.0.insert(
        "mcpServers".into(),
        RawValue::from_string(servers).map_err(|_| INVALID_JSON)?,
    );
    serde_json::to_string_pretty(&root).map_err(|_| INVALID_JSON.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_raw_values_outside_selected_entry_and_rejects_duplicate_server_keys() {
        let source = r#"{"mcpServers":{"selected":{"x": 1},"other":{"precision":0.123456789012345678901}},"extra":[ 1, 2 ]}"#;
        let saved = replace(source, "selected", r#"{"x":2}"#).unwrap();
        assert!(saved.contains(r#"{"precision":0.123456789012345678901}"#));
        assert!(saved.contains("[ 1, 2 ]"));
        assert!(saved.contains(r#"{"x":2}"#));
        assert!(replace(
            r#"{"mcpServers":{"selected":{},"selected":{}}}"#,
            "selected",
            "{}"
        )
        .is_err());
        assert!(replace(source, "selected", r#"{"x":2,"x":3}"#).is_err());
    }
}
