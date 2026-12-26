// Purpose: Keep a hook's entry as its file has it, for the one hook the user opens.
//! Commands of one group share what surrounds them, so a large file is not copied for each one.

use super::{sources, Hook};
use serde_json::{Map, Value};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

/// One place in a file that runs a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    /// `None` when the file is a plain list and `handler` is the whole item.
    around: Option<Arc<Around>>,
    /// `None` when the group is the command itself.
    handler: Option<Value>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Around {
    set: Option<Arc<Set>>,
    event: Arc<str>,
    fields: Map<String, Value>,
    seal: u64,
}

/// Hooks below a name the user gave them, with settings such as `enabled`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Set {
    name: String,
    fields: Map<String, Value>,
    seal: u64,
}

fn seal(parts: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

fn fields(value: &Value, keep: impl Fn(&str, &Value) -> bool) -> (Map<String, Value>, String) {
    let all = value.as_object().into_iter().flatten();
    let kept: Map<String, Value> = all
        .filter(|(name, value)| !value.is_null() && keep(name, value))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let text = serde_json::to_string(&kept).unwrap_or_default();
    (kept, text)
}

impl Set {
    pub fn new(name: &str, value: &Value) -> Arc<Self> {
        // The lists are the events.
        let (fields, text) = fields(value, |_, value| !value.is_array());
        Arc::new(Self {
            name: name.into(),
            fields,
            seal: seal((name, text)),
        })
    }
}

impl Around {
    pub fn new(set: Option<&Arc<Set>>, event: &Arc<str>, group: &Value) -> Arc<Self> {
        let (fields, text) = fields(group, |name, value| name != "hooks" || !value.is_array());
        Arc::new(Self {
            set: set.cloned(),
            event: event.clone(),
            fields,
            seal: seal((set.map(|set| set.seal), event, text)),
        })
    }
}

impl Entry {
    pub fn within(around: &Arc<Around>, handler: Option<&Value>) -> Self {
        Self {
            around: Some(around.clone()),
            handler: handler.cloned(),
        }
    }

    pub fn listed(item: &Value) -> Self {
        Self {
            around: None,
            handler: Some(item.clone()),
        }
    }
}

fn joined(entries: &[Entry]) -> Value {
    let mut listed = Vec::new();
    let mut root = Map::new();
    for entry in entries {
        let Some(around) = &entry.around else {
            listed.extend(entry.handler.clone());
            continue;
        };
        let mut group = around.fields.clone();
        if let Some(handler) = &entry.handler {
            group.insert("hooks".into(), Value::Array(vec![handler.clone()]));
        }
        let events = match &around.set {
            Some(set) => root
                .entry(set.name.clone())
                .or_insert_with(|| Value::Object(set.fields.clone()))
                .as_object_mut(),
            None => Some(&mut root),
        };
        let groups = events.map(|events| {
            events
                .entry(around.event.to_string())
                .or_insert_with(|| Value::Array(Vec::new()))
        });
        if let Some(Value::Array(groups)) = groups {
            groups.push(Value::Object(group));
        }
    }
    if listed.is_empty() {
        Value::Object(root)
    } else {
        Value::Array(listed)
    }
}

impl Hook {
    /// Changes with anything `definition_text` would show, so an old list never opens another hook.
    pub(super) fn fingerprint(&self) -> String {
        let entries: Vec<_> = self
            .written
            .iter()
            .map(|entry| {
                let around = entry.around.as_ref().map(|around| around.seal);
                (around, entry.handler.as_ref().map(Value::to_string))
            })
            .collect();
        let parts = (&self.path, &self.plugin, &self.events, self.exact, entries);
        format!("{:016x}", seal(parts))
    }

    /// The entry with everything it holds. A hook kept as a folder is described by its own file.
    pub(super) fn definition_text(&self) -> Option<String> {
        if self.written.is_empty() {
            return sources::text(Path::new(&self.path));
        }
        sources::as_written(&self.path, "hooks", &joined(&self.written))
    }
}
