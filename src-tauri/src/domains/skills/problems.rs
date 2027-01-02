// Purpose: Decide what is certainly wrong with a Skill, for Home, the Agents page and the command line.

use super::*;
use std::collections::BTreeSet;

struct Place<'a> {
    /// Empty for the shared folder, which belongs to no single agent.
    tool: &'a str,
    path: &'a str,
    status: &'a SkillStatus,
    shared: bool,
    hash: Option<&'a str>,
}

fn places(entry: &SkillEntry) -> Vec<Place<'_>> {
    fn source<'a>(tool: &'a str, source: &'a SkillSourceEntry) -> Place<'a> {
        Place {
            tool,
            path: &source.path,
            status: &source.status,
            shared: source.path_origin == "generic",
            hash: source.content_hash.as_deref(),
        }
    }
    let mut found: Vec<_> = entry.shared_sources.iter().map(|shared| source("", shared)).collect();
    for tool in &entry.tool_statuses {
        if tool.sources.is_empty() {
            found.extend(tool.path.as_deref().map(|path| Place {
                tool: &tool.tool_id,
                path,
                status: &tool.status,
                shared: tool.path_origin == "generic",
                hash: tool.content_hash.as_deref(),
            }));
        } else {
            found.extend(tool.sources.iter().map(|one| source(&tool.tool_id, one)));
        }
    }
    found.retain(|place| !place.path.is_empty());
    found
}

fn tools<'a>(places: impl Iterator<Item = &'a Place<'a>>) -> Vec<String> {
    let mut found = Vec::new();
    for place in places {
        if !place.tool.is_empty() && !found.iter().any(|tool| tool == place.tool) {
            found.push(place.tool.to_string());
        }
    }
    found
}

pub(super) fn of(entry: &SkillEntry) -> Vec<SkillProblem> {
    let places = places(entry);
    let mut problems = Vec::new();
    let broken = || places.iter().filter(|place| *place.status == SkillStatus::BrokenSymlink);
    if let Some(first) = broken().next() {
        problems.push(SkillProblem {
            kind: "broken_link",
            key: format!("broken:{}", entry.name),
            skill: entry.name.clone(),
            name: entry.display_name.clone(),
            path: first.path.into(),
            paths: vec![],
            count: None,
            tool_ids: tools(broken()),
            // A link in the shared folder belongs to no single agent, whoever reads it.
            agent_ids: tools(broken().filter(|place| !place.shared)),
        });
    }
    let usable = |status: &SkillStatus| {
        use SkillStatus::*;
        matches!(status, DirectRead | VariantInstalledCopy | VariantInstalledSymlink)
    };
    let copies = || places.iter().filter(|place| usable(place.status) && place.hash.is_some());
    let hashes: BTreeSet<&str> = copies().filter_map(|place| place.hash).collect();
    if hashes.len() > 1 {
        let mut paths = Vec::new();
        for place in copies() {
            if !paths.iter().any(|path| path == place.path) {
                paths.push(place.path.to_string());
            }
        }
        problems.push(SkillProblem {
            kind: "different_copies",
            key: format!("different:{}:{}", entry.name, hashes.iter().copied().collect::<Vec<_>>().join(",")),
            skill: entry.name.clone(),
            name: entry.display_name.clone(),
            path: String::new(),
            paths,
            count: Some(hashes.len()),
            tool_ids: tools(copies()),
            // Every agent still works with the copy it has, so it is no problem of any of them.
            agent_ids: vec![],
        });
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(path: &str, status: SkillStatus, origin: &str, hash: &str) -> SkillSourceEntry {
        SkillSourceEntry {
            tool_id: String::new(),
            tool_name: String::new(),
            status,
            path: path.into(),
            path_origin: origin.into(),
            updated_at: None,
            content_hash: (!hash.is_empty()).then(|| hash.into()),
            symlink_target: None,
            raw_link_target: None,
        }
    }

    fn tool(id: &str, sources: Vec<SkillSourceEntry>) -> ToolSkillStatus {
        ToolSkillStatus {
            tool_id: id.into(),
            tool_name: id.into(),
            status: SkillStatus::NoVariant,
            path: None,
            path_origin: String::new(),
            updated_at: None,
            content_hash: None,
            symlink_target: None,
            raw_link_target: None,
            sources,
            abnormal_state: None,
        }
    }

    fn entry(shared: Vec<SkillSourceEntry>, tools: Vec<ToolSkillStatus>) -> SkillEntry {
        SkillEntry {
            name: "old".into(),
            display_name: "Old".into(),
            description: String::new(),
            path: None,
            shared_sources: shared,
            tool_statuses: tools,
            member_statuses: vec![],
            package: None,
            problems: vec![],
        }
    }

    #[test]
    fn a_broken_link_counts_for_its_owner_and_not_for_readers_of_the_shared_folder() {
        use SkillStatus::BrokenSymlink;
        let shared = || source("/shared/old", BrokenSymlink, "generic", "");
        let found = of(&entry(vec![shared()], vec![
            tool("codex", vec![shared(), source("/codex/old", BrokenSymlink, "tool", "")]),
            tool("kiro", vec![shared()]),
        ]));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].kind, found[0].path.as_str()), ("broken_link", "/shared/old"));
        assert_eq!(found[0].tool_ids, ["codex", "kiro"]);
        assert_eq!(found[0].agent_ids, ["codex"]);
        assert_eq!(found[0].key, "broken:old");
    }

    #[test]
    fn only_copies_with_other_content_are_reported() {
        use SkillStatus::VariantInstalledCopy as Copy;
        let two = |a: &str, b: &str| of(&entry(vec![], vec![
            tool("codex", vec![source("/codex/old", Copy, "tool", a)]),
            tool("kiro", vec![source("/kiro/old", Copy, "tool", b)]),
        ]));
        assert!(two("a", "a").is_empty());
        let found = two("b", "a");
        assert_eq!((found[0].kind, found[0].key.as_str()), ("different_copies", "different:old:a,b"));
        assert_eq!((found[0].count, found[0].agent_ids.len()), (Some(2), 0));
        assert_eq!(found[0].paths.len(), 2);
    }
}
