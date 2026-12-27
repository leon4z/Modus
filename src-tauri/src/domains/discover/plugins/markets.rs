//! The plugin lists the makers of the agents publish, all brought into one form.
use super::agents::{run, Agent, LONGEST_QUESTION};
use super::{blocking, json, plain, source, text};
use crate::domains::discover::{fetch, link};
use futures_util::{stream, StreamExt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const CLAUDE: &str = "claude-plugins-official";
pub const CLAUDE_REPO: &str = "anthropics/claude-plugins-official";
/// The name depends on whether Codex is signed in.
const CODEX: [&str; 2] = ["openai-curated", "openai-api-curated"];
const CODEX_REPO: &str = "openai/plugins";
const LARGEST_MANIFEST: u64 = 256 * 1024;
const COPILOT: &str = "awesome-copilot";
/// How long a downloaded list is used before Modus asks again.
const FRESH: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Claude,
    Codex,
    ZCode,
    Kiro,
    Antigravity,
    AntigravityPartners,
    MiniMax,
    Copilot,
}

pub struct Market {
    /// What follows the `@` in the id of a plugin. Kiro has none.
    pub name: String,
    /// Where plugins that come with the list are. Missing when only the list was downloaded.
    pub root: Option<PathBuf>,
    pub rows: Vec<Value>,
}

impl Market {
    pub fn id(&self, row: &Value) -> String {
        let name = text(row, "name");
        match self.name.as_str() {
            "" => name.into(),
            market => format!("{name}@{market}"),
        }
    }

    pub fn row(&self, id: &str) -> Option<&Value> {
        self.rows.iter().find(|row| offered(row) && self.id(row) == id)
    }
}

/// Whether Modus can offer it. Claude Code asks the user before it runs a command that a list
/// names, and that question is not Modus's to answer.
pub fn offered(row: &Value) -> bool {
    plain(text(row, "name")) && source(row).0 != "command"
}

fn rows(list: &Value) -> Option<Vec<Value>> {
    list.get("plugins")?.as_array().cloned()
}

static KEPT: Mutex<Option<HashMap<String, (Instant, Value)>>> = Mutex::new(None);

pub fn kept(key: &str) -> Option<Value> {
    let (at, list) = KEPT.lock().unwrap().as_ref()?.get(key)?.clone();
    (at.elapsed() < FRESH).then_some(list)
}

pub fn keep(key: &str, list: &Value) {
    let mut kept = KEPT.lock().unwrap();
    kept.get_or_insert_with(HashMap::new).insert(key.into(), (Instant::now(), list.clone()));
}

/// A list from the network, kept for a while.
async fn download(url: &'static str) -> Result<Value, String> {
    if let Some(list) = kept(url) {
        return Ok(list);
    }
    let list = serde_json::from_slice(&fetch::plugin_list(url).await?).map_err(|_| "unreadable")?;
    keep(url, &list);
    Ok(list)
}

/// The address a plugin of the list is downloaded from as one file.
fn packaged(mut row: Value) -> Value {
    let from = |key: &str| row["source"].get(key).cloned().unwrap_or_default();
    row["source"] = json!({ "source": "zip", "url": from("url"), "sha256": from("sha256"), "path": from("path") });
    row
}

fn power(row: &Value) -> Value {
    json!({
        "name": text(row, "name"), "displayName": text(row, "displayName"), "description": text(row, "description"),
        "category": text(row, "category"), "author": text(row, "author"),
        "homepage": text(row, "repositoryUrl"),
        "source": {
            "source": "git-subdir", "url": text(row, "repositoryCloneUrl"),
            "ref": text(row, "repositoryBranch"), "path": text(row, "pathInRepo"),
        },
    })
}

fn copilot(mut row: Value) -> Value {
    // The list names folders of its own repository. The finished plugins are on this branch.
    if let Some(path) = row["source"].as_str().map(String::from) {
        row["source"] = json!({ "source": "tree", "repo": "github/awesome-copilot", "ref": "marketplace", "path": path });
    }
    row
}

pub async fn load(list: List) -> Result<Market, String> {
    let named = |name: &str, rows: Vec<Value>| Market { name: name.into(), root: None, rows };
    let of = |url: &'static str| async move { rows(&download(url).await?).ok_or("unreadable".to_string()) };
    let all = |rows: Vec<Value>, form: fn(Value) -> Value| rows.into_iter().map(form).collect();
    Ok(match list {
        List::Claude => claude_market().await?,
        List::Codex => match blocking(|| Ok(codex_market())).await? {
            Some(market) => market,
            None => named(CODEX[0], codex_rows().await?),
        },
        List::ZCode => {
            let rows = of("https://cdn-zcode.z.ai/zcode/official-plugin/marketplace.json").await?;
            named("zcode-plugins-official", all(rows, packaged))
        }
        List::Antigravity => {
            let rows = of("https://www.gstatic.com/antigravity/plugins/marketplace.json").await?;
            named("antigravity-plugins-official", all(rows, packaged))
        }
        List::AntigravityPartners => {
            let rows = of("https://www.gstatic.com/antigravity/plugins-partners/marketplace.json").await?;
            named("antigravity-plugins-partners", all(rows, packaged))
        }
        List::Copilot => {
            let rows = of("https://raw.githubusercontent.com/github/awesome-copilot/HEAD/.github/plugin/marketplace.json").await?;
            named(COPILOT, all(rows, copilot))
        }
        List::Kiro => {
            let list = download("https://prod.download.desktop.kiro.dev/powers/default_registry.json").await?;
            let powers = list.get("powers").and_then(Value::as_array).ok_or("unreadable")?;
            named("", powers.iter().map(power).collect())
        }
        List::MiniMax => blocking(minimax_market).await?,
    })
}

async fn claude_market() -> Result<Market, String> {
    let root = Agent::Claude.dir()?.path.join("plugins/marketplaces").join(CLAUDE);
    let own = json(&root.join(".claude-plugin/marketplace.json")).and_then(|list| rows(&list));
    let (root, rows) = match own {
        Some(rows) => (Some(root), rows),
        // Claude Code has not fetched it yet.
        None => {
            let list = download("https://raw.githubusercontent.com/anthropics/claude-plugins-official/HEAD/.claude-plugin/marketplace.json").await?;
            (None, rows(&list).ok_or("unreadable")?)
        }
    };
    Ok(Market { name: CLAUDE.into(), root, rows })
}

/// The list Codex keeps on this Mac and installs from. Newer versions have none.
fn codex_market() -> Option<Market> {
    let program = Agent::Codex.program()?;
    let args = ["plugin", "marketplace", "list", "--json"].map(String::from);
    let answer = run(&program, &args, Some(&Agent::Codex.dir().ok()?), LONGEST_QUESTION).ok()?;
    let answer: Value = serde_json::from_str(&answer.stdout).ok()?;
    answer.get("marketplaces")?.as_array()?.iter().find_map(|market| {
        let name = CODEX
            .into_iter()
            .find(|name| *name == text(market, "name"))?;
        let root = PathBuf::from(text(market, "root"));
        // One folder holds a list for each way to sign in.
        let list = ["marketplace.json", "api_marketplace.json"]
            .iter()
            .filter_map(|file| json(&root.join(".agents/plugins").join(file)))
            .find(|list| text(list, "name") == name)?;
        Some(Market {
            name: name.into(),
            rows: rows(&list)?,
            root: Some(root),
        })
    })
}

/// Codex now installs into the ChatGPT account, from a directory with thousands of entries by
/// anybody. This is the short list OpenAI publishes. It is for reading, see `arguments`.
async fn codex_rows() -> Result<Vec<Value>, String> {
    const KEY: &str = "codex";
    if let Some(Value::Array(rows)) = kept(KEY) {
        return Ok(rows);
    }
    let list = download("https://raw.githubusercontent.com/openai/plugins/HEAD/.agents/plugins/marketplace.json").await?;
    let mut link = link::parse(CODEX_REPO).ok_or("unknown_source")?;
    link.rest = vec!["HEAD".into()];
    let link = &link;
    let described = rows(&list).ok_or("unreadable")?.into_iter().map(|mut row| async move {
        if source(&row).0 == "local" {
            let path = text(&row["source"], "path").trim_matches(['.', '/']).to_string();
            // The texts are in the plugin. One without them still has its name.
            let file = fetch::file(link, &format!("{path}/.codex-plugin/plugin.json"), LARGEST_MANIFEST).await;
            row["manifest"] = file.ok().and_then(|file| serde_json::from_slice(&file).ok()).unwrap_or_default();
            row["source"] = json!({ "source": "tree", "repo": CODEX_REPO, "ref": "main", "path": path });
        }
        row
    });
    let rows: Vec<Value> = stream::iter(described).buffered(16).collect().await;
    if rows.iter().any(|row| row.get("manifest").is_some_and(Value::is_object)) {
        keep(KEY, &Value::Array(rows.clone()));
    }
    Ok(rows)
}

/// MiniMax Code tells its command what there is, and nobody else.
fn minimax_market() -> Result<Market, String> {
    let agent = Agent::MiniMax;
    let program = agent.program().ok_or("no_program")?;
    let args = ["plugin", "list", "--available", "--json"].map(String::from);
    let answer = run(&program, &args, Some(&agent.dir()?), LONGEST_QUESTION)?;
    let answer: Value = serde_json::from_str(&answer.stdout).map_err(|_| "no_list")?;
    minimax_rows(&answer).ok_or_else(|| "no_list".into())
}

fn minimax_rows(answer: &Value) -> Option<Market> {
    let listed = |key: &str| answer.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut all: Vec<Value> = listed("installed");
    for row in listed("available") {
        if !all.iter().any(|known| text(known, "pluginId") == text(&row, "pluginId")) {
            all.push(row);
        }
    }
    let official = |row: &Value| text(row, "marketplaceName") == "official";
    let rows: Vec<Value> = all
        .into_iter()
        .filter(official)
        .map(|mut row| {
            row["source"] = json!({ "source": "none" });
            row
        })
        .collect();
    (!rows.is_empty()).then(|| Market { name: "official".into(), root: None, rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_list_ends_up_in_one_form() {
        let zip = packaged(json!({ "name": "a", "source": {
            "source": "url", "type": "zip", "url": "https://x/a.zip", "sha256": "1", "path": "a" } }));
        assert_eq!((source(&zip).0, text(&zip["source"], "path")), ("zip", "a"));
        let power = power(&json!({ "name": "figma", "displayName": "Figma", "repositoryBranch": "main",
            "repositoryCloneUrl": "git@github.com:kirodotdev/powers.git", "pathInRepo": "figma" }));
        let (link, folder) = super::super::content::on_github(&power).unwrap();
        assert_eq!((link.owner.as_str(), link.rest[0].as_str(), folder.as_str()), ("kirodotdev", "main", "figma"));
        assert_eq!(source(&copilot(json!({ "source": "plugins/a" }))).0, "tree");
        assert_eq!(source(&copilot(json!({ "source": { "source": "github" } }))).0, "github");
    }

    #[test]
    fn minimax_lists_each_plugin_once() {
        let row = |id: &str, market: &str| json!({ "pluginId": id, "name": "a", "marketplaceName": market });
        let answer = json!({ "installed": [row("a@official", "official"), row("a@mine", "mine")],
            "available": [row("a@official", "official"), row("b@official", "official")] });
        let market = minimax_rows(&answer).unwrap();
        assert_eq!(market.rows.len(), 2);
        assert_eq!(market.id(&market.rows[0]), "a@official");
        assert!(minimax_rows(&json!({ "installed": [], "available": [] })).is_none());
    }
}
