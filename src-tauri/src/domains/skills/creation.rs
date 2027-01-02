//! Create independent skills without replacing an existing entry. The proposed
//! directory is always re-resolved from the active capabilities at save time.
use super::*;
use crate::platform::{
    config_writeback::{move_exclusive, Snapshot},
    env,
    tool_catalog::availability,
};
use operations::{find_skill_dirs_in_root, sanitize_skill_dir_name};
use serde::Serialize;

#[derive(Serialize)]
pub struct Destination {
    pub id: String,
    pub root: PathBuf,
}

fn direct(path: &Path) -> Result<(), String> {
    availability::require_path(path, true)?;
    if path.components().collect::<PathBuf>().as_os_str() != path.as_os_str()
        || !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        || !Snapshot::is_direct(path)
    {
        return Err("unsafe_path".into());
    }
    Ok(())
}

pub(super) fn destinations(registry: &ToolRegistry) -> Vec<Destination> {
    writable_directories(&enabled_agents_and_members(registry), true)
}

fn writable_directories(tools: &[DetectedTool], new_skill: bool) -> Vec<Destination> {
    let mut result = vec![];
    let shared = env::generic_skills_dir();
    if direct(&shared).is_ok() {
        result.push(Destination {
            id: "generic".into(),
            root: shared,
        });
    }
    for tool in tools {
        for cap in detected_tool_skill_projections(tool) {
            if cap.source_role != ToolCapabilitySourceRole::SkillToolDirectory
                || !cap.evidence.is_writable()
                || !cap.allows(&ToolCapabilityAction::Save)
                || (new_skill && !cap.allows(&ToolCapabilityAction::Copy))
            {
                continue;
            }
            if let Some(root) = capability_declared_source_path(&cap.evidence) {
                if direct(&root).is_ok()
                    && !result.iter().any(|r| r.id == tool.id && r.root == root)
                {
                    result.push(Destination {
                        id: tool.id.clone(),
                        root,
                    });
                }
            }
        }
    }
    result
}

pub(super) fn ensure_vacant(path: &Path) -> Result<(), String> {
    if path.is_symlink() || path.try_exists().map_err(|e| e.to_string())? {
        return Err("skill_exists".into());
    }
    direct(path)
}

fn stage(path: &Path, fill: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    ensure_vacant(path)?;
    let parent = path.parent().ok_or("unsafe_path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = tempfile::Builder::new()
        .prefix(".modus-skill-")
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    fill(temp.path())?;
    ensure_vacant(path)?;
    move_exclusive(temp.path(), path)
}

fn copy_tree(source: &Path, target: Option<&Path>) -> Result<(), String> {
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let src = entry.path();
        let dest = target.map(|dir| dir.join(entry.file_name()));
        direct(&src)?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            if let Some(dir) = &dest {
                fs::create_dir(dir).map_err(|e| e.to_string())?;
            }
            copy_tree(&src, dest.as_deref())?;
        } else if kind.is_file() {
            if let Some(file) = dest {
                fs::copy(src, file).map_err(|e| e.to_string())?;
            }
        } else {
            return Err("unsafe_path".into());
        }
    }
    Ok(())
}

pub(super) fn validate_copy(source: &Path) -> Result<(), String> {
    direct(source)?;
    copy_tree(source, None)
}

pub(super) fn copy_new(source: &Path, target: &Path) -> Result<(), String> {
    direct(source)?;
    if target.starts_with(source) || !is_valid_skill_dir(source) {
        return Err("unsafe_path".into());
    }
    stage(target, |temp| copy_tree(source, Some(temp)))
}

/// Whether a new skill has a name and a header agents accept.
pub(crate) fn check_new(name: &str, content: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 64
        || name.starts_with('-')
        || name.ends_with('-')
        || name.contains("--")
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("invalid_name".into());
    }
    let yaml = content
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---\n"))
        .ok_or("invalid_skill")?;
    let meta: serde_yaml::Value = serde_yaml::from_str(yaml.0).map_err(|_| "invalid_skill")?;
    if meta["name"].as_str() != Some(name)
        || meta["description"].as_str().unwrap_or("").trim().is_empty()
        || yaml.1.trim().is_empty()
    {
        return Err("invalid_skill".into());
    }
    Ok(())
}

fn create(root: &Path, name: &str, content: &str) -> Result<PathBuf, String> {
    check_new(name, content)?;
    let target = root.join(name);
    stage(&target, |dir| {
        fs::write(dir.join("SKILL.md"), content).map_err(|e| e.to_string())
    })?;
    Ok(target)
}

/// Skills with this folder name wherever the owner of a destination looks for its own skills.
fn same_name(
    registry: &ToolRegistry,
    id: &str,
    root: &Path,
    name: &str,
) -> Result<Vec<PathBuf>, String> {
    let tools = enabled_tools(registry);
    if !writable_directories(&tools, true)
        .iter()
        .any(|d| d.id == id && d.root == root)
    {
        return Err("unsafe_path".into());
    }
    same_name_among(&tools, id, root, name)
}

fn enabled_tools(registry: &ToolRegistry) -> Vec<DetectedTool> {
    inventory_detected_tools_for_config(registry, &crate::platform::config::load_config())
}

fn same_name_among(
    tools: &[DetectedTool],
    id: &str,
    root: &Path,
    name: &str,
) -> Result<Vec<PathBuf>, String> {
    let roots = if id == "generic" {
        vec![root.to_path_buf()]
    } else {
        let tool = tools.iter().find(|t| t.id == id).ok_or("unsafe_path")?;
        tool_skill_roots(tool, &[ToolCapabilityAction::View])
    };
    Ok(roots
        .iter()
        .flat_map(|dir| find_skill_dirs_in_root(dir, name))
        .collect())
}

/// Without the members whose Skills are really those of another one.
fn enabled_agents_and_members(registry: &ToolRegistry) -> Vec<DetectedTool> {
    let config = crate::platform::config::load_config();
    let mut tools = inventory_detected_tools_for_config(registry, &config);
    let linked: Vec<String> = registry.members().into_iter()
        .filter(|member| member.linked)
        .map(|member| member.address)
        .collect();
    let members = registry.detect_members(&tools, &config);
    tools.extend(members.into_iter().filter(|member| !linked.contains(&member.id)));
    tools
}

/// A folder a downloaded skill can be added to, with the skills already there under that name.
#[derive(Serialize)]
pub(crate) struct Place {
    pub id: String,
    pub root: PathBuf,
    pub existing: Vec<PathBuf>,
}

/// Where the skill can go, and the enabled agents that read the shared folder on their own.
/// Looking for agents takes a while, so both come from one look.
pub(crate) fn places(registry: &ToolRegistry, name: &str) -> (Vec<Place>, Vec<String>) {
    let tools = enabled_agents_and_members(registry);
    let places = writable_directories(&tools, true)
        .into_iter()
        .filter_map(|Destination { id, root }| {
            let existing = same_name_among(&tools, &id, &root, name).ok()?;
            Some(Place { id, root, existing })
        })
        .collect();
    let readers = tools
        .into_iter()
        .filter(detected_tool_can_read_shared_skills)
        .map(|tool| tool.id)
        .collect();
    (places, readers)
}

/// Skill folders in the shared folder and in those of every enabled agent.
pub(crate) fn existing(registry: &ToolRegistry) -> Vec<PathBuf> {
    let mut roots = vec![env::generic_skills_dir()];
    for tool in enabled_agents_and_members(registry) {
        roots.extend(tool_skill_roots(&tool, &[ToolCapabilityAction::View]));
    }
    roots.sort();
    roots.dedup();
    roots
        .iter()
        .flat_map(|root| list_skill_paths_in_dir(root))
        .collect()
}

pub(crate) struct NewFile<'a> {
    pub path: &'a str,
    pub data: &'a [u8],
    pub runs: bool,
}

/// Writes a complete skill, or nothing. An existing skill with the same name is never replaced.
pub(crate) fn add(
    registry: &ToolRegistry,
    id: &str,
    root: &Path,
    name: &str,
    files: &[NewFile],
) -> Result<PathBuf, String> {
    let name = sanitize_skill_dir_name(name)?;
    if !same_name(registry, id, root, &name)?.is_empty() {
        return Err("skill_exists".into());
    }
    let target = root.join(name);
    stage(&target, |dir| write_files(dir, files))?;
    Ok(target)
}

fn write_files(dir: &Path, files: &[NewFile]) -> Result<(), String> {
    use std::io::Write;
    if !files.iter().any(|file| file.path == "SKILL.md") {
        return Err("invalid_skill".into());
    }
    for file in files {
        let relative = Path::new(file.path);
        if !relative
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err("unsafe_path".into());
        }
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().ok_or("unsafe_path")?).map_err(|e| e.to_string())?;
        // Names that differ only in case would overwrite each other here.
        let mut written = fs::File::create_new(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => "unsafe_path".to_string(),
            _ => e.to_string(),
        })?;
        written.write_all(file.data).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        if file.runs {
            use std::os::unix::fs::PermissionsExt;
            written
                .set_permissions(fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub(crate) fn save(
    registry: &ToolRegistry,
    id: String,
    root: PathBuf,
    name: String,
    content: String,
) -> Result<PathBuf, String> {
    if !same_name(registry, &id, &root, &name)?.is_empty() {
        return Err("skill_exists".into());
    }
    create(&root, &name, &content)
}

fn check_entry(registry: &ToolRegistry, source: &Path, relative: &str) -> Result<(), String> {
    direct(source)?;
    if !is_valid_skill_dir(source)
        || !writable_directories(&enabled_tools(registry), false)
            .iter()
            .any(|d| {
                source.starts_with(&d.root)
                    && list_skill_paths_in_dir(&d.root).iter().any(|p| p == source)
            })
    {
        return Err("unsafe_path".into());
    }
    if relative.split('/').any(|s| {
        s.trim().is_empty()
            || s.starts_with('.')
            || s.contains('\\')
            || s.eq_ignore_ascii_case("SKILL.md")
    }) {
        return Err("unsafe_path".into());
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryAction {
    Rename(String),
    Trash { folder: bool },
}

pub(crate) fn change_entry(
    registry: &ToolRegistry,
    source: &Path,
    relative: &str,
    action: EntryAction,
) -> Result<(), String> {
    check_entry(registry, source, relative)?;
    let path = source.join(relative);
    direct(&path)?;
    let parent = path.parent().ok_or("unsafe_path")?;
    // Match the actual directory entry so filesystem aliases cannot bypass SKILL.md protection.
    if !(path.is_file() || path.is_dir())
        || !fs::read_dir(parent)
            .map_err(|e| e.to_string())?
            .flatten()
            .any(|entry| Some(entry.file_name().as_os_str()) == path.file_name())
    {
        return Err("unsafe_path".into());
    }
    match action {
        EntryAction::Rename(name) => {
            if name.trim().is_empty()
                || name.starts_with('.')
                || name.contains(['/', '\\'])
                || name.eq_ignore_ascii_case("SKILL.md")
            {
                return Err("unsafe_path".into());
            }
            let target = parent.join(name);
            ensure_vacant(&target)?;
            move_exclusive(&path, &target)
        }
        EntryAction::Trash { folder } => {
            if path.is_dir() != folder {
                return Err("unsafe_path".into());
            }
            trash_entry(&path).map(|_| ())
        }
    }
}

pub(crate) fn add_entry(
    registry: &ToolRegistry,
    source: PathBuf,
    relative: String,
    folder: bool,
) -> Result<(), String> {
    check_entry(registry, &source, &relative)?;
    let dest = source.join(relative);
    ensure_vacant(&dest)?;
    fs::create_dir_all(dest.parent().ok_or("unsafe_path")?).map_err(|e| e.to_string())?;
    ensure_vacant(&dest)?;
    if folder {
        fs::create_dir(dest)
    } else {
        fs::File::create_new(dest).map(|_| ())
    }
    .map_err(|e| e.to_string())
}

/// Whether a file can be added to a Skill at this place.
pub(crate) fn check_new_file(
    registry: &ToolRegistry,
    source: &Path,
    relative: &str,
) -> Result<(), String> {
    check_entry(registry, source, relative)?;
    ensure_vacant(&source.join(relative))
}

/// Adds a file with its text, or nothing at all.
pub(crate) fn add_file(
    registry: &ToolRegistry,
    source: &Path,
    relative: &str,
    content: &str,
) -> Result<(), String> {
    check_new_file(registry, source, relative)?;
    let path = source.join(relative);
    let parent = path.parent().ok_or("unsafe_path")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = tempfile::Builder::new()
        .prefix(".modus-skill-")
        .tempdir_in(parent)
        .map_err(|e| e.to_string())?;
    let staged = temp.path().join("file");
    fs::write(&staged, content).map_err(|e| e.to_string())?;
    ensure_vacant(&path)?;
    move_exclusive(&staged, &path)
}

pub(crate) fn shared_change(
    registry: &ToolRegistry,
    name: String,
    path: PathBuf,
    remove: bool,
    expected: Option<String>,
    trash: SkillTrash,
) -> Result<(OperationPreview, String), String> {
    use sha2::{Digest, Sha256};
    let name = sanitize_skill_dir_name(&name)?;
    let shared = env::generic_skills_dir();
    direct(&shared)?;
    if path.components().collect::<PathBuf>().as_os_str() != path.as_os_str() {
        return Err("unsafe_path".into());
    }
    let unlink = remove && path.is_symlink();
    if unlink {
        direct(path.parent().ok_or("unsafe_path")?)?;
    } else {
        direct(&path)?;
    }
    if (!unlink && !is_valid_skill_dir(&path))
        || path.file_name().and_then(|n| n.to_str()) != Some(&name)
    {
        return Err("unsafe_path".into());
    }
    let mut preview = OperationPreview::default();
    let target = shared.join(&name);
    if remove {
        if !find_skill_dirs_in_root(&shared, &name).contains(&path) {
            return Err("unsafe_path".into());
        }
        push_preview_change_with_entry_kind(
            &mut preview,
            PreviewChangeKind::Delete,
            ACTION_DELETE_SKILL,
            &name,
            SUBJECT_SHARED,
            &path,
            Some(if unlink { "symlink" } else { "file" }),
        );
        let mut affected = Vec::new();
        let config = crate::platform::config::load_config();
        let mut tools = registry.detect_all_for_config(&config);
        tools.extend(registry.detect_members(&tools, &config));
        for tool in tools.into_iter().filter(|t| t.detected) {
            // A member with a copy of its own goes on using that.
            let has_own = crate::platform::tool_adapters::members::split_member(&tool.id).1.is_some()
                && tool_skill_roots(&tool, &[ToolCapabilityAction::View]).iter()
                    .any(|root| find_skill_dirs_in_root(root, &name).iter().any(|own| own.exists() && !skill_path_resolves_to(own, &path)));
            if !has_own && detected_tool_can_read_shared_skills(&tool) {
                affected.push(tool.name.clone());
            }
            for root in tool_skill_roots(&tool, &[ToolCapabilityAction::View]) {
                for p in list_skill_paths_in_dir(&root) {
                    if p.is_symlink() && skill_path_resolves_to(&p, &path) {
                        affected.push(format!("{} · {}", tool.name, p.display()));
                    }
                }
            }
        }
        affected.sort();
        affected.dedup();
        preview.message = Some(affected.join("\n"));
    } else {
        let known =
            inventory_detected_tools_for_config(registry, &crate::platform::config::load_config())
                .iter()
                .any(|tool| {
                    tool_skill_roots(tool, &[ToolCapabilityAction::View])
                        .iter()
                        .any(|root| find_skill_dirs_in_root(root, &name).contains(&path))
                });
        if !known || path.starts_with(&shared) {
            return Err("unsafe_path".into());
        }
        validate_copy(&path)?;
        ensure_vacant(&target)?;
        if !find_skill_dirs_in_root(&shared, &name).is_empty() {
            return Err("skill_exists".into());
        }
        push_preview_change_with_entry_kind(
            &mut preview,
            PreviewChangeKind::Create,
            ACTION_COPY,
            &name,
            SUBJECT_SHARED,
            &target,
            Some("file"),
        );
    }
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(&preview).map_err(|e| e.to_string())?);
    hash.update(path.as_os_str().as_encoded_bytes());
    if unlink {
        hash.update(
            fs::read_link(&path)
                .map_err(|e| e.to_string())?
                .as_os_str()
                .as_encoded_bytes(),
        );
    } else {
        hash.update(crate::platform::config::compute_skill_hash(&path)?);
    }
    let revision = format!("{:x}", hash.finalize());
    if let Some(expected) = expected {
        if expected != revision {
            return Err("stale_skill".into());
        }
        if remove && !unlink {
            // Do not follow or remove any tool link.
            trash(&path)?;
        } else if remove {
            // Finder cannot show what a trashed link pointed to, so keep the link with the backups.
            let backup = env::data_dir()
                .join("backups/skills")
                .join(chrono::Utc::now().format("%Y%m%d-%H%M%S-%f").to_string());
            direct(&backup)?;
            fs::create_dir_all(&backup).map_err(|e| e.to_string())?;
            move_exclusive(&path, &backup.join(name))?;
        } else {
            copy_new(&path, &target)?
        }
    }
    Ok((preview, revision))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_skill_checks_name_and_never_replaces_existing_files() {
        let temp = tempfile::tempdir().unwrap();
        let text = "---\nname: demo\ndescription: demo\n---\n# demo";
        assert!(create(temp.path(), "../demo", text).is_err());
        assert!(create(temp.path(), "other", text).is_err());
        let file = create(temp.path(), "demo", text).unwrap().join("SKILL.md");
        assert!(create(temp.path(), "demo", &format!("{text} changed")).is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), text);
    }
    #[cfg(unix)]
    #[test]
    fn downloaded_files_are_written_whole_or_not_at_all() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("demo");
        let file = |path, runs| NewFile {
            path,
            data: b"x",
            runs,
        };
        let main = || file("SKILL.md", false);
        for bad in ["../out", "/out", "a/../../out", "skill.md"] {
            let files = [main(), file(bad, false)];
            assert!(
                stage(&target, |dir| write_files(dir, &files)).is_err(),
                "{bad}"
            );
        }
        assert!(stage(&target, |dir| write_files(dir, &[file("a.md", false)])).is_err());
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
        let files = [main(), file("bin/run", true)];
        stage(&target, |dir| write_files(dir, &files)).unwrap();
        let mode = |path: &str| {
            fs::metadata(target.join(path))
                .unwrap()
                .permissions()
                .mode()
        };
        assert_eq!(mode("bin/run") & 0o111, 0o111);
        assert_eq!(mode("SKILL.md") & 0o111, 0);
        assert!(stage(&target, |dir| write_files(dir, &files)).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn copy_rejects_nested_links_and_occupied_paths() {
        let temp = tempfile::tempdir().unwrap();
        let src = create(
            temp.path(),
            "demo",
            "---\nname: demo\ndescription: demo\n---\n# demo",
        )
        .unwrap();
        let dst = temp.path().join("copy");
        std::os::unix::fs::symlink(&src, src.join("loop")).unwrap();
        assert!(copy_new(&src, &dst).is_err());
        assert!(!dst.exists());
        fs::remove_file(src.join("loop")).unwrap();
        copy_new(&src, &dst).unwrap();
        assert!(copy_new(&src, &dst).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn no_follow_even_for_noncanonical_paths_or_nested_cycles() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("demo");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("SKILL.md"), "# Demo").unwrap();
        symlink(&source, source.join("loop")).unwrap();
        assert!(direct(&source.join("loop/")).is_err());
        assert!(validate_copy(&source).is_err());
        assert!(crate::platform::config::compute_skill_hash(&source).is_ok());
        assert!(crate::platform::config::compute_skill_hash(&source.join("loop")).is_err());
    }

    #[test]
    fn shared_lifecycle_in_isolated_home() {
        // Runtime paths are cached for the lifetime of the process. Scope HOME to
        // a child test so parallel tests and the developer's files are untouched.
        let Ok(home) = std::env::var("MODUS_SKILL_TEST_HOME") else {
            let temp = tempfile::tempdir().unwrap();
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .arg("shared_lifecycle_in_isolated_home")
                .env("HOME", temp.path())
                .env("MODUS_SKILL_TEST_HOME", temp.path())
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{} {}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            );
            return;
        };
        let root = env::generic_skills_dir();
        assert!(root.starts_with(&home) && env::data_dir().starts_with(&home));
        let registry = ToolRegistry::from_adapters_for_tests(vec![]);
        let text = "---\nname: demo\ndescription: test\n---\n# Demo";
        let save_to = |root| {
            save(
                &registry,
                "generic".into(),
                root,
                "demo".into(),
                text.into(),
            )
        };
        assert!(save_to(root.join("elsewhere")).is_err());
        let path = save_to(root.clone()).unwrap();
        assert!(save_to(root).is_err());
        let add = |name: &str, folder| add_entry(&registry, path.clone(), name.into(), folder);
        assert!(add("../other", false).is_err());
        assert!(add("nested/SKILL.md", false).is_err());
        add("refs", true).unwrap();
        add("refs/guide.md", false).unwrap();
        assert!(add("refs/guide.md", false).is_err());
        let change = |relative, action| change_entry(&registry, &path, relative, action);
        use EntryAction::{Rename, Trash};
        assert!(change("refs", Trash { folder: false }).is_err());
        assert!(change("refs/guide.md", Trash { folder: true }).is_err());
        for protected in ["SKILL.md", "skill.md", "../demo", "", "refs/..", "/tmp"] {
            assert!(change(protected, Trash { folder: false }).is_err());
            assert!(change(protected, Rename("other".into())).is_err());
        }
        for name in ["SKILL.md", "../outside", "a/b", ".hidden"] {
            assert!(change("refs/guide.md", Rename(name.into())).is_err());
        }
        let write = |relative, text| add_file(&registry, &path, relative, text);
        write("new/deep/a.md", "whole").unwrap();
        assert_eq!(fs::read_to_string(path.join("new/deep/a.md")).unwrap(), "whole");
        assert_eq!(fs::read_dir(path.join("new/deep")).unwrap().count(), 1);
        assert!(write("new/deep/a.md", "again").is_err() && write("../x.md", "").is_err());
        fs::remove_dir_all(path.join("new")).unwrap();
        add("refs/other", false).unwrap();
        assert!(change("refs/guide.md", Rename("other".into())).is_err());
        change("refs/guide.md", Rename("guide2.md".into())).unwrap();
        change("refs/guide2.md", Rename("guide.md".into())).unwrap();
        change("refs", Rename("notes".into())).unwrap();
        change("notes", Rename("refs".into())).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(path.join("refs"), path.join("alias")).unwrap();
            assert!(change("alias/guide.md", Trash { folder: false }).is_err());
            assert!(change("alias", Trash { folder: true }).is_err());
            fs::remove_file(path.join("alias")).unwrap();
        }
        let trashed = Path::new(&home).join("trashed");
        let trash = |path: &Path| move_exclusive(path, &trashed);
        let remove = |expected, trash: SkillTrash| {
            shared_change(
                &registry,
                "demo".into(),
                path.clone(),
                true,
                expected,
                trash,
            )
        };
        let (_, revision) = remove(None, &trash).unwrap();
        fs::write(path.join("refs/guide.md"), "saved").unwrap();
        assert!(remove(Some(revision), &trash).is_err());
        let (_, fresh) = remove(None, &trash).unwrap();
        let unavailable = |_: &Path| Err("trash_unavailable".to_string());
        assert!(remove(Some(fresh.clone()), &unavailable).is_err());
        assert!(path.join("SKILL.md").exists());
        remove(Some(fresh), &trash).unwrap();
        assert!(!path.exists());
        move_exclusive(&trashed, &path).unwrap();
        assert_eq!(fs::read_to_string(path.join("SKILL.md")).unwrap(), text);
        assert_eq!(
            fs::read_to_string(path.join("refs/guide.md")).unwrap(),
            "saved"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "uses the macOS Trash and immediately restores the fixture"]
    fn macos_trash_roundtrip() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(temp.path().file_name().unwrap());
        fs::create_dir(&path).unwrap();
        fs::write(path.join("test.md"), "test").unwrap();
        let moved = trash_entry(&path).unwrap().unwrap();
        assert!(!path.exists());
        move_exclusive(&moved, &path).unwrap();
        assert_eq!(fs::read_to_string(path.join("test.md")).unwrap(), "test");
    }
}
