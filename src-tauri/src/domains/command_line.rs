// Purpose: Make `modus` available in the terminal, and tell agents about it with a Skill.
// The command is a link to this app, so it is always the installed version. No shell file is changed.

use crate::adapters::ToolRegistry;
use crate::domains::skills::{self, creation};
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
    /// A Skill with the name of the command is there.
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

fn status(registry: &Mutex<ToolRegistry>) -> CommandLine {
    let (name, available) = (name(), program().is_some());
    let path = linked(&folders(), name, &inside()).filter(|path| path.exists());
    let found = path.is_some() && programs::find(name).is_some_and(|path| is_ours(&path, &inside()));
    let has = |path: &PathBuf| path.file_name().is_some_and(|own| own == name);
    CommandLine { available, name, found, path, skill: creation::existing(&registry.lock().unwrap()).iter().any(has) }
}

#[tauri::command(async)]
pub fn get_command_line(registry: State<'_, Mutex<ToolRegistry>>) -> CommandLine {
    status(&registry)
}

#[tauri::command(async)]
pub fn set_command_line(registry: State<'_, Mutex<ToolRegistry>>, enabled: bool) -> Result<CommandLine, String> {
    if enabled {
        let program = program().ok_or("not_installed")?;
        // Another program with the name may come first, or lose its place to this one.
        // This can wait for the shell, so nobody else should have to wait for it.
        if let Some(other) = programs::find(name()).filter(|path| !is_ours(path, &inside())) {
            return Err(format!("name_taken: {}", other.display()));
        }
        let _turn = lock::files()?;
        link(&folders(), name(), &program, &inside())?;
    } else {
        let _turn = lock::files()?;
        unlink(&folders(), name(), &inside())?;
    }
    Ok(status(&registry))
}

fn skill_text(name: &str, program: &Path) -> String {
    SKILL.replace("{name}", name).replace("{program}", &program.to_string_lossy())
}

/// Adds the Skill to the shared folder and links the enabled agents that do not read it.
/// Returns the names of agents it could not be linked to.
#[tauri::command(async)]
pub fn add_command_line_skill(registry: State<'_, Mutex<ToolRegistry>>) -> Result<Vec<String>, String> {
    let _turn = lock::files()?;
    let program = program().ok_or("not_installed")?;
    let registry = registry.lock().unwrap();
    let name = name();
    creation::save(&registry, "generic".into(), env::generic_skills_dir(), name.into(), skill_text(name, &program))?;
    let (places, readers) = creation::places(&registry, name);
    let mut agents: Vec<String> = places.into_iter().map(|place| place.id).filter(|id| id != "generic" && !readers.contains(id)).collect();
    agents.dedup();
    agents.retain(|id| skills::link_shared_skill_to_tool_domain(&registry, name.into(), id.clone(), false).is_err());
    let tools = registry.detect_all();
    let shown = |id: String| tools.iter().find(|tool| tool.id == id).map_or(id.clone(), |tool| tool.name.clone());
    Ok(agents.into_iter().map(shown).collect())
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
}
