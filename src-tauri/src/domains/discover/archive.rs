//! Reads the skills out of a repository archive without touching the disk.
use crate::platform::tool_capabilities::skills::parse_skill_frontmatter;
use flate2::read::GzDecoder;
use std::collections::{BTreeMap, HashSet};
use std::io::Read;

/// Limits on what an archive may unpack to. A crafted one can grow a thousandfold.
const MOST_UNPACKED: u64 = 400 * 1024 * 1024;
const MOST_KEPT: usize = 80 * 1024 * 1024;
const MOST_ENTRIES: usize = 60_000;
pub(super) const LONGEST_HEADER: usize = 256 * 1024;

pub struct File {
    pub data: Vec<u8>,
    pub runs: bool,
}

pub struct Skill {
    /// The folder inside the repository. Empty when the repository itself is the skill.
    pub folder: String,
    /// The folder name the skill gets on this Mac.
    pub name: String,
    pub description: String,
    pub files: BTreeMap<String, File>,
    /// Links and files that cannot be added.
    pub skipped: Vec<String>,
}

/// Archives hold one top folder, which this drops. `None` for anything that is not a plain path.
fn inner(path: &str) -> Option<&str> {
    let path = path.trim_end_matches('/');
    let plain = !path.contains(['\\', '\0'])
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
    path.split_once('/').filter(|_| plain).map(|(_, path)| path)
}

/// Folders that are never part of a skill.
fn ignored(path: &str) -> bool {
    path.split('/')
        .any(|part| matches!(part, ".git" | "node_modules" | ".DS_Store" | "__MACOSX"))
}

/// Whether the work is no longer wanted.
type Stop<'a> = &'a dyn Fn() -> bool;

fn walk(
    bytes: &[u8],
    limit: u64,
    stop: Stop,
    mut visit: impl FnMut(&str, &mut tar::Entry<std::io::Take<GzDecoder<&[u8]>>>) -> Result<(), String>,
) -> Result<(), String> {
    let mut archive = tar::Archive::new(GzDecoder::new(bytes).take(limit));
    let entries = archive.entries().map_err(|_| "unreadable")?;
    for (count, entry) in entries.enumerate() {
        if count >= MOST_ENTRIES {
            return Err("too_large".into());
        }
        if stop() {
            return Err("cancelled".into());
        }
        let mut entry = entry.map_err(|_| "unreadable")?;
        let Ok(path) = String::from_utf8(entry.path_bytes().to_vec()) else {
            continue;
        };
        if let Some(path) = inner(&path).filter(|path| !ignored(path)) {
            visit(path, &mut entry)?;
        }
    }
    if archive.into_inner().limit() == 0 {
        return Err("too_large".into());
    }
    Ok(())
}

/// A folder name every agent accepts. Agents that follow the specification skip a skill whose
/// folder is named differently from its header, so the header comes first.
fn folder_name(header: &str, folder: &str, repo: &str) -> String {
    let fits = |name: &str| {
        !name.is_empty()
            && name.len() <= 64
            && !name.starts_with(['.', '-'])
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    let own = folder.rsplit('/').next().filter(|name| !name.is_empty());
    let own = own.unwrap_or(repo);
    if fits(header) {
        return header.into();
    }
    if fits(own) {
        return own.into();
    }
    let mut name = String::new();
    for c in own.chars().take(64) {
        if c.is_ascii_alphanumeric() {
            name.push(c.to_ascii_lowercase());
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    let name = name.trim_matches('-');
    if name.is_empty() { "skill" } else { name }.into()
}

/// Every file below `folder`. Small JSON files come with their content, others are only named.
pub fn files(
    bytes: &[u8],
    folder: &str,
    largest: u64,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut found = BTreeMap::new();
    let mut total = 0;
    walk(bytes, MOST_UNPACKED, &|| false, |path, entry| {
        let inside = match folder {
            "" => Some(path),
            folder => path
                .strip_prefix(folder)
                .and_then(|path| path.strip_prefix('/')),
        };
        let Some(path) = inside.filter(|_| !entry.header().entry_type().is_dir()) else {
            return Ok(());
        };
        let mut data = Vec::new();
        let small = entry.header().entry_type().is_file() && entry.size() <= largest;
        if small && path.ends_with(".json") {
            entry.read_to_end(&mut data).map_err(|_| "unreadable")?;
            total += data.len();
            if total > MOST_KEPT {
                return Err("too_large".into());
            }
        }
        found.insert(path.to_string(), data);
        Ok(())
    })?;
    if found.is_empty() {
        return Err("not_found".into());
    }
    Ok(found)
}

/// One file by its path inside the repository.
pub fn file(bytes: &[u8], wanted: &str, largest: u64) -> Result<Vec<u8>, String> {
    let mut found = None;
    walk(bytes, MOST_UNPACKED, &|| false, |path, entry| {
        if path == wanted && entry.header().entry_type().is_file() {
            if entry.size() > largest {
                return Err("too_large".into());
            }
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|_| "unreadable")?;
            found = Some(data);
        }
        Ok(())
    })?;
    found.ok_or_else(|| "not_found".into())
}

/// Opens a zip file. Its files may hold more than one unpacks, so sizes are checked again.
fn unzip(bytes: &[u8]) -> Result<zip::ZipArchive<std::io::Cursor<&[u8]>>, String> {
    let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "unreadable")?;
    if archive.len() > MOST_ENTRIES {
        return Err("too_large".into());
    }
    Ok(archive)
}

fn whole(file: impl Read, largest: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    let mut limited = file.take(largest + 1);
    limited.read_to_end(&mut data).map_err(|_| "unreadable")?;
    if data.len() as u64 > largest {
        return Err("too_large".into());
    }
    Ok(data)
}

/// `files` for a zip file, which has no top folder to drop.
pub fn package(bytes: &[u8], folder: &str, largest: u64) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut archive = unzip(bytes)?;
    let (mut found, mut total) = (BTreeMap::new(), 0);
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|_| "unreadable")?;
        let path = file.name().to_string();
        let path = match folder {
            "" => Some(path.as_str()),
            folder => path.strip_prefix(folder).and_then(|path| path.strip_prefix('/')),
        };
        let Some(path) = path.filter(|path| inner(&format!("x/{path}")).is_some() && !ignored(path)) else {
            continue;
        };
        let path = path.to_string();
        if !file.is_file() {
            continue;
        }
        let mut data = Vec::new();
        if path.ends_with(".json") && file.size() <= largest {
            data = whole(file, largest)?;
            total += data.len();
            if total > MOST_KEPT {
                return Err("too_large".into());
            }
        }
        found.insert(path, data);
    }
    if found.is_empty() {
        return Err("not_found".into());
    }
    Ok(found)
}

/// `file` for a zip file.
pub fn packaged(bytes: &[u8], wanted: &str, largest: u64) -> Result<Vec<u8>, String> {
    let mut archive = unzip(bytes)?;
    let file = archive.by_name(wanted).map_err(|_| "not_found")?;
    if !file.is_file() {
        return Err("not_found".into());
    }
    whole(file, largest)
}

pub fn skills(bytes: &[u8], repo: &str, stop: Stop) -> Result<Vec<Skill>, String> {
    unpack(bytes, repo, MOST_UNPACKED, MOST_KEPT, stop)
}

fn unpack(
    bytes: &[u8],
    repo: &str,
    limit: u64,
    kept: usize,
    stop: Stop,
) -> Result<Vec<Skill>, String> {
    let mut folders: Vec<String> = Vec::new();
    walk(bytes, limit, stop, |path, entry| {
        if entry.header().entry_type().is_file() {
            if let Some(folder) = path.strip_suffix("SKILL.md") {
                if folder.is_empty() || folder.ends_with('/') {
                    folders.push(folder.trim_end_matches('/').into());
                }
            }
        }
        Ok(())
    })?;
    folders.sort();
    folders.dedup();
    let mut found: BTreeMap<String, Skill> = folders
        .into_iter()
        .map(|folder| {
            let skill = Skill {
                folder: folder.clone(),
                name: String::new(),
                description: String::new(),
                files: BTreeMap::new(),
                skipped: Vec::new(),
            };
            (folder, skill)
        })
        .collect();
    if found.is_empty() {
        return Err("no_skills".into());
    }
    let mut total = 0;
    walk(bytes, limit, stop, |path, entry| {
        // A skill inside another one belongs to the inner skill alone, except that a repository
        // that is one skill keeps everything it ships with.
        let owner = std::iter::successors(Some(path), |path| {
            Some(path.rsplit_once('/').map_or("", |(folder, _)| folder))
                .filter(|_| !path.is_empty())
        })
        .skip(1)
        .find(|folder| found.contains_key(*folder));
        let Some(skill) = owner.and_then(|folder| found.get_mut(folder)) else {
            return Ok(());
        };
        let relative = path[skill.folder.len()..]
            .trim_start_matches('/')
            .to_string();
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            return Ok(());
        }
        if !kind.is_file() {
            skill.skipped.push(relative);
            return Ok(());
        }
        total += usize::try_from(entry.size()).map_err(|_| "too_large")?;
        if total > kept {
            return Err("too_large".into());
        }
        let mut data = Vec::new();
        entry.read_to_end(&mut data).map_err(|_| "unreadable")?;
        let runs = entry.header().mode().is_ok_and(|mode| mode & 0o111 != 0);
        skill.files.insert(relative, File { data, runs });
        Ok(())
    })?;
    let mut skills: Vec<Skill> = found.into_values().collect();
    for skill in &mut skills {
        let Some(main) = skill.files.get("SKILL.md") else {
            continue;
        };
        let header = String::from_utf8_lossy(&main.data[..main.data.len().min(LONGEST_HEADER)]);
        let (name, description) = parse_skill_frontmatter(&header);
        skill.name = folder_name(name.trim(), &skill.folder, repo);
        skill.description = description;
    }
    skills.retain(|skill| !skill.name.is_empty());
    // Repositories often ship the same skill once per agent. The plainest folder stands for all.
    skills.sort_by_key(|skill| {
        let hidden = skill.folder.split('/').any(|part| part.starts_with('.'));
        (skill.name.to_lowercase(), hidden, skill.folder.len())
    });
    let mut seen = HashSet::new();
    let first: Vec<bool> = skills
        .iter()
        .map(|skill| {
            let files: Vec<_> = skill
                .files
                .iter()
                .map(|(path, file)| (path, &file.data))
                .collect();
            seen.insert((&skill.name, files))
        })
        .collect();
    let mut first = first.into_iter();
    skills.retain(|_| first.next() == Some(true));
    Ok(skills)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use std::io::Write;

    /// Entries are (path, text). A path ending in `*` runs, `path -> target` is a link.
    pub fn pack(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        for (path, text) in entries {
            let mut header = tar::Header::new_gnu();
            let (path, link) = path.split_once(" -> ").unwrap_or((path, ""));
            let runs = path.ends_with('*');
            let path = path.trim_end_matches('*');
            // Written directly, because the builder refuses the bad paths these tests need.
            header.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
            header.set_mode(if runs { 0o755 } else { 0o644 });
            if link.is_empty() {
                header.set_size(text.len() as u64);
            } else {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_link_name(link).unwrap();
                header.set_size(0);
            }
            header.set_cksum();
            let text = if link.is_empty() {
                text.as_bytes()
            } else {
                b""
            };
            tar.append(&header, text).unwrap();
        }
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(&tar.into_inner().unwrap()).unwrap();
        gz.finish().unwrap()
    }

    pub fn text(name: &str) -> String {
        format!("---\nname: {name}\ndescription: Does {name}\n---\n# {name}\n")
    }

    fn listed(entries: &[(&str, &str)]) -> Vec<(String, String, Vec<String>)> {
        skills(&pack(entries), "repo", &|| false)
            .unwrap()
            .into_iter()
            .map(|skill| (skill.folder, skill.name, skill.files.into_keys().collect()))
            .collect()
    }

    #[test]
    fn finds_each_skill_with_its_own_files() {
        let (pdf, inner) = (text("pdf"), text("inner"));
        let rows = listed(&[
            ("r/README.md", "x"),
            ("r/skills/pdf/SKILL.md", &pdf),
            ("r/skills/pdf/scripts/run.sh*", "x"),
            ("r/skills/pdf/node_modules/x.js", "x"),
            ("r/skills/pdf/more/SKILL.md", &inner),
            ("r/skills/pdf/more/a.md", "x"),
            ("r/skills/other/NOT-SKILL.md", "x"),
        ]);
        assert_eq!(
            rows,
            [
                (
                    "skills/pdf/more".into(),
                    "inner".into(),
                    vec!["SKILL.md".into(), "a.md".into()]
                ),
                (
                    "skills/pdf".into(),
                    "pdf".into(),
                    vec!["SKILL.md".into(), "scripts/run.sh".into()]
                ),
            ]
        );
    }

    #[test]
    fn a_repository_can_be_one_skill() {
        let rows = listed(&[("r/SKILL.md", "# no header"), ("r/docs/a.md", "x")]);
        assert_eq!(
            rows,
            [(
                String::new(),
                "repo".into(),
                vec!["SKILL.md".into(), "docs/a.md".into()]
            )]
        );
    }

    #[test]
    fn copies_for_other_agents_are_listed_once() {
        let pdf = text("pdf");
        let rows = listed(&[
            ("r/.claude/skills/pdf/SKILL.md", &pdf),
            ("r/skills/pdf/SKILL.md", &pdf),
            ("r/old/pdf/SKILL.md", &format!("{pdf}changed")),
            ("r/a/longer/pdf/SKILL.md", &pdf),
        ]);
        let folders: Vec<_> = rows.iter().map(|row| row.0.as_str()).collect();
        assert_eq!(folders, ["old/pdf", "skills/pdf"]);
    }

    #[test]
    fn unsafe_paths_and_links_are_never_kept() {
        let pdf = text("pdf");
        let bytes = pack(&[
            ("r/pdf/SKILL.md", &pdf),
            ("r/pdf/../../out.md", "x"),
            ("/r/pdf/abs.md", "x"),
            ("/pdf/abs.md", "x"),
            ("../pdf/up.md", "x"),
            ("r/pdf//twice.md", "x"),
            ("r/pdf/a\\b.md", "x"),
            ("r/pdf/link -> ../../secret", ""),
        ]);
        let found = skills(&bytes, "repo", &|| false).unwrap();
        assert_eq!(found[0].files.keys().collect::<Vec<_>>(), ["SKILL.md"]);
        assert_eq!(found[0].skipped, ["link"]);
    }

    #[test]
    fn names_that_cannot_be_folders_are_replaced() {
        for (header, folder, name) in [
            ("../x", "skills/pdf", "pdf"),
            (".hidden", "skills/pdf", "pdf"),
            ("My Skill", "skills/My Skill!", "my-skill"),
            ("", "技能", "skill"),
        ] {
            assert_eq!(folder_name(header, folder, "repo"), name);
        }
    }

    #[test]
    fn oversized_or_broken_archives_stop() {
        let long = "x".repeat(40_000);
        let bytes = pack(&[("r/a/SKILL.md", &text("a")), ("r/a/big", &long)]);
        assert_eq!(
            unpack(&bytes, "r", 20_000, 1 << 20, &|| false)
                .err()
                .unwrap(),
            "unreadable"
        );
        assert_eq!(
            unpack(&bytes, "r", 1 << 20, 9_000, &|| false)
                .err()
                .unwrap(),
            "too_large"
        );
        assert_eq!(skills(b"nope", "r", &|| false).err().unwrap(), "unreadable");
        assert_eq!(
            skills(&pack(&[("r/a.md", "x")]), "r", &|| false)
                .err()
                .unwrap(),
            "no_skills"
        );
        assert_eq!(skills(&bytes, "r", &|| true).err().unwrap(), "cancelled");
    }
}
