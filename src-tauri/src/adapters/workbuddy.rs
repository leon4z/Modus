// Purpose: WorkBuddy desktop adapter entry and runtime capability boundary.

use crate::adapters::{ToolAdapter, ToolCapability};
use crate::platform::config_writeback::Snapshot;
use crate::platform::tool_adapters::declared::{
    directory_diagnostics, existing_rule, file_diagnostics, DeclaredCapability, DeclaredToolAdapter,
};
use crate::platform::tool_capabilities::{
    runtime_action_gates, tool_capability, ToolCapabilityAccess, ToolCapabilityAction,
    ToolCapabilityFormat, ToolCapabilityKind, ToolCapabilityScope, ToolCapabilitySourceConfidence,
    ToolCapabilitySourceKind, ToolSourceDiagnosticState,
};
use crate::platform::tool_catalog::registry;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn create(home: &Path) -> Box<dyn ToolAdapter> {
    desktop(home, "workbuddy", "com.tencent.workbuddy.mac")
}

pub(super) fn desktop(home: &Path, id: &str, bundle_id: &'static str) -> Box<dyn ToolAdapter> {
    let definition = registry::definition(id).expect("missing WorkBuddy catalog definition");
    let root = definition.config_dir.resolve_path(home);
    let built_in = root.clone();
    Box::new(
        DeclaredToolAdapter::new(
            definition.id,
            definition.name,
            definition.icon,
            root.clone(),
            capabilities(&root),
        )
        .with_existing_rules(move |root| rule_files(&built_in, root))
        .with_skills_dir(root.join("skills"))
        .with_mac_app(home, bundle_id, None),
    )
}

#[derive(serde::Deserialize)]
struct AccountSnapshot {
    primary: Account,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    version: u8,
    uid: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "nickname")]
    _nickname: String,
    enterprise_id: Option<String>,
    saved_at: u64,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

// The desktop first-screen snapshot follows account switches. A cache miss can
// also mean expiration or a write in progress. Only an explicit logout selects
// the device. Inspect file metadata only in auth/, never the session contents.
// `built_in` is the default place of `root`, which tells the two editions apart.
pub(crate) fn default_soul(built_in: &Path, root: &Path) -> Option<PathBuf> {
    let snapshot = root.join("storage/skeleton/account-snapshot.json");
    // The international desktop stores its own marker in CodeBuddyExtension's
    // shared auth directory. Never fall back to the domestic profile there.
    let session_path = if built_in.file_name().is_some_and(|name| name == ".workbuddy-ai") {
        built_in.parent()?.join("Library/Application Support/CodeBuddyExtension/Data/Public/auth/workbuddy-desktop-ai.info")
    } else {
        root.join("auth/workbuddy-desktop.info")
    };
    let logout = session_path.with_extension("info.logged-out");
    if !Snapshot::is_direct(&snapshot) || !Snapshot::is_direct(&logout) {
        return None;
    }
    let session = session_path.symlink_metadata();
    let dir = match (logout.symlink_metadata(), snapshot.symlink_metadata()) {
        (Ok(marker), Err(e)) if marker.is_file() && e.kind() == std::io::ErrorKind::NotFound => {
            match session {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Ok(file)
                    if file.is_file() && file.modified().ok()? <= marker.modified().ok()? => {}
                _ => return None,
            }
            root.to_owned()
        }
        (Err(e), Ok(file))
            if e.kind() == std::io::ErrorKind::NotFound && file.is_file() && file.len() <= 4096 =>
        {
            // Both editions refresh the session independently of the account snapshot.
            // Its mtime cannot distinguish a refresh from an account change.
            if !session.ok()?.is_file() {
                return None;
            }
            let account = serde_json::from_slice::<AccountSnapshot>(&fs::read(snapshot).ok()?)
                .ok()?
                .primary;
            let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
            let age = now.checked_sub(Duration::from_millis(account.saved_at))?;
            if account.version != 1
                || age > Duration::from_secs(30 * 86400)
                || !valid_id(&account.uid)
                || account.kind.trim().is_empty()
            {
                return None;
            }
            let tenant = match account.enterprise_id.as_deref().map(str::trim) {
                Some(id)
                    if account.kind.trim() != "personal"
                        && valid_id(id)
                        && id != "personal"
                        && !id.ends_with("-personal") =>
                {
                    id
                }
                None | Some("") if account.kind == "personal" => "personal",
                _ => return None,
            };
            // Require WorkBuddy's own directory. Never invent an account based
            // on a cached uid or on which directory was modified most recently.
            let dir = root.join(format!("user-{}-{tenant}", account.uid));
            if !dir.symlink_metadata().ok()?.is_dir() {
                return None;
            }
            dir
        }
        _ => return None,
    };
    let path = dir.join("SOUL.md");
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => Some(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(path),
        _ => None,
    }
}

pub(crate) fn check_default(built_in: &Path, root: &Path, expected: &Path) -> Result<(), String> {
    if default_soul(built_in, root).as_deref() != Some(expected) {
        return Err(crate::platform::config_writeback::STALE_EDIT.into());
    }
    Ok(())
}

fn soul_rule(path: &Path) -> ToolCapability {
    use ToolCapabilityAction::{Create, Diagnose, Edit, Inject, Read, Save, View};
    let mut rule = tool_capability(
        "global-rule",
        ToolCapabilityKind::Rule,
        ToolCapabilityScope::Global,
        ToolCapabilityAccess::Writable,
        ToolCapabilityFormat::Markdown,
        path.to_string_lossy(),
        "SOUL.md",
        ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
        "WorkBuddy uses the SOUL.md in the bound account or the signed-out device directory.",
    );
    rule.action_evidence = runtime_action_gates(
        "WorkBuddy SOUL.md",
        "SOUL.md",
        &[View, Read, Diagnose, Edit, Save, Create, Inject],
    );
    rule
}

fn rule_files(built_in: &Path, root: &Path) -> Vec<ToolCapability> {
    let mut rules = Vec::new();
    if !Snapshot::is_direct(root) {
        return rules;
    }
    let active = default_soul(built_in, root);
    let device = root.join("SOUL.md");
    if active.as_ref() == Some(&device) {
        rules.push(soul_rule(&device));
    } else {
        rules.extend(existing_rule(
            "device-soul".into(),
            "SOUL.md".into(),
            &device,
        ));
    }
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Some((user, tenant)) = name.strip_prefix("user-").and_then(|s| s.split_once('-'))
        else {
            continue;
        };
        if !valid_id(user)
            || !valid_id(tenant)
            || !entry.file_type().is_ok_and(|kind| kind.is_dir())
        {
            continue;
        }
        for file in ["SOUL.md", "IDENTITY.md", "USER.md"] {
            let path = entry.path().join(file);
            if active.as_ref() == Some(&path) {
                rules.push(soul_rule(&path));
            } else {
                rules.extend(existing_rule(
                    format!("account-{name}-{file}"),
                    file.into(),
                    &path,
                ));
            }
        }
    }
    rules.sort_by(|a, b| a.id.cmp(&b.id));
    rules
}

fn capabilities(root: &Path) -> Vec<DeclaredCapability> {
    vec![
        capability(
            "identity-rule",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            root.join("IDENTITY.md"),
            "IDENTITY.md",
            file_diagnostics(),
            "WorkBuddy desktop recognizes IDENTITY.md as one of its fixed user-level rule/persona files.",
            runtime_action_gates(
                "WorkBuddy IDENTITY.md rule file",
                &root.join("IDENTITY.md").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
        capability(
            "user-rule",
            ToolCapabilityKind::Rule,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Markdown,
            root.join("USER.md"),
            "USER.md",
            file_diagnostics(),
            "WorkBuddy desktop recognizes USER.md as one of its fixed user-level rule/persona files.",
            runtime_action_gates(
                "WorkBuddy USER.md rule file",
                &root.join("USER.md").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
        capability(
            "agent-skills",
            ToolCapabilityKind::Skill,
            ToolCapabilityScope::Tool,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::SkillDirectory,
            root.join("skills"),
            "Skills",
            directory_diagnostics(),
            "The desktop uses the skills directory in its own data root.",
            runtime_action_gates(
                "WorkBuddy Skills directory",
                &root.join("skills").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                    ToolCapabilityAction::Install,
                    ToolCapabilityAction::Copy,
                    ToolCapabilityAction::Uninstall,
                    ToolCapabilityAction::Delete,
                ],
            ),
        ),
        capability(
            "mcp-config",
            ToolCapabilityKind::Mcp,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Json,
            root.join("mcp.json#mcpServers"),
            "Connector MCP configuration",
            file_diagnostics(),
            "WorkBuddy connector service watches mcp.json; generated .mcp.json proxy output is supporting state, not the editable source.",
            runtime_action_gates(
                "WorkBuddy MCP configuration",
                &root.join("mcp.json").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
        capability(
            "ordinary-settings",
            ToolCapabilityKind::OrdinaryConfig,
            ToolCapabilityScope::Global,
            ToolCapabilityAccess::Writable,
            ToolCapabilityFormat::Json,
            root.join("settings.json"),
            "Settings",
            file_diagnostics(),
            "WorkBuddy desktop ordinary settings file; Skills, MCP, memory, connectors, marketplace data, and runtime state stay with their owning surfaces.",
            runtime_action_gates(
                "WorkBuddy settings",
                &root.join("settings.json").to_string_lossy(),
                &[
                    ToolCapabilityAction::View,
                    ToolCapabilityAction::Read,
                    ToolCapabilityAction::Diagnose,
                    ToolCapabilityAction::Edit,
                    ToolCapabilityAction::Save,
                ],
            ),
        ),
    ]
}

fn capability(
    id: &'static str,
    kind: ToolCapabilityKind,
    scope: ToolCapabilityScope,
    access: ToolCapabilityAccess,
    format: ToolCapabilityFormat,
    source_path: PathBuf,
    label: &'static str,
    diagnostics: Vec<ToolSourceDiagnosticState>,
    notes: &'static str,
    action_evidence: Vec<crate::platform::tool_capabilities::ToolCapabilityActionEvidence>,
) -> DeclaredCapability {
    DeclaredCapability {
        id,
        kind,
        scope,
        access,
        format,
        source_path: source_path.to_string_lossy().to_string(),
        label,
        diagnostics,
        source_confidence: ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
        notes,
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::tool_capabilities::capability_projections::{
        project_capabilities, ToolCapabilityAction as ProjectedAction, ToolCapabilityModule,
        ToolCapabilitySourceRole,
    };

    #[test]
    fn unknown_account_allows_editing_but_no_automatic_injection() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join(".workbuddy");
        let account = root.join("user-123-personal");
        let adapter = create(home.path());
        for dir in [
            &root,
            &account,
            &root.join("user-123-team"),
            &root.join("other"),
        ] {
            std::fs::create_dir_all(dir).unwrap();
            for file in ["SOUL.md", "IDENTITY.md", "USER.md", "PRIVATE.md"] {
                std::fs::write(dir.join(file), "original").unwrap();
            }
        }
        assert_eq!(adapter.read_rules().unwrap().len(), 9);
        for file in ["USER.md", "IDENTITY.md"] {
            adapter
                .write_rule(account.join(file).to_str().unwrap(), "one")
                .unwrap();
            assert_eq!(
                std::fs::read_to_string(root.join(file)).unwrap(),
                "original"
            );
            adapter
                .write_rule(root.join(file).to_str().unwrap(), "device")
                .unwrap();
            assert_eq!(std::fs::read_to_string(account.join(file)).unwrap(), "one");
            assert_eq!(
                std::fs::read_to_string(root.join("user-123-team").join(file)).unwrap(),
                "original"
            );
        }
        assert!(adapter
            .write_rule(account.join("PRIVATE.md").to_str().unwrap(), "x")
            .is_err());
        let caps = adapter.capabilities();
        assert_eq!(
            caps.iter()
                .filter(|cap| cap.has_supported_action(&ToolCapabilityAction::Inject))
                .count(),
            0
        );
        assert!(caps
            .iter()
            .any(|cap| cap.id == "agent-skills"
                && cap.has_supported_action(&ToolCapabilityAction::Save)));
    }

    #[test]
    fn runtime_capabilities_are_adapter_owned_and_snapshot_free() {
        let adapter = create(Path::new("/Users/example"));
        let capabilities = adapter.capabilities();

        assert!(capabilities
            .iter()
            .filter(|capability| !capability.action_evidence.is_empty())
            .all(|capability| capability
                .action_evidence
                .iter()
                .all(|evidence| evidence.version.is_none() && evidence.verified_at.is_none())));

        let rule_projections =
            project_capabilities("workbuddy", ToolCapabilityModule::Rules, &capabilities);
        assert!(rule_projections
            .iter()
            .all(|projection| { !projection.allows(&ProjectedAction::Inject) }));

        let skill_projections =
            project_capabilities("workbuddy", ToolCapabilityModule::Skills, &capabilities);
        assert!(skill_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::SkillToolDirectory
                && projection.allows(&ProjectedAction::Install)
        }));
        assert!(!skill_projections.iter().any(
            |projection| projection.source_role == ToolCapabilitySourceRole::SkillSharedSource
        ));

        let mcp_projections =
            project_capabilities("workbuddy", ToolCapabilityModule::Mcp, &capabilities);
        assert!(mcp_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::McpGlobalConfig
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path
                    == "/Users/example/.workbuddy/mcp.json#mcpServers"
        }));

        let settings_projections = project_capabilities(
            "workbuddy",
            ToolCapabilityModule::OrdinaryConfig,
            &capabilities,
        );
        assert!(settings_projections.iter().any(|projection| {
            projection.source_role == ToolCapabilitySourceRole::OrdinaryConfigFile
                && projection.allows(&ProjectedAction::Save)
                && projection.evidence.source_path == "/Users/example/.workbuddy/settings.json"
        }));
    }
}
