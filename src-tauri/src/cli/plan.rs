// Purpose: Show every change before it happens, and make sure that what was shown is what gets done.
// A plan is made from fresh files each time. Its code covers all that would be written, also what is
// not shown, so the second run does exactly what the first one showed or nothing at all.

use super::reply::{self, Failure, Reply};
use crate::platform::{config_writeback::create_private, env, lock, outside, running};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

/// Collects everything a change depends on.
#[derive(Clone)]
pub(super) struct Seal(Sha256);

impl Seal {
    fn new() -> Self {
        Self(Sha256::new())
    }

    pub fn add(&mut self, part: impl AsRef<[u8]>) {
        let part = part.as_ref();
        self.0.update((part.len() as u64).to_le_bytes());
        self.0.update(part);
    }

    /// What is at a path: the text of a file, everything in a folder, or where a link leads.
    pub fn add_path(&mut self, path: &Path) -> Result<(), Failure> {
        self.add(path.as_os_str().as_encoded_bytes());
        let Ok(meta) = path.symlink_metadata() else {
            self.add("missing");
            return Ok(());
        };
        let failed = |_| Failure::from("unreadable");
        if meta.is_symlink() {
            self.add("link");
            self.add(fs::read_link(path).map_err(failed)?.as_os_str().as_encoded_bytes());
        } else if meta.is_dir() {
            self.add("folder");
            let entries = fs::read_dir(path).map_err(failed)?;
            let mut inside = entries.map(|entry| entry.map(|entry| entry.path())).collect::<Result<Vec<_>, _>>().map_err(failed)?;
            inside.sort();
            self.add((inside.len() as u64).to_le_bytes());
            for path in inside {
                self.add_path(&path)?;
            }
        } else if meta.is_file() {
            use std::os::unix::fs::PermissionsExt;
            self.add("file");
            self.add([u8::from(meta.permissions().mode() & 0o111 != 0)]);
            let mut digest = Sha256::new();
            let mut file = fs::File::open(path).map_err(failed)?;
            std::io::copy(&mut file, &mut digest).map_err(failed)?;
            self.add(digest.finalize());
        } else {
            return Err("unsafe_path".into());
        }
        Ok(())
    }
}

/// A note about what was done, such as where the backup is.
type Done = Result<Option<String>, String>;

pub(super) struct Step<'a> {
    /// `create`, `change`, `rename`, `delete`, `link`, `setting` or `run`.
    action: &'static str,
    /// A path, the name of a setting, or the command.
    target: String,
    agents: Vec<String>,
    /// The difference or the text, without secrets.
    detail: String,
    run: Box<dyn FnOnce() -> Done + 'a>,
}

pub(super) struct Plan<'a> {
    title: String,
    steps: Vec<Step<'a>>,
    notes: Vec<String>,
    pub seal: Seal,
    /// More for programs that read the preview.
    pub data: Value,
}

impl<'a> Plan<'a> {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), steps: vec![], notes: vec![], seal: Seal::new(), data: Value::Null }
    }

    pub fn note(&mut self, note: impl Into<String>) {
        let note = reply::hint(&note.into());
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    pub fn step(
        &mut self,
        action: &'static str,
        target: impl Into<String>,
        agents: &[String],
        detail: impl Into<String>,
        run: impl FnOnce() -> Done + 'a,
    ) {
        self.steps.push(Step {
            action,
            target: target.into(),
            agents: agents.to_vec(),
            detail: detail.into(),
            run: Box::new(run),
        });
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    fn code(&self, key: &[u8]) -> String {
        let mut seal = self.seal.clone();
        seal.add(&self.title);
        for step in &self.steps {
            // A link on the way can lead to another file with the same text by then.
            if let Some(real) = really(Path::new(&step.target)) {
                seal.add(real.as_os_str().as_encoded_bytes());
            }
            for part in [step.action, &step.target, &step.agents.join("\n"), &step.detail] {
                seal.add(part);
            }
        }
        for note in &self.notes {
            seal.add(note);
        }
        let code = keyed(key, &seal.0.finalize());
        code[..6].iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn shown(&self) -> Vec<Value> {
        let step = |step: &Step| {
            let mut shown = json!({ "action": step.action, "target": step.target });
            if !step.agents.is_empty() {
                shown["agents"] = json!(step.agents);
            }
            if !step.detail.is_empty() {
                shown["detail"] = json!(step.detail);
            }
            shown
        };
        self.steps.iter().map(step).collect()
    }

    fn text(&self) -> String {
        let mut lines = vec![self.title.clone(), String::new()];
        let mut above = "";
        for step in &self.steps {
            let agents = if step.agents.is_empty() { String::new() } else { format!("  ({})", step.agents.join(", ")) };
            lines.push(format!("  {:<8}{}{agents}", step.action, step.target));
            if step.detail == above && step.detail.lines().count() > 2 {
                lines.push("          the same as above".into());
                continue;
            }
            above = &step.detail;
            lines.extend(step.detail.lines().map(|line| format!("          {line}").trim_end().to_string()));
        }
        if !self.notes.is_empty() {
            lines.push(String::new());
            lines.extend(self.notes.iter().map(|note| format!("Note: {note}")));
        }
        lines.join("\n")
    }

    /// Each step on its own, so one that fails does not undo the others.
    fn carry_out(self) -> Reply {
        let (mut results, mut lines) = (Vec::new(), Vec::new());
        let (mut done, mut stale) = (0, 0);
        let all = self.steps.len();
        for step in self.steps {
            let agents = step.agents.join(", ");
            let place = if agents.is_empty() { step.target.clone() } else { format!("{}  ({agents})", step.target) };
            let mut result = json!({ "action": step.action, "target": step.target, "agents": step.agents });
            match (step.run)() {
                Ok(note) => {
                    done += 1;
                    result["ok"] = json!(true);
                    lines.push(format!("  done    {:<8}{place}", step.action));
                    if let Some(note) = note {
                        lines.extend(note.lines().map(|line| format!("          {line}")));
                        result["note"] = json!(note);
                    }
                }
                Err(error) => {
                    let code = reply::code_of(&error);
                    stale += usize::from(reply::is_stale(code));
                    let message = reply::hint(&reply::explain(&error));
                    lines.push(format!("  failed  {:<8}{place}\n          {message}", step.action));
                    result["ok"] = json!(false);
                    result["code"] = json!(code);
                    result["message"] = json!(message);
                }
            }
            results.push(result);
        }
        let (status, exit) = match done {
            _ if done == all => ("done", 0),
            0 if stale == all => ("failed", reply::CHANGED_SINCE),
            0 => ("failed", reply::FAILED),
            _ => ("partial", reply::PARTIAL),
        };
        Reply {
            json: json!({ "status": status, "title": self.title, "results": results, "notes": self.notes }),
            text: format!("{}\n\n{}", self.title, lines.join("\n")),
            exit,
        }
    }
}

/// Where a path leads, or the nearest folder of one that is not there yet.
fn really(path: &Path) -> Option<PathBuf> {
    path.is_absolute().then(|| path.ancestors().find_map(|part| part.canonicalize().ok()))?
}

/// HMAC-SHA256, so a code says nothing about a key it covers.
fn keyed(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    block[..key.len().min(64)].copy_from_slice(&key[..key.len().min(64)]);
    let pad = |byte: u8| block.map(|own| own ^ byte);
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(message).finalize();
    Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize().into()
}

/// Random, made once on this Mac, readable by this user only.
fn local_key() -> Result<Vec<u8>, Failure> {
    let path = env::data_dir().join("confirm-key");
    if !path.exists() {
        let mut bytes = [0u8; 32];
        let mut source = fs::File::open("/dev/urandom").map_err(|_| Failure::from("unreadable"))?;
        source.read_exact(&mut bytes).map_err(|_| Failure::from("unreadable"))?;
        let text: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        // Another command may have made it in the same moment. Then that one counts.
        let made = create_private(&path, &text);
        if made.is_err() && !path.exists() {
            return Err("unreadable".into());
        }
    }
    let key = fs::read(&path).map_err(|_| Failure::from("unreadable"))?;
    if key.len() < 64 {
        return Err("unreadable".into());
    }
    Ok(key)
}

/// How this run may go ahead.
pub(super) struct Consent {
    pub code: Option<String>,
    /// Someone is there to read the preview and answer.
    pub asks: bool,
}

impl Consent {
    pub fn new(code: Option<String>, json: bool) -> Self {
        let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
        Self { code, asks: terminal && !json }
    }
}

/// `locks` is off for changes that download or run other programs, which take long and lock what they need.
pub(super) fn propose<'a>(
    consent: &Consent,
    locks: bool,
    build: impl Fn() -> Result<Plan<'a>, Failure>,
) -> Result<Reply, Failure> {
    let key = local_key()?;
    let mut code = consent.code.clone();
    if code.is_none() {
        let plan = build()?;
        if plan.is_empty() {
            return Ok(nothing(plan));
        }
        let fresh = plan.code(&key);
        if !consent.asks {
            return Ok(preview(&plan, &fresh, in_the_way()));
        }
        println!("{}\n", plan.text());
        if let Some(first) = in_the_way() {
            println!("{first}\n");
        }
        print!("Go ahead? [y/N] ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().read_line(&mut answer);
        if !matches!(answer.trim(), "y" | "Y" | "yes") {
            return Ok(Reply::new(json!({ "status": "cancelled" }), "Nothing was changed."));
        }
        code = Some(fresh);
    }
    if let Some(first) = in_the_way() {
        return Err(Failure { code: "older_app_open".into(), message: format!("{first} Then run the same command again. Nothing was done."), exit: reply::FAILED });
    }
    let _turn = locks.then(lock::files).transpose()?;
    // It could be planned a moment ago, so a problem now is something that changed as well.
    let plan = build().map_err(|failure| match failure.exit {
        reply::FAILED => Failure { exit: reply::CHANGED_SINCE, ..failure },
        _ => failure,
    })?;
    // Also when nothing is left to do, because that is not what was agreed to.
    if Some(plan.code(&key)) != code.map(|code| code.trim().to_lowercase()) {
        return Err("changed_since_preview".into());
    }
    outside::mark();
    let reply = plan.carry_out();
    outside::mark();
    Ok(reply)
}

/// Only what is done has to wait for this. Looking at a preview does not. It is no note of the plan,
/// because the code has to stay the same once the app is closed.
fn in_the_way() -> Option<String> {
    let names = running::older_apps().join(" and ");
    (!names.is_empty()).then(|| format!("An older version of {names} is open and could overwrite this change. Quit {names} first."))
}

fn nothing(plan: Plan) -> Reply {
    let mut text = format!("{}\n\nNothing to change.", plan.title);
    for note in &plan.notes {
        text.push_str(&format!("\nNote: {note}"));
    }
    Reply::new(json!({ "status": "unchanged", "title": plan.title, "notes": plan.notes }), text)
}

fn preview(plan: &Plan, code: &str, first: Option<String>) -> Reply {
    let mut json = json!({
        "status": "preview", "title": plan.title, "changes": plan.shown(), "notes": plan.notes, "confirm": code,
    });
    if !plan.data.is_null() {
        json["data"] = plan.data.clone();
    }
    let mut text = format!("{}\n\nNothing has been changed yet. To do this, run the same command with --confirm {code}", plan.text());
    if let Some(first) = first {
        text.push_str(&format!("\n{first}"));
        json["first"] = json!(first);
    }
    Reply {
        json,
        text,
        exit: reply::NEEDS_CONFIRMATION,
    }
}

/// The lines that differ, with a little around them.
pub(super) fn difference(before: &str, after: &str) -> String {
    const MOST: usize = 200;
    let diff = similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(500))
        .diff_lines(before, after)
        .unified_diff()
        .context_radius(2)
        .to_string();
    let lines: Vec<&str> = diff.lines().filter(|line| !line.starts_with("\\ No newline")).collect();
    let mut text = lines[..lines.len().min(MOST)].join("\n");
    if lines.len() > MOST {
        text.push_str(&format!("\n… {} more lines", lines.len() - MOST));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn the_code_follows_the_standard() {
        // RFC 4231, test case 2.
        let mac = keyed(b"Jefe", b"what do ya want for nothing?");
        let hex: String = mac.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hex, "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }

    #[test]
    fn the_code_covers_what_is_not_shown() {
        let plan = |secret: &str, target: &str| {
            let mut plan = Plan::new("Add");
            plan.seal.add(secret);
            plan.step("create", target, &[], "TOKEN=•••", || Ok(None));
            plan.code(&[1; 64])
        };
        assert_eq!(plan("a", "/x"), plan("a", "/x"));
        assert_ne!(plan("a", "/x"), plan("b", "/x"));
        assert_ne!(plan("a", "/x"), plan("a", "/y"));
    }

    #[test]
    fn a_folder_is_covered_with_everything_in_it() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("skill");
        fs::create_dir_all(root.join("a")).unwrap();
        fs::write(root.join("a/run.sh"), "x").unwrap();
        let sealed = || {
            let mut seal = Seal::new();
            seal.add_path(&root).unwrap();
            seal.0.finalize()
        };
        let mut seen = vec![sealed()];
        let mut differs = |what: &str| {
            let now = sealed();
            assert!(!seen.contains(&now), "{what}");
            seen.push(now);
        };
        fs::set_permissions(root.join("a/run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
        differs("mode");
        symlink("/etc/hosts", root.join("link")).unwrap();
        differs("link");
        fs::remove_file(root.join("link")).unwrap();
        symlink("/etc/passwd", root.join("link")).unwrap();
        differs("where the link leads");
        fs::create_dir(root.join("empty")).unwrap();
        differs("folder");
    }

    #[test]
    fn steps_stand_on_their_own() {
        let ran = RefCell::new(Vec::new());
        let run = |results: &[Result<(), &str>]| {
            let mut plan = Plan::new("Several");
            for (at, result) in results.iter().enumerate() {
                let (ran, result) = (&ran, result.map(|()| None).map_err(String::from));
                plan.step("change", at.to_string(), &[], "", move || {
                    ran.borrow_mut().push(at);
                    result
                });
            }
            let reply = plan.carry_out();
            (reply.exit, reply.json["status"].as_str().unwrap().to_string())
        };
        assert_eq!(run(&[Ok(()), Ok(())]), (0, "done".into()));
        assert_eq!(run(&[Err("configuration_changed"), Ok(())]), (reply::PARTIAL, "partial".into()));
        assert_eq!(run(&[Err("configuration_changed")]), (reply::CHANGED_SINCE, "failed".into()));
        assert_eq!(run(&[Err("configuration_changed"), Err("read_only")]), (reply::FAILED, "failed".into()));
        assert_eq!(ran.borrow().len(), 7);
    }
}
