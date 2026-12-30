// Purpose: An open app from before the command line only stops what would be done, not the preview.
// In a file of its own, because the app is looked for on the whole Mac and would stop the other tests.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

fn note(home: &Path, more: &[&str]) -> (i32, serde_json::Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_Modus"))
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env("MODUS_RUNTIME", "preview")
        .args(["cli", "skill", "note", "common", "mine", "--json"])
        .args(more)
        .output()
        .unwrap();
    let text = if output.stdout.is_empty() { output.stderr } else { output.stdout };
    (output.status.code().unwrap(), serde_json::from_slice(&text).unwrap())
}

#[test]
fn an_older_app_stops_the_change_but_not_the_preview() {
    let folder = tempfile::tempdir().unwrap();
    let home = folder.path();
    let skill = home.join(".agents/skills/common");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: common\ndescription: Test\n---\nText\n").unwrap();
    // Whatever is open on this Mac has nothing to do with this folder.
    let known = home.join("Library/Caches/com.leon4z.modus.open");
    fs::create_dir_all(&known).unwrap();
    let open = Command::new("/bin/ps").args(["-xo", "pid="]).output().unwrap();
    for id in String::from_utf8_lossy(&open.stdout).split_whitespace() {
        fs::write(known.join(id), "").unwrap();
    }
    let program = home.join("Modus.app/Contents/MacOS/Modus");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    symlink("/bin/sleep", &program).unwrap();
    let mut app = Command::new(&program).arg("60").spawn().unwrap();

    let (exit, preview) = note(home, &[]);
    let code = preview["confirm"].as_str().unwrap_or_default().to_string();
    let refused = note(home, &["--confirm", &code]);
    app.kill().unwrap();
    app.wait().unwrap();
    assert_eq!(exit, 3, "{preview}");
    assert!(preview["first"].as_str().unwrap().contains("Quit Modus first"), "{preview}");
    assert_eq!((refused.0, refused.1["code"].as_str()), (1, Some("older_app_open")), "{}", refused.1);
    let (exit, done) = note(home, &["--confirm", &code]);
    assert_eq!(exit, 0, "{done}");
}
