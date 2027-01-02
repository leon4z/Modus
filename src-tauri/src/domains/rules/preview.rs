//! Compare the displayed change with the same operation on fresh files at commit time.
use super::*;
use crate::adapters::{ToolCapabilityAction, ToolRegistry};
use crate::platform::{
    config_writeback::{Snapshot, STALE_EDIT},
    tool_catalog::{availability, registry::is_workbuddy},
};
use crate::platform::tool_adapters::members::split_member;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Save,
    Create,
    Copy,
    Append,
    Delete,
    Rename,
    Inject,
    Remove,
}

#[derive(Default, Serialize)]
pub struct Preview {
    #[serde(skip)]
    pub snapshot: Option<Snapshot>,
    #[serde(skip)]
    pub(super) entry: Option<super::entry::EntryChange>,
    #[serde(skip)]
    /// The built-in folder and the one in use.
    pub(super) workbuddy_root: Option<(PathBuf, PathBuf)>,
    #[serde(skip)]
    pub(super) injection_content: Option<String>,
    pub managed_paths: Vec<PathBuf>,
    pub revision: String,
    pub identity: String,
    pub path: PathBuf,
    pub tools: Vec<String>,
    pub empties_file: bool,
    pub warnings: Vec<&'static str>,
    pub blocked: Option<&'static str>,
    pub manual: bool,
    pub missing: bool,
    pub current_block: Option<String>,
    pub expected_block: Option<String>,
}

impl Preview {
    /// With a revision that stands for all of it, and for what was hashed so far.
    pub(super) fn sealed(mut self, mut hash: Sha256) -> Self {
        token(&mut hash, serde_json::to_vec(&self).unwrap());
        self.revision = format!("{:x}", hash.finalize());
        self
    }
}

pub(super) fn identity(path: &Path) -> Result<String, String> {
    if !path.is_absolute()
        || path.components().any(|c| c == Component::ParentDir)
        || !Snapshot::is_direct(path)
    {
        return Err("unsafe_rule_path".into());
    }
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok("missing".into()),
        Err(_) => return Err("unsafe_rule_path".into()),
        Ok(m) => m,
    };
    if !meta.is_file() && !meta.is_dir() {
        return Err("unsafe_rule_path".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.is_file() && meta.nlink() != 1 {
            return Err("unsafe_rule_path".into());
        }
        Ok(format!(
            "{}:{}:{}:{}",
            meta.dev(),
            meta.ino(),
            meta.mtime(),
            meta.mtime_nsec()
        ))
    }
    #[cfg(not(unix))]
    Ok(format!("{:?}:{:?}", meta.created(), meta.modified()))
}

pub(super) fn backup_dir(owner: &str) -> PathBuf {
    let safe_owner = if owner
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        owner
    } else {
        "custom"
    };
    crate::platform::env::backups_dir()
        .join("rules")
        .join(safe_owner)
}

pub(super) fn replace(
    path: &Path,
    owner: &str,
    snapshot: Option<&Snapshot>,
    content: &str,
) -> Result<(), String> {
    let id = identity(path)?;
    if let Some(original) = snapshot {
        let backup = backup_dir(owner);
        if !Snapshot::is_direct(&backup) {
            return Err("unsafe_rule_path".into());
        }
        original.commit(path, &backup, content)?;
    } else {
        if id != "missing" {
            return Err(STALE_EDIT.into());
        }
        let parent = path.parent().ok_or("unsafe_rule_path")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        if !Snapshot::is_direct(path) {
            return Err("unsafe_rule_path".into());
        }
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        file.write_all(content.as_bytes())
            .and_then(|_| file.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        file.persist_noclobber(path).map_err(|_| STALE_EDIT)?;
    }
    Ok(())
}

// Include inactive persisted relationships. A matching path confers no additional rights.
pub(super) fn owners(
    registry: &ToolRegistry,
    config: &app_config::AppConfig,
    active: &[String],
    path: &Path,
) -> Vec<(String, String)> {
    relationships(registry, config, active)
        .into_iter()
        .filter_map(|(p, tool, rule)| same_path(path, &p).then_some((tool, rule)))
        .collect()
}

fn relationships(
    registry: &ToolRegistry,
    config: &app_config::AppConfig,
    active: &[String],
) -> BTreeSet<(PathBuf, String, String)> {
    let mut result = BTreeSet::new();
    let sources = availability::ProtectedSources::new(config);
    for rule in &config.default_rules {
        for id in management::persisted_rule_relationship_tool_ids(rule, active) {
            let raw = effective_targets::normalized_override_target(config, &id).or_else(|| {
                effective_targets::resolve_global_rule_target_with(registry, config, &id, &sources)
                    .map(|t| t.raw_path)
            });
            if let Some(raw) = raw {
                let p = PathBuf::from(shellexpand::tilde(&raw).to_string());
                result.insert((p, id, rule.id.clone()));
            }
        }
    }
    for reader in members::readers(registry, config, active).into_iter().filter(|reader| reader.chosen && !reader.with_agent) {
        result.insert((reader.member.rule_file, reader.member.address, "common_rule".into()));
    }
    result
}

pub(super) fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

pub(super) fn token(hash: &mut Sha256, data: impl AsRef<[u8]>) {
    hash.update(data.as_ref().len().to_le_bytes());
    hash.update(data);
}

// Only fingerprint files that can change the target or its write authorization.
// Do not evaluate rule bodies or ask the client which rules it would load.
fn record_dependency(hash: &mut Sha256, path: &Path) -> bool {
    token(hash, path.as_os_str().as_encoded_bytes());
    if let Ok(stamp) = identity(path) {
        token(hash, &stamp);
        if stamp == "missing" {
            return true;
        }
        if availability::require_path(path, false).is_ok()
            && path
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
        {
            if let Ok(bytes) = fs::read(path) {
                token(hash, bytes);
                return true;
            }
        }
    }
    token(hash, "unresolved");
    false
}

fn record_dependencies(
    hash: &mut Sha256,
    adapter: &dyn crate::adapters::ToolAdapter,
    path: &Path,
) -> bool {
    let root = adapter.config_dir();
    let mut known = true;
    let names: &[&str] = match adapter.id() {
        "codex" if path.parent() == Some(&root) => &["AGENTS.md", "AGENTS.override.md"],
        "pi-agent" if path.parent() == Some(&root) => &["AGENTS.md", "CLAUDE.md"],
        "opencode" if path != root.join("AGENTS.md") => {
            &crate::adapters::opencode::INSTRUCTION_CONFIGS
        }
        "qoder" | "qoder-cn" => &["settings.json"],
        "openclaw" => &["openclaw.json"],
        _ => &[],
    };
    for name in names {
        let p = root.join(name);
        if p != path {
            known &= record_dependency(hash, &p);
        }
    }
    if is_workbuddy(adapter.id()) && path == root.join("SOUL.md") {
        // Keep device and account files separate. A new account invalidates an old preview.
        for cap in adapter
            .capabilities()
            .iter()
            .filter(|cap| cap.id.starts_with("account-")
                || (cap.id == "global-rule" && Path::new(&cap.source_path) != path))
        {
            token(hash, &cap.source_path);
            if let Some(dir) = Path::new(&cap.source_path).parent() {
                match identity(dir) {
                    Ok(stamp) => token(hash, stamp),
                    Err(_) => known = false,
                }
            }
        }
    }
    known
}

pub(super) fn inspect(
    registry: &ToolRegistry,
    tool: &str,
    raw: &str,
    op: Operation,
    proposed: &str,
) -> Result<Preview, String> {
    inspect_with_config(registry, tool, raw, op, proposed, app_config::load_config())
}

fn legacy_grok_rule_needs_review(root: &Path) -> bool {
    let old = root.join("rules/modus.mdc");
    if matches!(old.try_exists(), Ok(false)) {
        return false;
    }
    // Avoid a second always-on block. Never migrate another installation implicitly.
    if availability::require_path(&old, false).is_err()
        || !old.symlink_metadata().is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
    {
        return true;
    }
    Snapshot::open_direct(&old).map_or(true, |s| {
        !matches!(extract_managed_block(&s.content), ManagedBlockParse::Missing)
    })
}

pub(super) fn inspect_with_config(
    registry: &ToolRegistry,
    tool: &str,
    raw: &str,
    op: Operation,
    proposed: &str,
    config: app_config::AppConfig,
) -> Result<Preview, String> {
    use Operation::*;
    // The files of one member are found in its own registry, and who else uses them in the whole one.
    let seen = registry.of_rule(tool, raw)?;
    let agent = canonical_tool_id(seen.agent(), &[]);
    let id = seen.member().map_or(agent.clone(), |member| member.address.clone());
    let raw_path = PathBuf::from(shellexpand::tilde(raw).to_string());
    if raw_path.components().any(|c| c == Component::ParentDir) {
        return Err("unsafe_rule_path".into());
    }
    let path = crate::platform::tool_capabilities::normalized_path(&raw_path);
    let mut entry = None;
    let managed = matches!(op, Inject | Remove);
    if managed && seen.member().is_some() {
        return members::inspect(registry, &config, &id, &path, op);
    }
    let active = if managed || !config.initialized {
        all_rule_tool_ids(registry, &config)
    } else {
        config.managed_tools.clone()
    };
    availability::require_path(&path, path.is_dir())?;
    let mut hash = Sha256::new();
    let mut manual = false;
    let mut tools = vec![id.clone()];
    let mut blocked = None;
    let mut warnings = vec![];
    let mut expected_block = None;
    let mut injection_content = None;
    let mut current_block = None;
    let mut empties_file = false;
    if managed {
        management::validate_writable_target(registry, &config, &id, &active)?;
        let target =
            resolve_effective_global_rule_target(registry, &config, &id).ok_or(STALE_EDIT)?;
        if Path::new(&target.expanded_key()) != path {
            return Err(STALE_EDIT.into());
        }
        manual = target.source == EffectiveGlobalRuleTargetSource::UserOverride;
    } else if matches!(op, Delete | Rename) {
        let plan = super::entry::EntryChange::prepare(
            &seen,
            &agent,
            raw,
            (op == Rename).then_some(proposed),
        )?;
        token(&mut hash, plan.digest);
        entry = Some(plan);
    } else {
        let action = if op == Create {
            ToolCapabilityAction::Create
        } else {
            ToolCapabilityAction::Save
        };
        files::ensure_rule_file_action_path(&seen, &agent, raw, action)?;
    }
    let identity = identity(&path)?;
    let missing = identity == "missing";
    if missing {
        if let Some(parent) = path.parent() {
            token(&mut hash, super::preview::identity(parent)?);
        }
    }
    if !managed && (op == Create) != missing {
        return Err(STALE_EDIT.into());
    }
    let snapshot = if !missing && path.is_file() {
        Some(Snapshot::open_direct(&path)?)
    } else {
        None
    };
    if let Some(s) = &snapshot {
        token(&mut hash, &s.content);
    }
    token(&mut hash, &identity);
    let mut relations = Vec::new();
    let mut managed_paths = BTreeSet::new();
    for (p, tool, rule) in relationships(registry, &config, &active) {
        let affected = same_path(&p, &path)
            || entry.as_ref().is_some_and(|plan| {
                plan.listing
                    .deletes
                    .iter()
                    .any(|file| same_path(&p, Path::new(file)))
            });
        if affected {
            if entry.is_some() {
                managed_paths.insert(p);
            }
            relations.push((tool, rule));
        }
    }
    let managed_paths = managed_paths.into_iter().collect();
    token(&mut hash, serde_json::to_vec(&relations).unwrap());
    for (other, rule) in &relations {
        // An agent shows the files of its members as its own, so that is no second user.
        if !managed && split_member(other).0 == agent {
            continue;
        }
        if !tools.contains(other) {
            tools.push(other.clone());
        }
        if managed {
            if rule != "common_rule" || (op == Remove && other != &id) {
                blocked = Some("shared_block");
            }
            if op == Inject
                && other != &id
                && management::validate_writable_target(registry, &config, other, &active).is_err()
            {
                blocked = Some("shared_block");
            }
        }
    }
    if managed && !relations.contains(&(id.clone(), "common_rule".into())) {
        blocked = Some("no_relation");
    }
    if matches!(op, Delete | Rename) && !relations.is_empty() {
        warnings.push("managed_path");
    }
    if tools.len() > 1 {
        warnings.push("shared");
    }
    if managed {
        let rules = community_default_rules(&config.default_rules);
        token(&mut hash, serde_json::to_vec(&rules).unwrap());
        let prior = snapshot
            .as_ref()
            .map(|s| s.content.as_str())
            .unwrap_or_default();
        if op == Inject && tools.iter().any(|owner| owner == "cursor")
            && effective_targets::normalized_override_target(&config, "cursor").is_none()
            && registry.get_adapter("cursor").is_some_and(|adapter| {
                legacy_grok_rule_needs_review(&adapter.config_dir())
            })
        {
            warnings.push("grok_legacy");
        }
        let expected = build_managed_rules_block_for_tools(&rules, &tools, &active);
        match extract_managed_block(prior) {
            ManagedBlockParse::Malformed(_) => blocked = Some("malformed"),
            ManagedBlockParse::Present(old) => {
                if !expected
                    .as_ref()
                    .is_some_and(|new| managed_blocks_equivalent(&old, new))
                {
                    if op == Remove {
                        blocked = Some("changed_block");
                    } else if !injection::is_replaced_rule(&config, &old) {
                        warnings.push("drift");
                    }
                }
                current_block = Some(old);
            }
            ManagedBlockParse::Missing => {
                if op == Remove {
                    blocked = Some("no_relation");
                } else if !prior.trim().is_empty()
                    && tools.iter().any(|owner| {
                        if effective_targets::normalized_override_target(&config, owner).is_some()
                            || (owner == "cursor" && prior.trim() == crate::adapters::cursor::MDC_HEADER.trim())
                        {
                            return false;
                        }
                        registry.get_adapter(owner).is_some_and(|adapter| {
                            adapter.capabilities().iter().any(|cap| {
                                cap.id == "agents-rule" && same_path(&path, Path::new(&cap.source_path))
                            })
                        })
                    })
                {
                    // A matching filename alone does not establish ownership.
                    warnings.push("agents_existing");
                }
            }
        }
        if op == Inject {
            if let Some(block) = expected {
                let (payload, body) = prepare_injection(registry, &tools, &path, prior, block);
                expected_block = Some(payload);
                if !matches!(extract_managed_block(&body), ManagedBlockParse::Present(_)) {
                    blocked = Some("malformed");
                }
                injection_content = Some(body);
            } else {
                blocked = Some("no_relation");
            }
        } else if blocked.is_none() {
            empties_file = remove_block(prior).trim().is_empty();
        }
    }
    if op == Append && snapshot.is_none() {
        return Err(STALE_EDIT.into());
    }
    if op == Copy {
        warnings.push("overwrite");
    }
    if op == Delete {
        warnings.push("deletion_backup");
    }
    let mut workbuddy_root = None;
    for owner in &tools {
        if owner != &id && (path.is_dir() || !active.contains(owner)) {
            continue;
        }
        let automatic = effective_targets::normalized_override_target(&config, owner).is_none();
        token(&mut hash, [u8::from(automatic)]);
        let adapter = if owner == &id { seen.get_adapter(&agent) } else { registry.get_adapter(owner) };
        let Some(adapter) = adapter else {
            // Custom tools have no built-in target. Their explicit path was validated above.
            if managed && automatic {
                blocked = Some("unresolved_target");
            }
            continue;
        };
        if !managed || automatic {
            let resolved = record_dependencies(&mut hash, adapter, &path);
            if managed && !resolved {
                blocked = Some("unresolved_target");
            }
        }
        if managed && is_workbuddy(owner) && automatic {
            let root = adapter.config_dir();
            crate::adapters::workbuddy::check_default(&adapter.default_config_dir(), &root, &path)?;
            workbuddy_root = Some((adapter.default_config_dir(), root));
        }
        if op == Inject && is_workbuddy(owner) && path == adapter.config_dir().join("SOUL.md") {
            warnings.push("device_only");
        }
        if op == Inject && matches!(owner.as_str(), "qoder" | "qoder-cn") && automatic {
            let root = adapter.config_dir();
            let (names, complete) = crate::adapters::qoder::read_context(&root, true);
            if !complete || names.len() != 1 || path != root.join(&names[0]) {
                blocked = Some("qoder_target");
            }
        }
    }
    token(&mut hash, proposed);
    token(&mut hash, serde_json::to_vec(&op).unwrap());
    warnings.sort();
    warnings.dedup();
    Ok(Preview {
        workbuddy_root,
        injection_content,
        snapshot,
        entry,
        managed_paths,
        revision: String::new(),
        identity,
        path,
        tools,
        empties_file,
        warnings,
        blocked,
        manual,
        missing,
        current_block,
        expected_block,
    }
    .sealed(hash))
}

pub(super) fn apply_injection(checked: Preview, owner: &str) -> Result<String, String> {
    if checked.blocked.is_some() {
        return Err("preview_required".into());
    }
    let content = checked.injection_content.ok_or("No active rule")?;
    // A different tool may own this shared write. Recheck even in that case.
    if let Some((built_in, root)) = checked.workbuddy_root {
        crate::adapters::workbuddy::check_default(&built_in, &root, &checked.path)?;
    }
    replace(&checked.path, owner, checked.snapshot.as_ref(), &content)?;
    Ok(format!(
        "Injected managed rules to {}",
        checked.path.display()
    ))
}

pub(super) fn verify(
    registry: &ToolRegistry,
    tool: &str,
    path: &str,
    op: Operation,
    content: &str,
    revision: &str,
) -> Result<Preview, String> {
    let preview = inspect(registry, tool, path, op, content)?;
    if preview.revision != revision || preview.blocked.is_some() {
        return Err(STALE_EDIT.into());
    }
    Ok(preview)
}
