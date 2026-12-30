// Purpose: Make `modus` available in the terminal, and tell agents about it with a Skill.
// The command is a link to this app, so it is always the installed version. No shell file is changed.

use crate::adapters::ToolRegistry;
use crate::domains::skills::{self, creation, repositories::{trash_skill_path, SkillTrash}};
use crate::platform::{env, lock, programs};
use serde::Serialize;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

const SKILL: &str = include_str!("../cli/skill.md");

#[derive(Debug, Serialize)]
pub struct CommandLine {
    /// Not from a disk image, a folder macOS made up, or a development build.
    available: bool,
    name: &'static str,
    /// The link that opens this app.
    path: Option<PathBuf>,
    /// Whether the terminal finds it by its name.
    found: bool,
    /// The Skill that comes with it is in the shared folder.
    skill: bool,
}

/// What the user types. Each edition has its own, because their settings differ.
pub(crate) fn name() -> &'static str {
    if env::runtime_shape() == env::RuntimeShape::PreRelease { "modus-preview" } else { "modus" }
}

/// Where the program of this edition is inside its app.
fn inside() -> PathBuf {
    Path::new(&format!("{}.app", env::runtime_shape().macos_name())).join("Contents/MacOS/Modus")
}

fn program() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.canonicalize().ok()?;
    let passing = program.starts_with("/Volumes") || program.components().any(|part| part.as_os_str() == "AppTranslocation");
    (program.ends_with(inside()) && !passing).then_some(program)
}

/// Homebrew's folder first, because terminals know it. Its owner is the user.
fn folders() -> [PathBuf; 2] {
    ["/opt/homebrew/bin".into(), env::home_dir().join(".local/bin")]
}

/// A link to this edition of the app, wherever the app is or was.
fn is_ours(path: &Path, inside: &Path) -> bool {
    fs::read_link(path).is_ok_and(|to| to.ends_with(inside))
}

fn linked(folders: &[PathBuf], name: &str, inside: &Path) -> Option<PathBuf> {
    folders.iter().map(|folder| folder.join(name)).find(|path| is_ours(path, inside))
}

fn link(folders: &[PathBuf], name: &str, program: &Path, inside: &Path) -> Result<PathBuf, String> {
    if let Some(path) = linked(folders, name, inside) {
        if path.canonicalize().is_ok_and(|to| to == program) {
            return Ok(path);
        }
        // The app was moved since.
        fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    let mut problem = String::from("no_folder");
    for (at, folder) in folders.iter().enumerate() {
        // Only the last one is made, the others belong to another program.
        if at + 1 == folders.len() {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        } else if !folder.is_dir() {
            continue;
        }
        let path = folder.join(name);
        match symlink(program, &path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => return Err(format!("name_taken: {}", path.display())),
            Err(error) => problem = error.to_string(),
        }
    }
    Err(problem)
}

fn unlink(folders: &[PathBuf], name: &str, inside: &Path) -> Result<(), String> {
    while let Some(path) = linked(folders, name, inside) {
        fs::remove_file(path).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The Skill Modus put into the shared folder. Somebody else's with this name is left alone.
fn own_skill(name: &str) -> Option<PathBuf> {
    let folder = env::generic_skills_dir().join(name);
    let text = fs::read_to_string(folder.join("SKILL.md")).ok()?;
    text.contains(&format!("Run `{name} guide` before the first task.")).then_some(folder)
}

fn status() -> CommandLine {
    let (name, available) = (name(), program().is_some());
    let path = linked(&folders(), name, &inside()).filter(|path| path.exists());
    let found = path.is_some() && programs::find(name).is_some_and(|path| is_ours(&path, &inside()));
    CommandLine { available, name, found, path, skill: own_skill(name).is_some() }
}

#[tauri::command(async)]
pub fn get_command_line() -> CommandLine {
    status()
}

#[derive(Debug, Serialize)]
pub struct Installed {
    state: CommandLine,
    /// Names of agents that do not get the Skill, for example because they have another one with the name.
    not_linked: Vec<String>,
}

/// Adds the command and the Skill, or whichever of them is missing.
#[tauri::command(async)]
pub fn install_command_line(registry: State<'_, Mutex<ToolRegistry>>) -> Result<Installed, String> {
    let (name, inside) = (name(), inside());
    let program = program().ok_or("not_installed")?;
    // Another program with the name may come first, or lose its place to this one.
    // This can wait for the shell, so nobody else should have to wait for it.
    if let Some(other) = programs::find(name).filter(|path| !is_ours(path, &inside)) {
        return Err(format!("name_taken: {}", other.display()));
    }
    let not_linked = {
        let _turn = lock::files()?;
        let had = linked(&folders(), name, &inside).is_some();
        link(&folders(), name, &program, &inside)?;
        let added = add_skill(&registry.lock().unwrap(), name, &program);
        if added.is_err() && !had {
            // Not half of it.
            let _ = unlink(&folders(), name, &inside);
        }
        added?
    };
    Ok(Installed { state: status(), not_linked })
}

/// Takes both away again. The Skill goes to the Trash.
#[tauri::command(async)]
pub fn uninstall_command_line(registry: State<'_, Mutex<ToolRegistry>>) -> Result<CommandLine, String> {
    {
        let _turn = lock::files()?;
        remove_skill(&registry.lock().unwrap(), name(), &trash_skill_path)?;
        unlink(&folders(), name(), &inside())?;
    }
    Ok(status())
}

fn skill_text(name: &str, program: &Path) -> String {
    SKILL.replace("{name}", name).replace("{program}", &program.to_string_lossy())
}

fn leads_to(path: &Path, folder: &Path) -> bool {
    path.canonicalize().is_ok_and(|path| folder.canonicalize().is_ok_and(|folder| path == folder))
}

/// Adds the Skill to the shared folder and links the enabled agents that do not read it.
fn add_skill(registry: &ToolRegistry, name: &str, program: &Path) -> Result<Vec<String>, String> {
    let folder = match own_skill(name) {
        Some(folder) => folder,
        None => creation::save(registry, "generic".into(), env::generic_skills_dir(), name.into(), skill_text(name, program))?,
    };
    let (places, readers) = creation::places(registry, name);
    let mut agents: Vec<String> = places
        .into_iter()
        .filter(|place| place.id != "generic" && !readers.contains(&place.id))
        .filter(|place| !place.existing.iter().any(|path| leads_to(path, &folder)))
        .map(|place| place.id)
        .collect();
    agents.dedup();
    agents.retain(|id| skills::link_shared_skill_to_tool_domain(registry, name.into(), id.clone(), false).is_err());
    let tools = registry.detect_all();
    let shown = |id: String| tools.iter().find(|tool| tool.id == id).map_or(id.clone(), |tool| tool.name.clone());
    Ok(agents.into_iter().map(shown).collect())
}

fn remove_skill(registry: &ToolRegistry, name: &str, trash: SkillTrash) -> Result<(), String> {
    let Some(folder) = own_skill(name) else { return Ok(()) };
    // Links first, so that none is left broken.
    for place in creation::places(registry, name).0 {
        for path in place.existing.iter().filter(|path| path.is_symlink() && **path != folder && leads_to(path, &folder)) {
            let path = path.to_string_lossy().into_owned();
            skills::uninstall_skill_v2_domain(registry, name.into(), place.id.clone(), Some(path), false)?;
        }
    }
    let change = |revision| creation::shared_change(registry, name.into(), folder.clone(), true, revision, trash);
    let (_, revision) = change(None)?;
    change(Some(revision)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_follows_the_app_and_never_replaces_another_program() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let inside = Path::new("Modus.app/Contents/MacOS/Modus");
        let app = |place: &str| {
            let program = root.join(place).join(inside);
            fs::create_dir_all(program.parent().unwrap()).unwrap();
            fs::write(&program, "").unwrap();
            program
        };
        let folders = [root.join("brew"), root.join("own/bin")];
        let (old, new) = (app("old"), app("new"));

        // Without Homebrew, the user's own folder is made.
        let path = link(&folders, "modus", &old, inside).unwrap();
        assert_eq!(path, folders[1].join("modus"));
        assert_eq!(link(&folders, "modus", &old, inside).unwrap(), path);
        fs::remove_dir_all(root.join("old")).unwrap();
        assert_eq!(link(&folders, "modus", &new, inside).unwrap().canonicalize().unwrap(), new);
        unlink(&folders, "modus", inside).unwrap();
        assert!(path.symlink_metadata().is_err());
        assert!(new.exists());

        fs::create_dir_all(&folders[0]).unwrap();
        fs::write(folders[0].join("modus"), "another program").unwrap();
        assert!(link(&folders, "modus", &new, inside).unwrap_err().starts_with("name_taken"));
        unlink(&folders, "modus", inside).unwrap();
        assert_eq!(fs::read_to_string(folders[0].join("modus")).unwrap(), "another program");
        // The link of the other edition is another program as well.
        assert!(!is_ours(&folders[0].join("modus"), inside));
    }

    #[test]
    fn the_skill_is_one_every_agent_accepts() {
        for name in ["modus", "modus-preview"] {
            let text = skill_text(name, Path::new("/Applications/Modus.app/Contents/MacOS/Modus"));
            creation::check_new(name, &text).unwrap();
            assert!(!text.contains('{'), "{text}");
        }
    }

    #[test]
    fn the_skill_comes_and_goes_with_its_links() {
        // Paths are cached for the whole process, so this runs in one of its own.
        let Ok(home) = std::env::var("MODUS_COMMAND_TEST_HOME") else {
            let temp = tempfile::tempdir().unwrap();
            let home = temp.path().canonicalize().unwrap();
            fs::create_dir_all(home.join(".local/bin")).unwrap();
            fs::create_dir_all(home.join(".claude")).unwrap();
            let claude = home.join(".local/bin/claude");
            fs::write(&claude, "#!/bin/sh\n").unwrap();
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["the_skill_comes_and_goes_with_its_links", "--nocapture"])
                .env("HOME", &home)
                .env("PATH", format!("{}:/usr/bin:/bin", home.join(".local/bin").display()))
                .env("MODUS_RUNTIME", "preview")
                .env("MODUS_COMMAND_TEST_HOME", &home)
                .output()
                .unwrap();
            assert!(result.status.success(), "{} {}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
            return;
        };
        let home = Path::new(&home);
        let shared = env::generic_skills_dir().join("modus");
        assert!(shared.starts_with(home));
        let registry = ToolRegistry::new();
        let program = Path::new("/Applications/Modus.app/Contents/MacOS/Modus");
        let trashed = home.join("trashed");
        let trash = |path: &Path| fs::rename(path, &trashed).map_err(|error| error.to_string());
        let link = home.join(".claude/skills/modus");

        assert_eq!(add_skill(&registry, "modus", program).unwrap(), Vec::<String>::new());
        assert!(own_skill("modus").is_some() && leads_to(&link, &shared));
        // Again, after one link went missing.
        fs::remove_file(&link).unwrap();
        assert!(add_skill(&registry, "modus", program).unwrap().is_empty() && leads_to(&link, &shared));
        remove_skill(&registry, "modus", &trash).unwrap();
        assert!(link.symlink_metadata().is_err() && !shared.exists() && trashed.join("SKILL.md").exists());
        remove_skill(&registry, "modus", &trash).unwrap();

        // A Skill of somebody else is neither replaced nor removed.
        creation::save(&registry, "generic".into(), env::generic_skills_dir(), "modus".into(), "---\nname: modus\ndescription: Other\n---\nHi".into()).unwrap();
        assert_eq!(add_skill(&registry, "modus", program).unwrap_err(), "skill_exists");
        remove_skill(&registry, "modus", &trash).unwrap();
        assert!(shared.exists() && own_skill("modus").is_none());
    }
}
