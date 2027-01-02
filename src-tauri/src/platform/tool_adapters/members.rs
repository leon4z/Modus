// Purpose: Name the helpers that live side by side inside one agent, each with its own files.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Separates an agent from one of its members, as in `hermes-agent:coder`.
const SEPARATOR: char = ':';
const LARGEST_PROFILE: u64 = 256 * 1024;

/// A Hermes Agent profile or an OpenClaw agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Member {
    pub id: String,
    /// Empty for the default member of Hermes Agent, which has no name of its own.
    pub name: String,
    pub root: PathBuf,
    /// Where it reads its own copy of the global rule.
    pub rule_file: PathBuf,
    /// The one to show first.
    pub is_default: bool,
    /// The agent id alone already stands for it, so it has no address of its own.
    pub is_agent: bool,
    /// The settings of the agent name the only Skills this member may use.
    pub only_skills: Option<Vec<String>>,
}

impl Member {
    pub fn skills_dir(&self) -> PathBuf {
        self.root.join("skills")
    }

    /// Its Skills really are those of another member, and a change here would change both.
    pub fn borrows_skills(&self, all: &[Member]) -> bool {
        self.borrows(&self.skills_dir(), all)
    }

    /// The same for its settings, where it has files of its own.
    pub fn borrows_settings(&self, all: &[Member]) -> bool {
        ["config.yaml", "plugins", "hooks"].iter().any(|name| self.borrows(&self.root.join(name), all))
    }

    fn borrows(&self, path: &Path, all: &[Member]) -> bool {
        // What is not there yet would be created in the closest folder that is.
        let Some(real) = path.ancestors().find_map(|path| path.canonicalize().ok()) else {
            return false;
        };
        // Profiles of Hermes Agent are below the default one, so the closest member owns a path.
        let owner = all.iter()
            .filter_map(|member| Some((member, member.owns(&real)?)))
            .max_by_key(|(_, depth)| *depth);
        // Members can also meet in a place outside of all of them. The first one keeps it.
        let first = || {
            let (rest, here) = (path.strip_prefix(&self.root).ok()?, destination(path)?);
            all.iter().find(|member| destination(&member.root.join(rest)).as_ref() == Some(&here))
        };
        owner.map(|(owner, _)| owner).or_else(first).is_some_and(|owner| owner.id != self.id)
    }

    fn owns(&self, real: &Path) -> Option<usize> {
        // A linked member folder owns nothing: what it holds belongs to where it leads.
        let root = (!self.root.is_symlink()).then(|| self.root.canonicalize().ok()).flatten()?;
        real.starts_with(&root).then(|| root.components().count())
    }
}

/// Where a path leads, also when its end is still to be made.
fn destination(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(|known| Some(known.canonicalize().ok()?.join(path.strip_prefix(known).ok()?)))
}

/// `hermes-agent:coder` is the member `coder`, `hermes-agent` is the agent itself.
pub fn split_member(address: &str) -> (&str, Option<&str>) {
    match address.split_once(SEPARATOR) {
        Some((agent, member)) => (agent, Some(member)),
        None => (address, None),
    }
}

pub fn member_address(agent: &str, member: &str) -> String {
    format!("{agent}{SEPARATOR}{member}")
}

fn is_profile_name(name: &str) -> bool {
    name.len() <= 64
        && name != "default"
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

/// The profiles of Hermes Agent, by the rules its own `hermes profile list` follows. Files with
/// secrets only count by being there.
pub fn hermes_members(root: &Path) -> Vec<Member> {
    const SIGNS: [&str; 6] = ["config.yaml", ".env", "SOUL.md", "profile.yaml", "auth.json", "state.db"];
    let mut members = vec![Member {
        id: "default".into(),
        name: String::new(),
        root: root.into(),
        rule_file: root.join("SOUL.md"),
        is_default: true,
        is_agent: true,
        only_skills: None,
    }];
    let profiles = root.join("profiles");
    let Ok(entries) = fs::read_dir(&profiles) else {
        return members;
    };
    let mut named: Vec<Member> = entries
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok().filter(|name| is_profile_name(name))?;
            let root = entry.path();
            let live = root.is_dir()
                && SIGNS.iter().any(|sign| root.join(sign).symlink_metadata().is_ok())
                && !profiles.join(".deleted").join(&id).exists();
            live.then(|| Member {
                name: shown_name(&root).unwrap_or_else(|| id.clone()),
                id,
                rule_file: root.join("SOUL.md"),
                root,
                is_default: false,
                is_agent: false,
                only_skills: None,
            })
        })
        .collect();
    named.sort_by(|a, b| a.id.cmp(&b.id));
    members.extend(named);
    members
}

fn shown_name(root: &Path) -> Option<String> {
    let path = root.join("profile.yaml");
    let small = path.metadata().is_ok_and(|file| file.is_file() && file.len() <= LARGEST_PROFILE);
    let text = small.then(|| fs::read_to_string(path).ok()).flatten()?;
    let profile: serde_yaml::Value = serde_yaml::from_str(&text).ok()?;
    let name = profile.get("display_name")?.as_str()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_live_profiles_of_hermes_are_members() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        assert_eq!(hermes_members(root).len(), 1);
        write("profiles/coder/config.yaml", "");
        write("profiles/work/profile.yaml", "display_name: Office");
        write("profiles/gone/config.yaml", "");
        write("profiles/.deleted/gone", "deleted\n");
        write("profiles/shell/logs/a.log", "");
        write("profiles/Upper/config.yaml", "");
        write("profiles/default/config.yaml", "");
        let found: Vec<_> = hermes_members(root).into_iter().map(|m| (m.id, m.name, m.is_default)).collect();
        let member = |id: &str, name: &str, is_default| (id.to_string(), name.to_string(), is_default);
        assert_eq!(found, [member("default", "", true), member("coder", "coder", false), member("work", "Office", false)]);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_folder_belongs_to_the_member_it_leads_to() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in ["skills", "profiles/a/skills", "profiles/b", "elsewhere"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        for name in ["a", "b", "d"] {
            fs::create_dir_all(root.join("profiles").join(name)).unwrap();
            fs::write(root.join("profiles").join(name).join("SOUL.md"), "").unwrap();
        }
        let link = |to: &str, from: &str| std::os::unix::fs::symlink(root.join(to), root.join(from)).unwrap();
        link("profiles/a/skills", "profiles/b/skills");
        link("profiles/a", "profiles/c");
        link("skills", "profiles/d/skills");
        let all = hermes_members(root);
        let borrows: Vec<_> = all.iter().filter(|member| member.borrows_skills(&all)).map(|member| member.id.as_str()).collect();
        assert_eq!(borrows, ["b", "c", "d"]);
    }

    #[test]
    fn an_address_names_an_agent_or_one_member() {
        assert_eq!(split_member("hermes-agent"), ("hermes-agent", None));
        assert_eq!(split_member(&member_address("hermes-agent", "coder")), ("hermes-agent", Some("coder")));
    }
}
