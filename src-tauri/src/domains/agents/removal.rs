// Purpose: Delete the hook the user opened from the user's own file, without touching the rest.

use super::editing::{format, only_name, READ_ONLY};
use super::written::Place;
use super::{Hook, Removable};
use crate::platform::config_writeback::Snapshot;
use crate::platform::tool_capabilities::mcp_sources::entries::{
    remove_at, value, Step, NOT_PRESERVED,
};
use crate::platform::tool_capabilities::ToolCapabilityFormat;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Returns the backup of the file, or nothing when a folder went to the Trash. `read` finds the
/// hook as it is now.
pub(super) fn remove(
    read: impl Fn() -> Result<Hook, String>,
    keeps_order: bool,
    backups: &Path,
    trash: impl Fn(&Path) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    let hook = read()?;
    let path = Path::new(&hook.path);
    match hook.removable.ok_or(READ_ONLY)? {
        Removable::Folder => {
            trash(path.parent().ok_or(READ_ONLY)?)?;
            Ok(None)
        }
        Removable::Entry => {
            let snapshot = Snapshot::open_direct(path)?;
            if !only_name(path) {
                return Err(READ_ONLY.into());
            }
            // Read once more, so the places are those of the snapshot or the commit fails.
            let places = read()?.written.into_iter().map(|entry| entry.place);
            let places: Vec<_> = places.collect::<Option<_>>().ok_or(READ_ONLY)?;
            let format = match path.extension().and_then(|end| end.to_str()) {
                Some("yaml" | "yml") => Some(ToolCapabilityFormat::Yaml),
                _ => format(path, &snapshot.content),
            };
            let format = format.ok_or(READ_ONLY)?;
            let saved = without(&format, &snapshot.content, places, keeps_order)
                .map_err(|_| NOT_PRESERVED)?;
            snapshot.commit(path, backups, &saved).map(Some)
        }
    }
}

/// `keeps_order` is for an agent that remembers its answers by the position of a hook.
fn without(
    format: &ToolCapabilityFormat,
    content: &str,
    mut places: Vec<Place>,
    keeps_order: bool,
) -> Result<String, String> {
    // From the last one, so those still to go stay where they were found.
    places.sort();
    let mut content = content.to_string();
    for place in places.iter().rev() {
        let whole = value(format, &content)?;
        let path = widest(&whole, place, keeps_order).ok_or(NOT_PRESERVED)?;
        content = remove_at(format, &content, &path)?;
    }
    Ok(content)
}

/// The entry together with the group, the event and the set that hold nothing else.
fn widest(whole: &Value, place: &Place, keeps_order: bool) -> Option<Vec<Step>> {
    let find = |path: &[Step]| path.iter().try_fold(whole, |value, step| step.of(value));
    find(&place.path)?;
    let mut path = place.path.clone();
    while let Some((Step::Index(index), list)) = path.split_last() {
        let siblings = find(list)?.as_array()?;
        // The section itself stays, even when it is a list that is now empty.
        if list.len() <= place.section {
            break;
        }
        let in_group = matches!(list, [.., Step::Index(_), Step::Key(_)]);
        if keeps_order {
            let runs = |group: &Value| {
                group
                    .get("hooks")
                    .is_some_and(|hooks| hooks != &Value::Array(vec![]))
            };
            let mut later = siblings[index + 1..].iter();
            if in_group && later.len() > 0 {
                return None;
            }
            // An empty group holds the place for those behind it.
            if !in_group && later.any(runs) {
                return Some(place.path.clone());
            }
        }
        if siblings.len() > 1 {
            break;
        }
        let mut next = list.to_vec();
        if in_group {
            next.pop();
            path = next;
            continue;
        }
        // An event, which a set may have to itself.
        if let [.., set, Step::Key(_)] = next.as_slice() {
            let holder = &next[..next.len() - 1];
            if next.len() == place.section + 2 && matches!(set, Step::Key(_)) {
                let lists = find(holder)?
                    .as_object()?
                    .values()
                    .filter(|value| value.is_array());
                if lists.count() == 1 {
                    next.pop();
                }
            }
        }
        return Some(next);
    }
    Some(path)
}
