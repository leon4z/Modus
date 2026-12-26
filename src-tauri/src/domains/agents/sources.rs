// Purpose: Read-only helpers shared by the agents' loading rules.

use super::{ContextItem, LoadState, Origin, Reason};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// `Ok(None)` when the file is absent, `Err` when it exists but cannot be understood.
pub(super) fn json(path: &Path) -> Result<Option<serde_json::Value>, ()> {
    read(path)?
        .map(|text| crate::platform::tool_capabilities::parse_jsonc_value(&text).map_err(|_| ()))
        .transpose()
}

pub(super) fn toml_file(path: &Path) -> Result<Option<toml::Value>, ()> {
    read(path)?
        .map(|text| toml::from_str(&text).map_err(|_| ()))
        .transpose()
}

fn read(path: &Path) -> Result<Option<String>, ()> {
    if !path.is_file() {
        return Ok(None);
    }
    fs::read_to_string(path).map(Some).map_err(|_| ())
}

pub(super) fn text(path: &Path) -> Option<String> {
    read(path).ok().flatten()
}

pub(super) fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// A rough count: about four Latin characters or one Chinese character per token.
pub(super) fn tokens(text: &str) -> usize {
    let latin = text.chars().filter(char::is_ascii).count();
    latin.div_ceil(4) + text.chars().filter(|ch| !ch.is_ascii()).count()
}

pub(super) struct Document {
    /// `None` when there is no header or it is not valid YAML.
    pub header: Option<serde_yaml::Value>,
    pub body: String,
}

pub(super) fn document(text: &str) -> Document {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) == Some("---") {
        let header: Vec<&str> = lines
            .by_ref()
            .take_while(|line| line.trim_end() != "---")
            .collect();
        return Document {
            header: serde_yaml::from_str(&header.join("\n"))
                .ok()
                .filter(serde_yaml::Value::is_mapping),
            body: lines.collect::<Vec<_>>().join("\n"),
        };
    }
    Document {
        header: None,
        body: text.to_string(),
    }
}

impl Document {
    pub fn text(&self, field: &str) -> String {
        self.header
            .as_ref()
            .and_then(|header| header.get(field)?.as_str())
            .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    }

    pub fn has(&self, field: &str) -> bool {
        self.header
            .as_ref()
            .and_then(|header| header.get(field))
            .is_some_and(|value| !value.is_null())
    }

    pub fn is_true(&self, field: &str) -> bool {
        let Some(value) = self.header.as_ref().and_then(|header| header.get(field)) else {
            return false;
        };
        value.as_bool() == Some(true)
            || value.as_i64() == Some(1)
            || value.as_str().is_some_and(|text| {
                ["true", "yes", "on", "1"].contains(&text.to_ascii_lowercase().as_str())
            })
    }
}

pub(super) fn item(name: impl Into<String>, path: &Path, origin: Origin) -> ContextItem {
    ContextItem {
        name: name.into(),
        description: String::new(),
        path: path.to_string_lossy().to_string(),
        link_target: None,
        origin,
        plugin: None,
        state: LoadState::Active,
        reason: None,
        tokens: None,
        definition: None,
        section: Vec::new(),
        imported: false,
    }
}

/// Settings in the format of the file they come from. `table` is where TOML and YAML keep them.
pub(super) fn as_written(path: &str, table: &str, value: &impl serde::Serialize) -> Option<String> {
    let whole = HashMap::from([(table, value)]);
    let text = match Path::new(path).extension().and_then(|end| end.to_str()) {
        Some("toml") => toml::to_string_pretty(&whole).ok(),
        Some("yaml" | "yml") => serde_yaml::to_string(&whole).ok(),
        _ => None,
    };
    text.or_else(|| serde_json::to_string_pretty(value).ok())
}

impl ContextItem {
    pub(super) fn defined(mut self, definition: &serde_json::Value) -> Self {
        self.definition = Some(definition.clone());
        self
    }

    pub(super) fn listed_at<'a>(mut self, keys: impl IntoIterator<Item = &'a str>) -> Self {
        self.section = keys.into_iter().map(str::to_string).collect();
        self
    }

    /// The server as its own file would write it.
    pub(super) fn definition_text(&self) -> Option<String> {
        let server = HashMap::from([(&self.name, self.definition.as_ref()?)]);
        as_written(&self.path, "mcp_servers", &server)
    }

    pub(super) fn blocked(mut self, reason: Reason) -> Self {
        self.state = LoadState::Blocked;
        self.reason = Some(reason);
        self.tokens = None;
        self
    }
}

/// The resolved target when the entry itself is a link.
pub(super) fn link_target(path: &Path) -> Option<String> {
    path.is_symlink()
        .then(|| fs::canonicalize(path).ok())
        .flatten()
        .map(|target| target.to_string_lossy().to_string())
}

pub(super) fn entries(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().to_string(),
                entry.path(),
            )
        })
        .collect();
    found.sort();
    found
}

/// Files below `dir`, following links once. The depth bound guards against link cycles.
pub(super) fn files_below(dir: &Path, depth: usize, keep: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for (name, path) in entries(dir) {
        if path.is_dir() {
            if depth > 0 {
                found.extend(files_below(&path, depth - 1, keep));
            }
        } else if keep(&name) && path.is_file() {
            found.push(path);
        }
    }
    found
}
