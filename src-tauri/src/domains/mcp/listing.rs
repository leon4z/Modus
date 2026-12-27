// Purpose: Own adapter-backed MCP configuration source listing, reading, and safe saves.

use crate::adapters::skills::McpServerInfo;
use crate::adapters::{
    capability_declared_source_path, capability_existing_source_file,
    capability_projections::{
        project_capabilities, ToolCapabilityAction, ToolCapabilityModule, ToolCapabilityProjection,
        ToolCapabilitySourceRole,
    },
    ToolCapability, ToolCapabilityAccess, ToolCapabilityFormat, ToolCapabilityKind,
    ToolCapabilitySourceConfidence, ToolRegistry,
};
use crate::platform::config as app_config;
use crate::platform::config_writeback::{Snapshot, STALE_EDIT};
use crate::platform::tool_capabilities::{effective_capabilities, mcp_sources};
use crate::platform::tool_catalog::registry::is_trae_desktop;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpDiagnosticState {
    Loaded,
    Missing,
    Empty,
    Unreadable,
    Malformed,
    Error,
    Unsupported,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpDiagnosticResult {
    pub tool_id: String,
    pub state: McpDiagnosticState,
    pub source_paths: Vec<String>,
    pub message: String,
    pub servers: Vec<McpServerInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpConfigSourceKind {
    File,
    MixedFile,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpConfigSourceInfo {
    pub id: String,
    pub tool_id: String,
    pub label: String,
    pub path: Option<String>,
    pub format: ToolCapabilityFormat,
    pub access: ToolCapabilityAccess,
    pub source_kind: McpConfigSourceKind,
    pub state: McpDiagnosticState,
    pub editable: bool,
    pub exists: bool,
    pub size_bytes: Option<u64>,
    pub modified_unix: Option<u64>,
    pub server_count: Option<usize>,
    pub message: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub has_warnings: bool,
    pub servers: Vec<McpServerInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfigFragment {
    pub tool_id: String,
    pub source_id: String,
    pub server_name: String,
    pub label: String,
    pub path: String,
    pub format: ToolCapabilityFormat,
    pub editable: bool,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub server: McpServerInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfigSaveResult {
    /// The entry as it now reads in the file. A later edit has to start from this text.
    pub content: String,
    pub backup_path: String,
    pub size_bytes: u64,
    pub modified_unix: Option<u64>,
    pub servers: Vec<McpServerInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !value
}

fn sanitize_error_message(_error: String) -> String {
    "MCP configuration could not be parsed or read. Source content is hidden for safety."
        .to_string()
}

fn classify_mcp_error(error: &str) -> McpDiagnosticState {
    let lower = error.to_ascii_lowercase();
    if lower.starts_with("unreadable:")
        || lower.contains("permission denied")
        || lower.contains("operation not permitted")
        || lower.contains("is a directory")
    {
        return McpDiagnosticState::Unreadable;
    }
    if lower.starts_with("malformed:")
        || lower.contains("parse")
        || lower.contains("expected")
        || lower.contains("invalid")
        || lower.contains("json")
        || lower.contains("toml")
        || lower.contains("yaml")
    {
        return McpDiagnosticState::Malformed;
    }
    McpDiagnosticState::Error
}

fn mcp_capability_projections_for_config(
    adapter: &dyn crate::adapters::ToolAdapter,
    config: &app_config::AppConfig,
) -> Vec<ToolCapabilityProjection> {
    let capabilities = effective_capabilities::resolve_effective_capabilities(
        adapter.id(),
        &adapter.capabilities(),
        config,
    );
    let has_user_override = capabilities.iter().any(|capability| {
        capability.kind == ToolCapabilityKind::Mcp
            && capability.source_confidence == ToolCapabilitySourceConfidence::UserConfigured
    });
    project_capabilities(adapter.id(), ToolCapabilityModule::Mcp, &capabilities)
        .into_iter()
        .filter(|projection| {
            !has_user_override
                || projection.evidence.source_confidence
                    == ToolCapabilitySourceConfidence::UserConfigured
        })
        .filter(|projection| {
            matches!(
                projection.source_role,
                ToolCapabilitySourceRole::McpGlobalConfig
                    | ToolCapabilitySourceRole::McpNonActionableEvidence
            )
        })
        .collect()
}

fn mcp_capability_projections_for_capabilities(
    tool_id: &str,
    capabilities: &[ToolCapability],
) -> Vec<ToolCapabilityProjection> {
    let has_user_override = capabilities.iter().any(|capability| {
        capability.kind == ToolCapabilityKind::Mcp
            && capability.source_confidence == ToolCapabilitySourceConfidence::UserConfigured
    });
    project_capabilities(tool_id, ToolCapabilityModule::Mcp, capabilities)
        .into_iter()
        .filter(|projection| {
            !has_user_override
                || projection.evidence.source_confidence
                    == ToolCapabilitySourceConfidence::UserConfigured
        })
        .filter(|projection| {
            matches!(
                projection.source_role,
                ToolCapabilitySourceRole::McpGlobalConfig
                    | ToolCapabilitySourceRole::McpNonActionableEvidence
            )
        })
        .collect()
}

fn is_supported_config_format(format: &ToolCapabilityFormat) -> bool {
    matches!(
        format,
        ToolCapabilityFormat::Json
            | ToolCapabilityFormat::Jsonc
            | ToolCapabilityFormat::Toml
            | ToolCapabilityFormat::Yaml
    )
}

fn metadata_for_path(path: &Path) -> (bool, Option<u64>, Option<u64>) {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let modified_unix = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs());
            (true, Some(metadata.len()), modified_unix)
        }
        Ok(_) => (true, None, None),
        Err(_) => (false, None, None),
    }
}

fn source_kind_for_capability(capability: &ToolCapability) -> McpConfigSourceKind {
    if capability.source_path.trim().is_empty() {
        return McpConfigSourceKind::Unknown;
    }
    if capability.source_path.contains('#') {
        return McpConfigSourceKind::MixedFile;
    }
    McpConfigSourceKind::File
}

fn state_message(state: &McpDiagnosticState) -> String {
    match state {
        McpDiagnosticState::Loaded => "MCP configuration loaded".to_string(),
        McpDiagnosticState::Missing => "MCP configuration source is missing".to_string(),
        McpDiagnosticState::Empty => "MCP configuration exists but has no servers".to_string(),
        McpDiagnosticState::Unreadable => "MCP configuration source cannot be read".to_string(),
        McpDiagnosticState::Malformed => "MCP configuration source is malformed".to_string(),
        McpDiagnosticState::Error => "MCP configuration could not be read".to_string(),
        McpDiagnosticState::Unsupported => {
            "MCP configuration is not supported for this tool".to_string()
        }
        McpDiagnosticState::Unknown => {
            "MCP configuration support is unknown for this tool".to_string()
        }
    }
}

fn sanitize_backup_segment(value: &str) -> String {
    let sanitized: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.is_empty() {
        "mcp".to_string()
    } else {
        sanitized
    }
}

pub(super) fn mcp_backup_dir(tool_id: &str, source_id: &str) -> PathBuf {
    crate::platform::env::backups_dir()
        .join("mcp-config")
        .join(sanitize_backup_segment(tool_id))
        .join(sanitize_backup_segment(source_id))
}

fn source_info_from_projection(
    tool_id: &str,
    projection: &ToolCapabilityProjection,
    servers_result: &Result<mcp_sources::ParsedMcpSource, String>,
) -> McpConfigSourceInfo {
    let capability = &projection.evidence;
    let path = capability_declared_source_path(capability);
    let (exists, size_bytes, modified_unix) = path
        .as_ref()
        .map(|path| metadata_for_path(path))
        .unwrap_or((false, None, None));
    let is_file = path.as_ref().is_some_and(|path| path.is_file());
    let source_kind = source_kind_for_capability(capability);
    let supported_format = is_supported_config_format(&capability.format);

    let (state, servers) = if capability.access == ToolCapabilityAccess::Unsupported {
        (McpDiagnosticState::Unsupported, vec![])
    } else if capability.access == ToolCapabilityAccess::Unknown || path.is_none() {
        (McpDiagnosticState::Unknown, vec![])
    } else if !exists {
        (McpDiagnosticState::Missing, vec![])
    } else if !is_file {
        (McpDiagnosticState::Unreadable, vec![])
    } else {
        match servers_result {
            Ok(parsed) if !parsed.servers.is_empty() => (McpDiagnosticState::Loaded, parsed.servers.clone()),
            Ok(parsed) if parsed.has_warnings => (McpDiagnosticState::Malformed, vec![]),
            Ok(_) => (McpDiagnosticState::Empty, vec![]),
            Err(error) => (classify_mcp_error(error), vec![]),
        }
    };

    McpConfigSourceInfo {
        id: capability.id.clone(),
        tool_id: tool_id.to_string(),
        label: capability.label.clone(),
        path: path.map(|path| path.to_string_lossy().to_string()),
        format: capability.format.clone(),
        access: capability.access.clone(),
        source_kind,
        state: state.clone(),
        editable: projection.allows(&ToolCapabilityAction::Save)
            && exists
            && is_file
            && supported_format,
        exists,
        size_bytes,
        modified_unix,
        server_count: if matches!(
            state,
            McpDiagnosticState::Loaded | McpDiagnosticState::Empty
        ) {
            Some(servers.len())
        } else {
            None
        },
        message: state_message(&state),
        has_warnings: servers_result.as_ref().is_ok_and(|parsed| parsed.has_warnings),
        servers,
    }
}

pub(crate) fn get_mcp_diagnostics_domain(
    registry: &ToolRegistry,
    tool_id: String,
) -> McpDiagnosticResult {
    let config = app_config::load_config();
    get_mcp_diagnostics_for_config_domain(registry, tool_id, &config)
}

pub(crate) fn get_mcp_diagnostics_for_config_domain(
    registry: &ToolRegistry,
    tool_id: String,
    config: &app_config::AppConfig,
) -> McpDiagnosticResult {
    if let Err(message) = crate::platform::tool_catalog::availability::require_tool(&tool_id) {
        return McpDiagnosticResult { tool_id, state: McpDiagnosticState::Unknown, source_paths: vec![], message, servers: vec![] };
    }
    let canonical = crate::platform::tool_catalog::normalization::canonical_tool_id(&tool_id);
    let (adapter, mcp_projections) = if let Some(adapter) = registry.get_adapter(&tool_id) {
        (
            Some(adapter),
            mcp_capability_projections_for_config(adapter, config),
        )
    } else {
        let Some(tool) = registry
            .detect_all_for_config(config)
            .into_iter()
            .find(|tool| tool.id == canonical && tool.detected)
        else {
            return McpDiagnosticResult {
                tool_id,
                state: McpDiagnosticState::Unknown,
                source_paths: vec![],
                message: "Tool is not registered".to_string(),
                servers: vec![],
            };
        };
        (
            None,
            mcp_capability_projections_for_capabilities(&tool.id, &tool.capabilities),
        )
    };

    if mcp_projections.is_empty() && adapter.is_none() {
        return McpDiagnosticResult {
            tool_id,
            state: McpDiagnosticState::Unsupported,
            source_paths: vec![],
            message: "MCP configuration is not supported for this tool".to_string(),
            servers: vec![],
        };
    };

    let mcp_capabilities: Vec<&ToolCapability> = mcp_projections
        .iter()
        .map(|projection| &projection.evidence)
        .collect();
    let source_paths: Vec<String> = mcp_capabilities
        .iter()
        .filter_map(|capability| {
            let path = capability.source_path.trim();
            if path.is_empty() {
                None
            } else {
                Some(path.to_string())
            }
        })
        .collect();

    if mcp_capabilities.is_empty()
        || mcp_capabilities
            .iter()
            .all(|capability| capability.access == ToolCapabilityAccess::Unsupported)
    {
        return McpDiagnosticResult {
            tool_id,
            state: McpDiagnosticState::Unsupported,
            source_paths,
            message: "MCP configuration is not supported for this tool".to_string(),
            servers: vec![],
        };
    }

    if mcp_capabilities
        .iter()
        .all(|capability| capability.access == ToolCapabilityAccess::Unknown)
    {
        return McpDiagnosticResult {
            tool_id,
            state: McpDiagnosticState::Unknown,
            source_paths,
            message: "MCP configuration support is unknown for this tool".to_string(),
            servers: vec![],
        };
    }

    let servers_result = if mcp_capabilities.iter().any(|capability| {
        capability.source_confidence == ToolCapabilitySourceConfidence::UserConfigured
    }) || adapter.is_none()
        || matches!(
            canonical.as_str(),
            "opencode" | "pi-agent" | "cursor" | "qoder" | "qoder-cn" | "antigravity-2"
        )
        || is_trae_desktop(&canonical)
        || crate::platform::tool_catalog::registry::uses_bounded_user_sources(&tool_id)
    {
        let mut servers = vec![];
        let mut first_error: Option<String> = None;
        for capability in &mcp_capabilities {
            match mcp_sources::parse_mcp_servers_for_capability(capability) {
                Ok(mut capability_servers) => servers.append(&mut capability_servers),
                Err(error) if first_error.is_none() => first_error = Some(error),
                Err(_) => {}
            }
        }
        if servers.is_empty() {
            if let Some(error) = first_error {
                Err(error)
            } else {
                Ok(servers)
            }
        } else {
            Ok(servers)
        }
    } else {
        adapter
            .expect("adapter is present when no user-configured MCP source is selected")
            .read_mcp_servers()
    };

    match servers_result {
        Ok(servers) if !servers.is_empty() => McpDiagnosticResult {
            tool_id,
            state: McpDiagnosticState::Loaded,
            source_paths,
            message: "MCP configuration loaded".to_string(),
            servers,
        },
        Ok(servers) => {
            let has_source = mcp_capabilities
                .iter()
                .any(|capability| capability_existing_source_file(capability).is_some());
            McpDiagnosticResult {
                tool_id,
                state: if has_source {
                    McpDiagnosticState::Empty
                } else {
                    McpDiagnosticState::Missing
                },
                source_paths,
                message: if has_source {
                    "MCP configuration exists but has no servers".to_string()
                } else {
                    "MCP configuration source is missing".to_string()
                },
                servers,
            }
        }
        Err(error) => {
            let state = classify_mcp_error(&error);
            McpDiagnosticResult {
                tool_id,
                state,
                source_paths,
                message: sanitize_error_message(error),
                servers: vec![],
            }
        }
    }
}

pub(crate) fn list_mcp_servers_domain(
    registry: &ToolRegistry,
    tool_id: String,
) -> Vec<McpServerInfo> {
    get_mcp_diagnostics_domain(registry, tool_id).servers
}

pub(crate) fn list_mcp_config_sources_domain(
    registry: &ToolRegistry,
    tool_id: String,
) -> Vec<McpConfigSourceInfo> {
    let config = app_config::load_config();
    list_mcp_config_sources_for_config_domain(registry, tool_id, &config)
}

/// MCP files that exist but cannot be understood. Files with only ambiguous entries are left out.
pub(crate) fn unreadable_mcp_files(
    registry: &ToolRegistry,
    tool_id: &str,
    config: &app_config::AppConfig,
) -> Vec<String> {
    list_mcp_config_sources_for_config_domain(registry, tool_id.to_string(), config)
        .into_iter()
        .filter(|source| {
            !source.has_warnings
                && matches!(
                    source.state,
                    McpDiagnosticState::Unreadable
                        | McpDiagnosticState::Malformed
                        | McpDiagnosticState::Error
                )
        })
        .filter_map(|source| source.path)
        .collect()
}

fn list_mcp_config_sources_for_config_domain(
    registry: &ToolRegistry,
    tool_id: String,
    config: &app_config::AppConfig,
) -> Vec<McpConfigSourceInfo> {
    if !crate::platform::tool_catalog::availability::is_available(&tool_id) {
        return vec![];
    }
    let projections = if let Some(adapter) = registry.get_adapter(&tool_id) {
        mcp_capability_projections_for_config(adapter, config)
    } else {
        let canonical = crate::platform::tool_catalog::normalization::canonical_tool_id(&tool_id);
        let Some(tool) = registry
            .detect_all_for_config(config)
            .into_iter()
            .find(|tool| tool.id == canonical && tool.detected)
        else {
            return vec![];
        };
        mcp_capability_projections_for_capabilities(&tool.id, &tool.capabilities)
    };
    let mut sources: Vec<_> = projections
        .iter()
        .map(|projection| {
            let servers_result =
                mcp_sources::parse_mcp_source_for_capability(&projection.evidence);
            source_info_from_projection(&tool_id, projection, &servers_result)
        })
        .collect();
    // The adapter declares alternative user files in OpenCode load order.
    if tool_id == "opencode" && sources.iter().any(|item| item.exists) {
        sources.retain(|item| item.exists);
        return sources;
    }
    sources.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
    sources
}

/// Declared files in a format Modus can save, whether they exist or not.
pub(super) fn writable_mcp_sources(
    registry: &ToolRegistry,
    tool_id: &str,
    config: &app_config::AppConfig,
) -> Vec<(ToolCapability, PathBuf)> {
    let Some(adapter) = registry.get_adapter(tool_id) else {
        return vec![];
    };
    mcp_capability_projections_for_config(adapter, config)
        .into_iter()
        .filter(|projection| {
            projection.allows(&ToolCapabilityAction::Save)
                && is_supported_config_format(&projection.evidence.format)
        })
        .filter_map(|projection| {
            let path = capability_declared_source_path(&projection.evidence)?;
            Some((projection.evidence, path))
        })
        .collect()
}

fn get_registered_mcp_capability<'a>(
    registry: &'a ToolRegistry,
    tool_id: &str,
    source_id: &str,
) -> Result<
    (
        Option<&'a dyn crate::adapters::ToolAdapter>,
        ToolCapability,
        ToolCapabilityProjection,
        PathBuf,
    ),
    String,
> {
    let config = app_config::load_config();
    get_registered_mcp_capability_for_config(registry, tool_id, source_id, &config)
}

fn get_registered_mcp_capability_for_config<'a>(
    registry: &'a ToolRegistry,
    tool_id: &str,
    source_id: &str,
    config: &app_config::AppConfig,
) -> Result<
    (
        Option<&'a dyn crate::adapters::ToolAdapter>,
        ToolCapability,
        ToolCapabilityProjection,
        PathBuf,
    ),
    String,
> {
    crate::platform::tool_catalog::availability::require_tool(tool_id)?;
    let canonical = crate::platform::tool_catalog::normalization::canonical_tool_id(tool_id);
    let (adapter, projections) = if let Some(adapter) = registry.get_adapter(tool_id) {
        (
            Some(adapter),
            mcp_capability_projections_for_config(adapter, config),
        )
    } else {
        let tool = registry
            .detect_all_for_config(config)
            .into_iter()
            .find(|tool| tool.id == canonical && tool.detected)
            .ok_or("Tool not found")?;
        (
            None,
            mcp_capability_projections_for_capabilities(&tool.id, &tool.capabilities),
        )
    };
    let projection = projections
        .into_iter()
        .find(|projection| projection.evidence.id == source_id)
        .ok_or("MCP configuration source is not registered for this tool")?;
    let capability = projection.evidence.clone();
    let path = capability_declared_source_path(&capability)
        .ok_or("MCP configuration source has no concrete path")?;
    Ok((adapter, capability, projection, path))
}

#[cfg(test)]
fn read_mcp_server_config_fragment_for_config_domain(
    registry: &ToolRegistry,
    tool_id: String,
    source_id: String,
    server_name: String,
    config: &app_config::AppConfig,
) -> Result<McpServerConfigFragment, String> {
    let (_adapter, capability, projection, path) =
        get_registered_mcp_capability_for_config(registry, &tool_id, &source_id, config)?;
    read_mcp_server_config_fragment_for_capability(
        tool_id,
        source_id,
        server_name,
        capability,
        projection,
        path,
    )
}

pub(crate) fn read_mcp_server_config_fragment_domain(
    registry: &ToolRegistry,
    tool_id: String,
    source_id: String,
    server_name: String,
) -> Result<McpServerConfigFragment, String> {
    let (_adapter, capability, projection, path) =
        get_registered_mcp_capability(registry, &tool_id, &source_id)?;
    read_mcp_server_config_fragment_for_capability(
        tool_id,
        source_id,
        server_name,
        capability,
        projection,
        path,
    )
}

fn read_mcp_server_config_fragment_for_capability(
    tool_id: String,
    source_id: String,
    server_name: String,
    capability: ToolCapability,
    projection: ToolCapabilityProjection,
    path: PathBuf,
) -> Result<McpServerConfigFragment, String> {
    if !projection.allows(&ToolCapabilityAction::View) {
        return Err("MCP configuration source is not readable".to_string());
    }
    if !path.exists() {
        return Err("MCP configuration source is missing".to_string());
    }
    if !path.is_file() {
        return Err("MCP configuration source is not a file".to_string());
    }
    let editable = projection.allows(&ToolCapabilityAction::Save)
        && is_supported_config_format(&capability.format);
    let canonical = crate::platform::tool_catalog::normalization::canonical_tool_id(&tool_id);
    let snapshot = if editable {
        Some(entry_snapshot(&canonical, &capability, &path)?)
    } else {
        None
    };
    let source_content = match &snapshot {
        Some(snapshot) => std::borrow::Cow::Borrowed(snapshot.content.as_str()),
        None => std::borrow::Cow::Owned(fs::read_to_string(&path).map_err(|_| {
            "MCP configuration source cannot be read. Source content is hidden for safety.".to_string()
        })?),
    };
    let server = mcp_sources::parse_mcp_source_content(&capability, &source_content)
        .map_err(sanitize_error_message)?
        .servers.into_iter()
        .find(|server| server.name == server_name)
        .ok_or("MCP server configuration was not found")?;
    let content =
        mcp_sources::extract_capability_fragment(&capability, &source_content, &server_name)
            .map_err(|_| {
                "MCP server configuration could not be read. Source content is hidden for safety."
                    .to_string()
            })?;
    let revision = snapshot.as_ref().map(|snapshot| {
        entry_revision(
            snapshot,
            &capability,
            &server_name,
            &snapshot.content,
            &content,
        )
    });
    Ok(McpServerConfigFragment {
        tool_id,
        source_id,
        server_name: server_name.clone(),
        label: server_name,
        path: path.to_string_lossy().to_string(),
        format: capability.format.clone(),
        editable,
        revision,
        content: mcp_sources::indent::flush_left(&capability.format, &content),
        server,
    })
}

pub(super) fn entry_revision(
    snapshot: &Snapshot,
    capability: &ToolCapability,
    name: &str,
    full: &str,
    fragment: &str,
) -> String {
    // In Cordis, a sibling patch row can replace the entire server map.
    let basis = if mcp_sources::cordis::Source::for_capability(capability).is_some() {
        full
    } else {
        fragment
    };
    // Even a byte-identical entry in a different section or schema is a new target.
    let mut section = format!(
        "{}\0{}",
        capability.source_path,
        mcp_sources::server_section(capability, full)
    );
    if mcp_sources::uses_nested_mcp(capability, full) {
        section.push_str(".servers");
    }
    snapshot.revision(Some((&section, name)), basis)
}

pub(super) fn entry_snapshot(
    tool_id: &str,
    capability: &ToolCapability,
    path: &Path,
) -> Result<Snapshot, String> {
    match tool_id {
        "antigravity-2" if capability.id == "antigravity-mcp" => {
            Snapshot::open(path, &crate::platform::env::home_dir())
        }
        "trae" | "trae-cn" if capability.id == "trae-cli-mcp" => Snapshot::open_direct(path),
        "codebuddy" if capability.id == "codebuddy-cli-mcp" => Snapshot::open_direct(path),
        "deepseek-harness" => Snapshot::open_direct(path),
        _ => Snapshot::open_registered(path),
    }
}

/// A new file follows the same rules `entry_snapshot` has for one that exists.
pub(super) fn may_create(tool_id: &str, capability: &ToolCapability, path: &Path) -> bool {
    match (tool_id, capability.id.as_str()) {
        ("antigravity-2", "antigravity-mcp") => Snapshot::stays_in(path, &crate::platform::env::home_dir()),
        ("deepseek-harness", _) | (_, "trae-cli-mcp" | "codebuddy-cli-mcp") => {
            Snapshot::is_direct(path)
        }
        _ => true,
    }
}

pub(crate) fn save_mcp_server_config_fragment_domain(
    registry: &ToolRegistry,
    tool_id: String,
    source_id: String,
    server_name: String,
    content: String,
    expected_revision: Option<String>,
    config: &app_config::AppConfig,
) -> Result<McpServerConfigSaveResult, String> {
    let tool_id = crate::domains::tools::canonical_active_tool_id(registry, config, &tool_id)?;
    let (_adapter, capability, projection, path) =
        get_registered_mcp_capability_for_config(registry, &tool_id, &source_id, config)?;
    save_mcp_server_config_fragment_for_capability(
        tool_id,
        source_id,
        capability,
        projection,
        path,
        server_name,
        content,
        expected_revision.as_deref(),
    )
}

fn save_mcp_server_config_fragment_for_capability(
    tool_id: String,
    source_id: String,
    capability: ToolCapability,
    projection: ToolCapabilityProjection,
    path: PathBuf,
    server_name: String,
    content: String,
    expected_revision: Option<&str>,
) -> Result<McpServerConfigSaveResult, String> {
    if !projection.allows(&ToolCapabilityAction::Save) {
        return Err("MCP configuration source is not writable".to_string());
    }
    if !path.exists() {
        return Err("MCP configuration source is missing; creation is not supported".to_string());
    }
    if !path.is_file() {
        return Err("MCP configuration source is not a file".to_string());
    }
    if !is_supported_config_format(&capability.format) {
        return Err("MCP configuration format is not supported for saving".to_string());
    }
    save_guarded_entry(
        &path,
        entry_snapshot(&tool_id, &capability, &path)?,
        &mcp_backup_dir(&tool_id, &source_id),
        &capability,
        &server_name,
        &content,
        expected_revision.ok_or(STALE_EDIT)?,
    )
}

fn save_guarded_entry(
    path: &Path,
    snapshot: Snapshot,
    backup_dir: &Path,
    capability: &ToolCapability,
    name: &str,
    content: &str,
    expected_revision: &str,
) -> Result<McpServerConfigSaveResult, String> {
    let original = mcp_sources::extract_capability_fragment(capability, &snapshot.content, name)
        .map_err(|_| STALE_EDIT)?;
    if entry_revision(&snapshot, capability, name, &snapshot.content, &original)
        != expected_revision
    {
        return Err(STALE_EDIT.to_string());
    }
    let content = &mcp_sources::indent::as_deep_as(&capability.format, &original, content);
    let replacement = if mcp_sources::is_antigravity_mcp(capability) {
        mcp_sources::validate_antigravity_fragment(content)?;
        mcp_sources::antigravity_json::replace(&snapshot.content, name, content)
            .map_err(sanitize_error_message)?
    } else if let Some(source) = mcp_sources::cordis::Source::for_capability(capability) {
        source.replace(&snapshot.content, name, content)?
    } else if matches!(capability.id.as_str(), "grok-tui-mcp" | "trae-cli-mcp") {
        if capability.id == "trae-cli-mcp" {
            mcp_sources::validate_trae_config(content)?;
        }
        mcp_sources::replace_client_toml_fragment(&snapshot.content, name, content)?
    } else if mcp_sources::is_pi_mcp_config(capability) {
        mcp_sources::replace_pi_fragment(&snapshot.content, name, content)?
    } else {
        mcp_sources::replace_server_fragment(
            &capability.format,
            &capability.source_path,
            &snapshot.content,
            name,
            content,
        )?
    };
    let saved_fragment = mcp_sources::extract_capability_fragment(capability, &replacement, name)
        .map_err(sanitize_error_message)?;
    let revision = Some(entry_revision(
        &snapshot,
        capability,
        name,
        &replacement,
        &saved_fragment,
    ));
    let servers = mcp_sources::parse_mcp_source_content(capability, &replacement)
        .map_err(sanitize_error_message)?.servers;
    let backup_path = snapshot.commit(path, backup_dir, &replacement)?;
    let (_, size_bytes, modified_unix) = metadata_for_path(path);
    Ok(McpServerConfigSaveResult {
        backup_path: backup_path.to_string_lossy().to_string(),
        size_bytes: size_bytes.unwrap_or(0),
        modified_unix,
        servers,
        revision,
        content: mcp_sources::indent::flush_left(&capability.format, &saved_fragment),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{
        RuleSource, ToolAdapter, ToolCapability, ToolCapabilityFormat, ToolCapabilityKind,
        ToolCapabilityScope, ToolCapabilitySourceConfidence, ToolSourceDiagnosticState,
    };
    use std::path::PathBuf;

    struct McpTestAdapter {
        access: ToolCapabilityAccess,
        source_path: String,
        format: ToolCapabilityFormat,
        result: Result<Vec<McpServerInfo>, String>,
    }

    impl ToolAdapter for McpTestAdapter {
        fn id(&self) -> &str {
            "mcp-test"
        }
        fn name(&self) -> &str {
            "MCP Test"
        }
        fn icon(&self) -> &str {
            "M"
        }
        fn config_dir(&self) -> PathBuf {
            PathBuf::new()
        }
        fn detect(&self) -> bool {
            true
        }
        fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
            Ok(vec![])
        }
        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
        fn read_mcp_servers(&self) -> Result<Vec<McpServerInfo>, String> {
            self.result.clone()
        }
        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![ToolCapability {
                id: "mcp".to_string(),
                kind: ToolCapabilityKind::Mcp,
                scope: ToolCapabilityScope::Global,
                access: self.access.clone(),
                format: self.format.clone(),
                source_path: self.source_path.clone(),
                label: "MCP".to_string(),
                diagnostics: vec![ToolSourceDiagnosticState::Loaded],
                source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
                notes: String::new(),
                source_kind: crate::adapters::ToolCapabilitySourceKind::FeatureSource,
                primary_config_dir: None,
                supporting_sources: vec![],
                action_evidence: vec![],
            }]
        }
    }

    #[test]
    fn opencode_diagnostics_keep_valid_servers_when_another_source_is_malformed() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".config/opencode");
        fs::create_dir_all(&dir).unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::opencode::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        fs::write(dir.join("opencode.json"), r#"{"mcp":{"demo":{"enabled":false}}}"#).unwrap();
        fs::write(dir.join("opencode.jsonc"), "{").unwrap();
        let result = get_mcp_diagnostics_for_config_domain(&registry, "opencode".into(), &config);
        assert_eq!(result.state, McpDiagnosticState::Loaded);
        assert_eq!(result.servers.len(), 1);
        assert_eq!(result.servers[0].name, "demo");
        let sources = list_mcp_config_sources_for_config_domain(&registry, "opencode".into(), &config);
        assert!(sources.iter().any(|source| source.state == McpDiagnosticState::Malformed));
    }

    #[test]
    fn opencode_nested_servers_roundtrip_preserves_siblings_and_detects_schema_change() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".config/opencode");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opencode.jsonc");
        let raw = r#"{
  // keep
  "mcp": {"servers": {
    "demo": {"type":"local","command":["/usr/bin/false","before"],"disabled":true},
    "other": {"type":"local","command":["/usr/bin/false"],"disabled":true},
  }},
}"#;
        fs::write(&path, raw).unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::opencode::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        let read = || {
            read_mcp_server_config_fragment_for_config_domain(
                &registry,
                "opencode".into(),
                "mcp-config".into(),
                "demo".into(),
                &config,
            )
            .unwrap()
        };
        let save = |body, revision| {
            save_mcp_server_config_fragment_domain(
                &registry,
                "opencode".into(),
                "mcp-config".into(),
                "demo".into(),
                body,
                revision,
                &config,
            )
        };
        let entry = read();
        assert!(!entry.content.contains("other"));
        let changed = entry.content.replace("before", "after");
        let saved = save(changed.clone(), entry.revision.clone()).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            raw.replace("before", "after")
        );
        assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), raw);
        assert!(saved.servers.iter().all(|s| !s.enabled));
        let restore = save(entry.content.clone(), saved.revision).unwrap();
        assert_eq!(
            fs::read_to_string(restore.backup_path).unwrap(),
            raw.replace("before", "after")
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        let legacy = format!(r#"{{"mcp":{{"demo":{}}}}}"#, entry.content);
        fs::write(&path, &legacy).unwrap();
        assert_eq!(save(changed, entry.revision).unwrap_err(), STALE_EDIT);
        assert_eq!(fs::read_to_string(path).unwrap(), legacy);
    }

    #[test]
    fn openclaw_edits_one_mcp_entry_and_preserves_comments() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(".openclaw/openclaw.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let raw = r#"{
  // keep
  "mcp": {"servers": {
    "demo": {"command":"/usr/bin/false","args":["before"]},
    "other": {"command":"/usr/bin/false"}, // sibling
  }},
}"#;
        fs::write(&path, raw).unwrap();
        let registry = ToolRegistry::for_config_test(
            Box::new(crate::adapters::openclaw::OpenClawAdapter::new(tmp.path().into())),
            true,
        );
        let config = app_config::AppConfig::default();
        let entry = read_mcp_server_config_fragment_for_config_domain(
            &registry,
            "openclaw".into(),
            "mcp-config".into(),
            "demo".into(),
            &config,
        )
        .unwrap();
        let saved = save_mcp_server_config_fragment_domain(
            &registry,
            "openclaw".into(),
            "mcp-config".into(),
            "demo".into(),
            entry.content.replace("before", "after"),
            entry.revision,
            &config,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), raw.replace("before", "after"));
        assert_eq!(saved.servers.len(), 2);
    }

    #[test]
    fn opencode_same_name_edits_only_selected_source_and_preserves_comments() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".config/opencode");
        fs::create_dir_all(&dir).unwrap();
        let lower =
            r#"{"mcp":{"demo":{"type":"local","command":["echo","base"],"enabled":false}}}"#;
        let upper = r#"{
  // 保留注释
  "mcp": {"demo": {"type":"local","command":["echo","old"],"enabled":false},},
  "instructions": ["user.md"],
}"#;
        fs::write(dir.join("opencode.json"), lower).unwrap();
        fs::write(dir.join("opencode.jsonc"), upper).unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::opencode::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        let sources =
            list_mcp_config_sources_for_config_domain(&registry, "opencode".into(), &config);
        let loaded: Vec<_> = sources
            .iter()
            .filter(|s| s.state == McpDiagnosticState::Loaded)
            .collect();
        assert_eq!(loaded.len(), 2);
        assert_ne!(loaded[0].id, loaded[1].id);
        assert_eq!(loaded[0].label, "opencode.json");
        assert_eq!(loaded[1].label, "opencode.jsonc");
        let original = read_mcp_server_config_fragment_for_config_domain(
            &registry,
            "opencode".into(),
            loaded[0].id.clone(),
            "demo".into(),
            &config,
        )
        .unwrap();
        assert!(original.content.contains("base"));
        assert!(loaded.iter().all(|source| source.servers[0].name == "demo"));
        let opened = read_mcp_server_config_fragment_for_config_domain(
            &registry,
            "opencode".into(),
            loaded[1].id.clone(),
            "demo".into(),
            &config,
        )
        .unwrap();
        let save = |revision, command: &str| {
            save_mcp_server_config_fragment_domain(
                &registry,
                "opencode".into(),
                "mcp-config".into(),
                "demo".into(),
                opened.content.replace("old", command),
                revision,
                &config,
            )
        };
        assert_eq!(save(None, "new").unwrap_err(), STALE_EDIT);
        assert_eq!(save(original.revision, "new").unwrap_err(), STALE_EDIT);
        let path = dir.join("opencode.jsonc");
        let latest = upper.replace("user.md", "updated.md").replace(
            r#""demo":"#, r#""other":{"enabled":false},"demo":"#,
        );
        let whole_file = crate::domains::tools::read_config_file_domain(
            &registry, "opencode".into(), "ordinary-config".into(),
        ).unwrap();
        let save_whole = |revision, content| {
            crate::domains::tools::save_config_file_domain(
                &registry, "opencode".into(), "ordinary-config".into(), content, revision, &config,
            )
        };
        let ordinary = save_whole(whole_file.revision, latest.clone()).unwrap();
        let result = save(opened.revision.clone(), "new").unwrap();
        assert_eq!(save_whole(ordinary.revision, upper.into()).unwrap_err(), STALE_EDIT);
        assert_eq!(fs::read_to_string(result.backup_path).unwrap(), latest);
        assert_eq!(fs::read_to_string(&path).unwrap(), latest.replace("old", "new"));
        assert_eq!(save(opened.revision, "stale").unwrap_err(), STALE_EDIT);
        let saved = save(result.revision, "next").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), latest.replace("old", "next"));
        for external in [latest.replace("old", "external"), latest.replace("demo", "renamed")] {
            fs::write(&path, &external).unwrap();
            assert_eq!(save(saved.revision.clone(), "stale").unwrap_err(), STALE_EDIT);
            assert_eq!(fs::read_to_string(&path).unwrap(), external);
        }
        assert_eq!(fs::read_to_string(dir.join("opencode.json")).unwrap(), lower);
    }

    #[test]
    fn antigravity_guarded_save_preserves_current_siblings_and_rejects_stale_or_invalid_edits() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("mcp_config.json");
        let backups = home.path().join("backups");
        let adapter = crate::adapters::antigravity_2::create(home.path());
        let capability = adapter.capabilities().into_iter()
            .find(|capability| capability.id == "antigravity-mcp").unwrap();
        let original = r#"{"mcpServers":{"edit":{"command":"node","args":["old"]},"other":{"serverUrl":"https://host/old"}}}"#;
        fs::write(&path, original).unwrap();
        let snapshot = Snapshot::open(&path, home.path()).unwrap();
        let old_entry = mcp_sources::antigravity_json::original(&snapshot.content, "edit").unwrap();
        let revision = entry_revision(&snapshot, &capability, "edit", &snapshot.content, old_entry.get());
        let externally_updated =
            r#"{"mcpServers":{"edit":{"command":"node","args":["old"]},"other":{"serverUrl":"https://host/new"}},"extra":1}"#;
        fs::write(&path, externally_updated).unwrap();
        let save = |name, content| {
            save_guarded_entry(
                &path,
                Snapshot::open(&path, home.path()).unwrap(),
                &backups,
                &capability,
                name,
                content,
                &revision,
            )
        };
        for invalid in ["{", "[]", r#"{"url":"https://a","serverUrl":"https://b"}"#] {
            assert!(save("edit", invalid).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), externally_updated);
        }
        assert!(!backups.exists());
        let updated_entry = r#"{"command":"node","args":["next"]}"#;
        let saved = save("edit", updated_entry).unwrap();
        assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), externally_updated);
        let saved_source: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved_source["mcpServers"]["edit"]["args"][0], "next");
        assert_eq!(saved_source["mcpServers"]["edit"]["command"], "node");
        assert_eq!(saved_source["mcpServers"]["other"]["serverUrl"], "https://host/new");
        assert_eq!(saved_source["extra"], 1);
        assert_eq!(save("edit", updated_entry).unwrap_err(), STALE_EDIT);
        assert_eq!(save("new", updated_entry).unwrap_err(), STALE_EDIT);
    }

    #[test]
    fn antigravity_servers_in_a_file_the_user_chose_keep_their_format_and_protection() {
        let home = tempfile::tempdir().unwrap();
        let own = home.path().join(".gemini/config/mcp_config.json");
        fs::create_dir_all(own.parent().unwrap()).unwrap();
        fs::write(&own, r#"{"mcpServers":{"old":{"command":"x"}}}"#).unwrap();
        let chosen = home.path().join("chosen.json");
        let original = r#"{"mcpServers":{"demo":{"serverUrl":"https://host/old"}},"extra":1}"#;
        fs::write(&chosen, original).unwrap();
        let registry = ToolRegistry::for_config_test(crate::adapters::antigravity_2::create(home.path()), true);
        let mut config = app_config::AppConfig::default();
        config.tool_capability_overrides.entry("antigravity-2".into()).or_default()
            .custom_mcp_config_path = Some(chosen.to_string_lossy().into_owned());
        let tool = || "antigravity-2".to_string();
        let sources = list_mcp_config_sources_for_config_domain(&registry, tool(), &config);
        assert_eq!(sources.len(), 1);
        assert!(sources[0].editable && sources[0].server_count == Some(1));
        let id = sources[0].id.clone();
        let read = || read_mcp_server_config_fragment_for_config_domain(
            &registry, tool(), id.clone(), "demo".into(), &config,
        ).unwrap();
        let detail = read();
        assert_eq!(detail.server.server_type, "streamable-http");
        let save = |content: &str, revision| save_mcp_server_config_fragment_domain(
            &registry, tool(), id.clone(), "demo".into(), content.into(), revision, &config,
        );
        let both = r#"{"url":"https://a","serverUrl":"https://b"}"#;
        assert!(save(both, detail.revision.clone()).is_err());
        let next = r#"{"serverUrl":"https://host/new"}"#;
        let saved = save(next, detail.revision.clone()).unwrap();
        assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), original);
        assert!(fs::read_to_string(&chosen).unwrap().contains("https://host/new"));
        assert_eq!(save(next, detail.revision).unwrap_err(), STALE_EDIT);
        assert!(fs::read_to_string(&own).unwrap().contains("old"));
    }

    #[test]
    fn antigravity_read_reports_both_address_forms_without_exposing_connection_secrets() {
        let home = tempfile::tempdir().unwrap();
        let capability = crate::adapters::antigravity_2::create(home.path()).capabilities().into_iter()
            .find(|capability| capability.id == "antigravity-mcp").unwrap();
        let content = r#"{"mcpServers":{
            "alternate":{"serverUrl":"https://user:secret@host.test/rpc?token=hidden","headers":{"Authorization":"private"}},
            "standard":{"url":"http://localhost:3920/mcp"},
            "conflict":{"url":"https://first","serverUrl":"https://second"},
            "stdio":{"command":"/usr/bin/node","args":["other-secret"],"env":{"PASSWORD":"also-hidden"}}
        }}"#;
        let result = mcp_sources::parse_mcp_source_content(&capability, content).unwrap();
        assert!(result.has_warnings);
        let find = |name| result.servers.iter().find(|server| server.name == name).unwrap();
        assert_eq!(find("alternate").url.as_deref(), Some("https://host.test"));
        assert_eq!(find("standard").url.as_deref(), Some("http://localhost:3920"));
        assert_eq!(find("conflict").url, None);
        assert!(find("stdio").args.is_empty());
        assert_eq!(find("stdio").command.as_deref(), Some("node"));
        let fragment = mcp_sources::extract_capability_fragment(&capability, content, "conflict").unwrap();
        assert!(fragment.contains("https://first") && fragment.contains("https://second"));
    }

    #[test]
    fn only_an_explicit_switch_counts_as_off() {
        let home = tempfile::tempdir().unwrap();
        let adapters: [Box<dyn ToolAdapter>; 2] = [
            crate::adapters::antigravity_2::create(home.path()),
            crate::adapters::pi_agent::create(home.path()),
        ];
        let content = r#"{"mcpServers":{
            "a-plain":{"command":"x"},
            "b-off":{"command":"x","disabled":true},
            "c-off":{"command":"x","enabled":false}
        }}"#;
        for (adapter, id) in adapters.iter().zip(["antigravity-mcp", "pi-mcp-config"]) {
            let capability = adapter.capabilities().into_iter()
                .find(|capability| capability.id == id).unwrap();
            let servers = mcp_sources::parse_mcp_source_content(&capability, content).unwrap().servers;
            let on: Vec<_> = servers.iter().map(|server| server.enabled).collect();
            assert_eq!(on, [true, false, false], "{id}");
        }
    }

    #[test]
    fn a_saved_entry_keeps_the_depth_it_has_in_the_file() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("mcp_config.json");
        let capability = crate::adapters::antigravity_2::create(home.path()).capabilities().into_iter()
            .find(|capability| capability.id == "antigravity-mcp").unwrap();
        let original = "{\n  \"mcpServers\": {\n    \"a\": {\n      \"command\": \"old\"\n    }\n  }\n}";
        fs::write(&path, original).unwrap();
        let snapshot = Snapshot::open(&path, home.path()).unwrap();
        let raw = mcp_sources::extract_capability_fragment(&capability, original, "a").unwrap();
        let revision = entry_revision(&snapshot, &capability, "a", original, &raw);
        let edited = "{\n  \"command\": \"new\"\n}";
        let saved = save_guarded_entry(
            &path, snapshot, &home.path().join("backups"), &capability, "a", edited, &revision,
        ).unwrap();
        assert_eq!(saved.content, edited);
        assert_eq!(fs::read_to_string(&path).unwrap(), original.replace("old", "new"));
    }

    #[test]
    fn cordis_whole_file_and_mcp_revisions_invalidate_each_other() {
        use crate::domains::tools::{read_config_file_domain, save_config_file_domain};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join(".dsh");
        fs::create_dir_all(root.join("profiles/desktop")).unwrap();
        let registry = ToolRegistry::for_config_test(
            crate::adapters::deepseek_harness::create(tmp.path()),
            true,
        );
        let config = app_config::AppConfig::default();
        let tool = "deepseek-harness";
        let desktop = "# 中文\n- id: session-title\n  config: {fallbackMaxWords: 7}\n- id: mcp-manager\n  config:\n    servers:\n      alpha:\n        transport: stdio\n        command: /usr/bin/false\n        args: [one]\n        enabled: true\n";
        let overlay = "- insert:\n  - name: '@deepseek-ai/dsh-mcp-client'\n    disabled: false\n    config: {serverName: gamma, transport: stdio, command: /usr/bin/false, args: [one]}\n";
        for (key, file, name, original) in [
            (
                "desktop",
                "profiles/desktop/cordis.patch.yml",
                "alpha",
                desktop,
            ),
            ("home", "cordis.patch.yml", "gamma", overlay),
        ] {
            let path = root.join(file);
            fs::write(&path, original).unwrap();
            let read = || {
                read_mcp_server_config_fragment_for_config_domain(
                    &registry,
                    tool.into(),
                    format!("dsh-mcp-{key}"),
                    name.into(),
                    &config,
                )
                .unwrap()
            };
            let open_patch = || {
                read_config_file_domain(&registry, tool.into(), format!("dsh-config-{key}"))
                    .unwrap()
            };
            let save = |body, rev| {
                save_mcp_server_config_fragment_domain(
                    &registry,
                    tool.into(),
                    format!("dsh-mcp-{key}"),
                    name.into(),
                    body,
                    rev,
                    &config,
                )
            };
            let save_patch = |body, rev| {
                save_config_file_domain(
                    &registry,
                    tool.into(),
                    format!("dsh-config-{key}"),
                    body,
                    rev,
                    &config,
                )
            };
            let patch = open_patch();
            let entry = read();
            assert!(save_patch("{}".into(), patch.revision.clone()).is_err());
            let result = save(entry.content.replace("one", "two"), entry.revision.clone()).unwrap();
            assert_eq!(fs::read_to_string(result.backup_path).unwrap(), original);
            assert_eq!(
                save_patch(patch.content, patch.revision).unwrap_err(),
                STALE_EDIT
            );
            let current = open_patch();
            assert_eq!(current.content, original.replace("one", "two"));
            let ordinary = save_patch(
                current.content.replace("7", "8") + "# updated\n",
                current.revision,
            )
            .unwrap();
            assert_eq!(
                save(entry.content, result.revision).unwrap_err(),
                STALE_EDIT
            );
            let restored = save_patch(original.into(), ordinary.revision).unwrap();
            assert!(fs::read_to_string(restored.backup_path)
                .unwrap()
                .contains("# updated"));
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
    }

    #[test]
    fn dsh_edits_keep_their_source_and_reject_stale_saves_and_overrides() {
        use crate::platform::tool_adapters::declared::{native_user_source, DeclaredToolAdapter};
        let home = tempfile::tempdir().unwrap();
        let profile = home.path().join("profile.yml");
        let overlay = home.path().join("overlay.yml");
        let user_content = "- insert:\n  - name: '@deepseek-ai/dsh-mcp-client'\n    config: {serverName: demo, transport: stdio, command: python3}\n";
        let desktop_content = "- id: mcp-manager\n  config:\n    servers:\n      demo: {transport: stdio, command: node}\n";
        fs::write(&profile, desktop_content).unwrap();
        fs::write(&overlay, user_content).unwrap();
        let declare = |id, path| {
            native_user_source(
                id,
                ToolCapabilityKind::Mcp,
                ToolCapabilityScope::Global,
                ToolCapabilityFormat::Yaml,
                path,
                "MCP source",
                &[ToolCapabilityAction::Edit, ToolCapabilityAction::Save],
            )
        };
        let registry = ToolRegistry::for_config_test(
            Box::new(DeclaredToolAdapter::new(
                "deepseek-harness",
                "DSH",
                "",
                home.path().to_path_buf(),
                vec![
                    declare("dsh-mcp-desktop", &profile),
                    declare("dsh-mcp-home", &overlay),
                ],
            )),
            true,
        );
        let mut config = app_config::AppConfig::default();
        config.tool_capability_overrides.entry("deepseek-harness".into()).or_default()
            .custom_mcp_config_path = Some("/outside/mcp.json".to_string());
        let sources = list_mcp_config_sources_for_config_domain(&registry, "deepseek-harness".into(), &config);
        assert_eq!(sources.len(), 2);
        assert!(sources
            .iter()
            .all(|source| source.editable && source.server_count == Some(1)));
        for (id, command) in [("dsh-mcp-desktop", "node"), ("dsh-mcp-home", "python3")] {
            let detail = read_mcp_server_config_fragment_for_config_domain(
                &registry, "deepseek-harness".into(), id.into(), "demo".into(), &config,
            ).unwrap();
            assert!(detail.content.contains(command) && detail.editable);
            let path = if id == "dsh-mcp-desktop" {
                &profile
            } else {
                &overlay
            };
            let before = fs::read_to_string(path).unwrap();
            let save = |revision| {
                save_mcp_server_config_fragment_domain(
                    &registry,
                    "deepseek-harness".into(),
                    id.into(),
                    "demo".into(),
                    detail.content.replace(command, "updated"),
                    revision,
                    &config,
                )
            };
            fs::write(path, format!("# external\n{before}")).unwrap();
            assert_eq!(save(detail.revision.clone()).unwrap_err(), STALE_EDIT);
            fs::write(path, &before).unwrap();
            let saved = save(detail.revision.clone()).unwrap();
            assert_eq!(save(detail.revision.clone()).unwrap_err(), STALE_EDIT);
            assert!(fs::read_to_string(path).unwrap().contains("updated"));
            assert!(saved.backup_path.ends_with(".yml"));
            assert_eq!(fs::read_to_string(&saved.backup_path).unwrap(), before);
            fs::copy(saved.backup_path, path).unwrap();
            assert!(save_mcp_server_config_fragment_domain(
                &registry, "deepseek-harness".into(), id.into(), "demo".into(), "ignored".into(), None, &config,
            ).is_err());
        }
        assert_eq!(fs::read_to_string(&profile).unwrap(), desktop_content);
        assert_eq!(fs::read_to_string(&overlay).unwrap(), user_content);
        fs::write(&profile, "- id: [").unwrap();
        let sources = list_mcp_config_sources_for_config_domain(&registry, "deepseek-harness".into(), &config);
        assert!(sources.iter().any(|source| source.id == "dsh-mcp-desktop" && source.state == McpDiagnosticState::Malformed));
        assert!(sources.iter().any(|source| source.id == "dsh-mcp-home" && source.state == McpDiagnosticState::Loaded));
    }

    struct MultiScopeMcpTestAdapter {
        global_path: String,
        project_path: String,
    }

    impl ToolAdapter for MultiScopeMcpTestAdapter {
        fn id(&self) -> &str {
            "mcp-multi-scope-test"
        }
        fn name(&self) -> &str {
            "MCP Multi Scope Test"
        }
        fn icon(&self) -> &str {
            "M"
        }
        fn config_dir(&self) -> PathBuf {
            PathBuf::new()
        }
        fn detect(&self) -> bool {
            true
        }
        fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
            Ok(vec![])
        }
        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
        fn read_mcp_servers(&self) -> Result<Vec<McpServerInfo>, String> {
            Ok(vec![])
        }
        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![
                ToolCapability {
                    id: "global-mcp".to_string(),
                    kind: ToolCapabilityKind::Mcp,
                    scope: ToolCapabilityScope::Global,
                    access: ToolCapabilityAccess::ReadOnly,
                    format: ToolCapabilityFormat::Json,
                    source_path: self.global_path.clone(),
                    label: "Global MCP".to_string(),
                    diagnostics: vec![ToolSourceDiagnosticState::Loaded],
                    source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
                    notes: String::new(),
                    source_kind: crate::adapters::ToolCapabilitySourceKind::FeatureSource,
                    primary_config_dir: None,
                    supporting_sources: vec![],
                    action_evidence: vec![],
                },
                ToolCapability {
                    id: "project-mcp".to_string(),
                    kind: ToolCapabilityKind::Mcp,
                    scope: ToolCapabilityScope::Project,
                    access: ToolCapabilityAccess::ReadOnly,
                    format: ToolCapabilityFormat::Json,
                    source_path: self.project_path.clone(),
                    label: "Project MCP".to_string(),
                    diagnostics: vec![ToolSourceDiagnosticState::Loaded],
                    source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
                    notes: String::new(),
                    source_kind: crate::adapters::ToolCapabilitySourceKind::FeatureSource,
                    primary_config_dir: None,
                    supporting_sources: vec![],
                    action_evidence: vec![],
                },
            ]
        }
    }

    fn test_registry(adapter: McpTestAdapter) -> ToolRegistry {
        ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)])
    }

    fn server() -> McpServerInfo {
        McpServerInfo {
            name: "demo".to_string(),
            server_type: "stdio".to_string(),
            command: Some("node".to_string()),
            args: vec![],
            env_keys: vec!["API_KEY".to_string()],
            url: None,
            enabled: true,
            activation_state: crate::adapters::skills::McpServerActivationState::Enabled,
            description: None,
            address_key: None,
        }
    }

    #[test]
    fn diagnostics_reports_loaded_servers() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("mcp.json");
        std::fs::write(&config, "{}").unwrap();
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::ReadOnly,
            source_path: config.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Ok(vec![server()]),
        });

        let diagnostic = get_mcp_diagnostics_domain(&registry, "mcp-test".to_string());

        assert_eq!(diagnostic.state, McpDiagnosticState::Loaded);
        assert_eq!(diagnostic.servers.len(), 1);
        assert_eq!(diagnostic.servers[0].env_keys, vec!["API_KEY".to_string()]);
    }

    #[test]
    fn diagnostics_distinguishes_missing_and_empty_config() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing.json");
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::ReadOnly,
            source_path: missing.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Ok(vec![]),
        });
        assert_eq!(
            get_mcp_diagnostics_domain(&registry, "mcp-test".to_string()).state,
            McpDiagnosticState::Missing
        );

        let config = tmp.path().join("mcp.json");
        std::fs::write(&config, "{}").unwrap();
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::ReadOnly,
            source_path: config.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Ok(vec![]),
        });
        assert_eq!(
            get_mcp_diagnostics_domain(&registry, "mcp-test".to_string()).state,
            McpDiagnosticState::Empty
        );
    }

    #[test]
    fn diagnostics_reports_malformed_unreadable_unknown_and_unsupported() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("mcp.json");
        std::fs::write(&config, "{}").unwrap();
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::ReadOnly,
            source_path: config.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Err("malformed: parse failed with API_KEY=secret".to_string()),
        });
        let diagnostic = get_mcp_diagnostics_domain(&registry, "mcp-test".to_string());
        assert_eq!(diagnostic.state, McpDiagnosticState::Malformed);
        assert!(!diagnostic.message.contains("API_KEY"));
        assert!(!diagnostic.message.contains("secret"));
        assert!(!diagnostic.message.contains("parse failed"));

        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::ReadOnly,
            source_path: config.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Err("unreadable: permission denied with API_KEY=secret".to_string()),
        });
        let diagnostic = get_mcp_diagnostics_domain(&registry, "mcp-test".to_string());
        assert_eq!(diagnostic.state, McpDiagnosticState::Unreadable);
        assert!(!diagnostic.message.contains("API_KEY"));
        assert!(!diagnostic.message.contains("secret"));

        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::Unknown,
            source_path: String::new(),
            format: ToolCapabilityFormat::Unknown,
            result: Ok(vec![]),
        });
        assert_eq!(
            get_mcp_diagnostics_domain(&registry, "mcp-test".to_string()).state,
            McpDiagnosticState::Unknown
        );

        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::Unsupported,
            source_path: String::new(),
            format: ToolCapabilityFormat::Unknown,
            result: Ok(vec![]),
        });
        assert_eq!(
            get_mcp_diagnostics_domain(&registry, "mcp-test".to_string()).state,
            McpDiagnosticState::Unsupported
        );
    }

    #[test]
    fn config_sources_report_editability_and_summary_without_secret_values() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("mcp.json");
        std::fs::write(
            &config,
            r#"{"mcpServers":{"demo":{"env":{"API_KEY":"secret"}}}}"#,
        )
        .unwrap();
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::Writable,
            source_path: config.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Ok(vec![server()]),
        });

        let sources = list_mcp_config_sources_domain(&registry, "mcp-test".to_string());

        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].state, McpDiagnosticState::Loaded);
        assert!(sources[0].editable);
        assert_eq!(sources[0].server_count, Some(1));
        assert_eq!(sources[0].servers[0].env_keys, vec!["API_KEY".to_string()]);
        assert!(!format!("{sources:?}").contains("secret"));
    }

    #[test]
    fn custom_tool_mcp_config_projects_to_editable_source() {
        let tmp = tempfile::tempdir().unwrap();
        let config_path = tmp.path().join("custom-mcp.json");
        std::fs::write(
            &config_path,
            r#"{"mcpServers":{"demo":{"command":"node","env":{"API_KEY":"secret"}}}}"#,
        )
        .unwrap();
        let mut app_config = app_config::default_config();
        app_config
            .custom_tools
            .push(crate::platform::config::CustomTool {
                id: "custom-mcp".to_string(),
                name: "Custom MCP".to_string(),
                icon: "wrench".to_string(),
                config_dir: String::new(),
                rule_directory: String::new(),
                global_rule_file: String::new(),
                skills_dir: String::new(),
                shared_skill_direct_read: false,
                mcp_config: config_path.to_string_lossy().to_string(),
                tool_config: String::new(),
                rule_file: String::new(),
            });
        let registry = ToolRegistry::from_adapters_for_tests(vec![]);

        let sources = list_mcp_config_sources_for_config_domain(
            &registry,
            "custom-mcp".to_string(),
            &app_config,
        );

        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].id, "user-configured-mcp-config");
        assert!(sources[0].editable);
        assert_eq!(sources[0].state, McpDiagnosticState::Loaded);
        assert_eq!(sources[0].server_count, Some(1));
        assert_eq!(
            sources[0].path.as_deref(),
            Some(config_path.to_string_lossy().as_ref())
        );
        assert!(!format!("{sources:?}").contains("secret"));

        app_config.initialized = true;
        app_config.managed_tools = vec!["custom-mcp".into()];
        let fragment = read_mcp_server_config_fragment_for_config_domain(
            &registry, "custom-mcp".into(), sources[0].id.clone(), "demo".into(), &app_config,
        ).unwrap();
        save_mcp_server_config_fragment_domain(
            &registry, "custom-mcp".into(), sources[0].id.clone(), "demo".into(),
            r#"{"command":"deno"}"#.into(), fragment.revision, &app_config,
        ).unwrap();
        assert!(fs::read_to_string(config_path).unwrap().contains("deno"));
    }

    #[test]
    fn kimi_minimax_and_zcode_save_one_entry_and_keep_the_rest_of_the_file() {
        use crate::adapters::{kimi_code, minimax_code, zcode};
        let entry = r#"{"command":"node","env":{"API_KEY":"secret"}}"#;
        let flat = format!(r#"{{"mcpServers": {{"demo": {entry}, "other": {{"url":"https://example.com/mcp"}}}}, "keep": 1.50}}"#);
        let nested = format!(r#"{{"plugins": {{"a": true}}, "mcp": {{"servers": {{"demo": {entry}, "other": {{"type":"http","url":"https://example.com/mcp"}}}}}}}}"#);
        type Create = fn(&Path) -> Box<dyn crate::adapters::ToolAdapter>;
        let cases: [(&str, Create, &str, &String); 3] = [
            ("kimi-code", kimi_code::create, ".kimi-code/mcp.json", &flat),
            ("minimax-code", minimax_code::create, ".minimax/mcp.json", &flat),
            ("zcode", zcode::create, ".zcode/cli/config.json", &nested),
        ];
        for (id, create, file, before) in cases {
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, before).unwrap();
            let registry = ToolRegistry::for_config_test(create(tmp.path()), true);
            let mut config = app_config::default_config();
            config.initialized = true;
            config.managed_tools = vec![id.into()];
            let sources = list_mcp_config_sources_for_config_domain(&registry, id.into(), &config);
            assert_eq!(sources.len(), 1, "{id}");
            assert!(sources[0].editable, "{id}");
            assert_eq!(sources[0].server_count, Some(2), "{id}");
            assert!(!format!("{sources:?}").contains("secret"), "{id}");
            let opened = read_mcp_server_config_fragment_for_config_domain(
                &registry, id.into(), "mcp-config".into(), "demo".into(), &config,
            ).unwrap();
            assert_eq!(opened.content, entry, "{id}");
            let next = r#"{"command":"deno"}"#;
            save_mcp_server_config_fragment_domain(
                &registry, id.into(), "mcp-config".into(), "demo".into(),
                next.into(), opened.revision, &config,
            ).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), before.replace(entry, next), "{id}");
        }
    }

    #[test]
    fn config_sources_hide_project_scope_sources_for_now() {
        let tmp = tempfile::tempdir().unwrap();
        let global_config = tmp.path().join("global-mcp.json");
        let project_config = tmp.path().join("project-mcp.json");
        std::fs::write(&global_config, "{}").unwrap();
        std::fs::write(&project_config, "{}").unwrap();
        let global_path = global_config.to_string_lossy().to_string();
        let project_path = project_config.to_string_lossy().to_string();
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![Box::new(MultiScopeMcpTestAdapter {
                global_path: global_path.clone(),
                project_path,
            })]);

        let sources = list_mcp_config_sources_domain(&registry, "mcp-multi-scope-test".to_string());

        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].id, "global-mcp");
        assert_eq!(sources[0].path.as_deref(), Some(global_path.as_str()));
    }

    #[test]
    fn trae_desktops_preserve_both_sections_and_reject_stale_or_cross_section_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let original = r#"{
  // 桌面与命令行有同名服务
  "mcpServers": {"demo":{"command":"echo","args":["original"]}},
  "servers": {"demo":{"command":"echo","args":["original"]}},
  "inputs": [{"id":"input","description":"untouched"}],
  "keep": 1.234567890123456789,
}"#;
        for (adapter, folder) in [
            (crate::adapters::trae::create(home), "Trae"),
            (crate::adapters::trae_cn::create(home), "Trae CN"),
        ] {
            let id = adapter.id().to_string();
            let registry = ToolRegistry::for_config_test(adapter, true);
            let path = home
                .join("Library/Application Support")
                .join(folder)
                .join("User/mcp.json");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, original).unwrap();
            let config = app_config::AppConfig::default();
            let sources = list_mcp_config_sources_for_config_domain(&registry, id.clone(), &config);
            assert_eq!(sources.len(), 2);
            assert!(sources
                .iter()
                .all(|s| s.editable && s.server_count == Some(1)));
            assert!(!format!("{sources:?}").contains("original"));
            let diagnostics = get_mcp_diagnostics_for_config_domain(&registry, id.clone(), &config);
            assert_eq!(diagnostics.servers.len(), 2);
            let read = |key: &str| {
                let source = sources.iter().find(|s| s.label == key).unwrap();
                read_mcp_server_config_fragment_for_config_domain(
                    &registry,
                    id.clone(),
                    source.id.clone(),
                    "demo".into(),
                    &config,
                )
                .unwrap()
            };
            let gui = read("mcpServers");
            let launcher = read("servers");
            assert_eq!(gui.content, launcher.content);
            assert_ne!(gui.revision, launcher.revision);
            let save = |entry: &McpServerConfigFragment, revision, value: &str| {
                save_mcp_server_config_fragment_domain(
                    &registry,
                    id.clone(),
                    entry.source_id.clone(),
                    "demo".into(),
                    entry.content.replace("original", value),
                    revision,
                    &config,
                )
            };
            assert_eq!(save(&gui, None, "bad").unwrap_err(), STALE_EDIT);
            assert_eq!(
                save(&gui, launcher.revision.clone(), "bad").unwrap_err(),
                STALE_EDIT
            );
            let first = save(&gui, gui.revision.clone(), "desktop").unwrap();
            assert_eq!(fs::read_to_string(first.backup_path).unwrap(), original);
            let desktop = original.replacen("original", "desktop", 1);
            assert_eq!(fs::read_to_string(&path).unwrap(), desktop);
            let second = save(&launcher, launcher.revision.clone(), "launch").unwrap();
            assert_eq!(fs::read_to_string(second.backup_path).unwrap(), desktop);
            let both = desktop.replace("original", "launch");
            assert_eq!(
                save(&gui, gui.revision.clone(), "stale").unwrap_err(),
                STALE_EDIT
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), both);
            let latest = read("mcpServers");
            let without_gui = r#"{"servers":{"demo":{"command":"echo","args":["desktop"]}}}"#;
            fs::write(&path, without_gui).unwrap();
            assert_eq!(
                save(&latest, latest.revision.clone(), "bad").unwrap_err(),
                STALE_EDIT
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), without_gui);
            assert_eq!(
                get_mcp_diagnostics_for_config_domain(&registry, id, &config)
                    .servers
                    .len(),
                1
            );
        }
    }

    #[test]
    fn trae_override_preserves_other_section_and_never_falls_back_to_default() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("selected.json");
        let raw = r#"{"mcpServers":{"bad":{},"bad":{}},"servers":{"ok":{"command":"echo"}}}"#;
        fs::write(&path, raw).unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::trae::create(tmp.path()), true);
        let mut config = app_config::AppConfig::default();
        config.tool_capability_overrides.insert(
            "trae".into(),
            app_config::ToolCapabilityOverrides {
                custom_mcp_config_path: Some(path.to_string_lossy().into_owned()),
                ..Default::default()
            },
        );
        let sources = list_mcp_config_sources_for_config_domain(&registry, "trae".into(), &config);
        assert_eq!(sources.len(), 2);
        assert!(sources.iter().all(|s| s.path.as_deref() == path.to_str()));
        assert!(sources
            .iter()
            .any(|s| s.state == McpDiagnosticState::Malformed));
        assert!(sources.iter().any(|s| s.server_count == Some(1)));
        for source in ["mcp-config", "user-configured-mcp-config"] {
            assert!(read_mcp_server_config_fragment_for_config_domain(
                &registry,
                "trae".into(),
                source.into(),
                "bad".into(),
                &config,
            )
            .is_err());
        }
        assert_eq!(fs::read_to_string(path).unwrap(), raw);
    }

    #[test]
    fn trae_cn_declared_mcp_source_lists_reads_saves_and_excludes_project_evidence() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp
            .path()
            .join("Library/Application Support/Trae CN/User/mcp.json");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(
            &config,
            r#"{"mcpServers":{"demo":{"command":"node","env":{"API_KEY":"secret"}},"other":{"command":"python"}}}"#,
        )
        .unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::trae_cn::create(tmp.path()), true);

        let sources = list_mcp_config_sources_domain(&registry, "trae-cn".to_string());
        let source = sources
            .iter()
            .find(|source| source.id == "mcp-config")
            .expect("expected Trae CN MCP source");

        assert_eq!(source.state, McpDiagnosticState::Loaded);
        assert!(source.editable);
        assert_eq!(source.server_count, Some(2));
        assert_eq!(
            source.path.as_deref(),
            Some(config.to_string_lossy().as_ref())
        );
        assert!(!format!("{sources:?}").contains("secret"));
        assert!(sources
            .iter()
            .all(|source| source.id != "project-mcp-config"));

        let fragment = read_mcp_server_config_fragment_domain(
            &registry,
            "trae-cn".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
        )
        .unwrap();
        assert!(fragment.editable);
        assert!(fragment.content.contains("\"command\":\"node\""));
        assert!(!fragment.content.contains("python"));

        let invalid = save_mcp_server_config_fragment_domain(
            &registry,
            "trae-cn".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
            "{".to_string(),
            fragment.revision.clone(),
            &app_config::AppConfig::default(),
        );
        assert!(invalid.is_err());

        let result = save_mcp_server_config_fragment_domain(
            &registry,
            "trae-cn".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
            r#"{"command":"deno"}"#.to_string(),
            fragment.revision.clone(),
            &app_config::AppConfig::default(),
        )
        .unwrap();
        let saved = std::fs::read_to_string(&config).unwrap();

        assert!(result.backup_path.contains("trae-cn"));
        assert!(saved.contains("\"command\":\"deno\""));
        assert!(saved.contains("\"command\":\"python\""));
        assert!(!saved.contains("\"command\":\"node\""));
    }

    #[test]
    fn windsurf_declared_mcp_source_lists_reads_and_saves_without_lifecycle_actions() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join(".codeium/windsurf/mcp_config.json");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(
            &config,
            r#"{"mcpServers":{"demo":{"command":"node","disabled":true,"env":{"API_KEY":"secret"}},"other":{"command":"python"}}}"#,
        )
        .unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::windsurf::create(tmp.path()), true);
        let app_config = app_config::default_config();

        let sources = list_mcp_config_sources_for_config_domain(
            &registry,
            "windsurf".to_string(),
            &app_config,
        );
        let source = sources
            .iter()
            .find(|source| source.id == "mcp-config")
            .expect("expected Windsurf MCP source");

        assert_eq!(source.state, McpDiagnosticState::Loaded);
        assert!(source.editable);
        assert_eq!(source.server_count, Some(2));
        assert_eq!(
            source.path.as_deref(),
            Some(config.to_string_lossy().as_ref())
        );
        assert_eq!(source.servers[0].env_keys, vec!["API_KEY".to_string()]);
        assert!(!format!("{sources:?}").contains("secret"));

        let fragment = read_mcp_server_config_fragment_for_config_domain(
            &registry,
            "windsurf".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
            &app_config,
        )
        .unwrap();
        assert!(fragment.editable);
        assert!(fragment.content.contains(r#""command":"node""#));
        assert!(fragment.content.contains(r#""disabled":true"#));
        assert!(!fragment.content.contains("python"));

        let invalid = save_mcp_server_config_fragment_domain(
            &registry,
            "windsurf".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
            "{".to_string(),
            None,
            &app_config,
        );
        assert!(invalid.is_err());

        let result = save_mcp_server_config_fragment_domain(
            &registry,
            "windsurf".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
            r#"{"command":"deno"}"#.to_string(),
            fragment.revision,
            &app_config,
        )
        .unwrap();
        let saved = std::fs::read_to_string(&config).unwrap();

        assert!(result.backup_path.contains("windsurf"));
        assert!(saved.contains(r#""command":"deno""#));
        assert!(saved.contains(r#""command":"python""#));
        assert!(!saved.contains(r#""command":"node""#));
    }

    #[test]
    fn kiro_declared_mcp_source_uses_agent_config_not_ide_shell_path() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join(".kiro/settings/mcp.json");
        let shell_config = tmp
            .path()
            .join("Library/Application Support/Kiro/User/mcp.json");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::create_dir_all(shell_config.parent().unwrap()).unwrap();
        std::fs::write(
            &config,
            r#"{"mcpServers":{"demo":{"command":"node","env":{"API_KEY":"secret"}},"other":{"command":"python"}}}"#,
        )
        .unwrap();
        std::fs::write(
            &shell_config,
            r#"{"mcpServers":{"shell-only":{"command":"ruby"}}}"#,
        )
        .unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::kiro::create(tmp.path()), true);

        let sources = list_mcp_config_sources_domain(&registry, "kiro".to_string());
        let source = sources
            .iter()
            .find(|source| source.id == "mcp-config")
            .expect("expected Kiro MCP source");

        assert_eq!(sources.len(), 1);
        assert_eq!(source.state, McpDiagnosticState::Loaded);
        assert!(source.editable);
        assert_eq!(source.server_count, Some(2));
        assert_eq!(
            source.path.as_deref(),
            Some(config.to_string_lossy().as_ref())
        );
        assert_eq!(source.servers[0].env_keys, vec!["API_KEY".to_string()]);
        assert!(!format!("{sources:?}").contains("secret"));
        assert!(!format!("{sources:?}").contains("shell-only"));
        assert!(!format!("{sources:?}").contains("Application Support"));

        let fragment = read_mcp_server_config_fragment_domain(
            &registry,
            "kiro".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
        )
        .unwrap();
        assert!(fragment.editable);
        assert!(fragment.content.contains(r#""command":"node""#));
        assert!(!fragment.content.contains("python"));
        assert!(!fragment.content.contains("shell-only"));

        let result = save_mcp_server_config_fragment_domain(
            &registry,
            "kiro".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
            r#"{"command":"deno"}"#.to_string(),
            fragment.revision,
            &app_config::AppConfig::default(),
        )
        .unwrap();
        let saved = std::fs::read_to_string(&config).unwrap();
        let shell_saved = std::fs::read_to_string(&shell_config).unwrap();

        assert!(result.backup_path.contains("kiro"));
        assert!(saved.contains(r#""command":"deno""#));
        assert!(saved.contains(r#""command":"python""#));
        assert!(!saved.contains(r#""command":"node""#));
        assert!(shell_saved.contains("\"command\":\"ruby\""));
        assert!(!shell_saved.contains("deno"));
    }

    #[test]
    fn github_copilot_declared_mcp_source_lists_reads_and_saves() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join(".copilot/mcp-config.json");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(
            &config,
            r#"{"mcpServers":{"demo":{"command":"node","args":["server"],"env":{"API_KEY":"secret"}},"other":{"command":"python"}}}"#,
        )
        .unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::github_copilot::create(tmp.path()), true);

        let sources = list_mcp_config_sources_domain(&registry, "github-copilot".to_string());
        let source = sources
            .iter()
            .find(|source| source.id == "mcp-config")
            .expect("expected GitHub Copilot MCP source");

        assert_eq!(source.state, McpDiagnosticState::Loaded);
        assert!(source.editable);
        assert_eq!(source.server_count, Some(2));
        assert_eq!(
            source.path.as_deref(),
            Some(config.to_string_lossy().as_ref())
        );
        assert_eq!(source.servers[0].env_keys, vec!["API_KEY".to_string()]);
        assert!(!format!("{sources:?}").contains("secret"));

        let fragment = read_mcp_server_config_fragment_domain(
            &registry,
            "github-copilot".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
        )
        .unwrap();
        assert!(fragment.editable);
        assert!(fragment.content.contains(r#""command":"node""#));
        assert!(fragment.content.contains("\"server\""));
        assert!(!fragment.content.contains("python"));

        let result = save_mcp_server_config_fragment_domain(
            &registry,
            "github-copilot".to_string(),
            "mcp-config".to_string(),
            "demo".to_string(),
            r#"{"command":"deno"}"#.to_string(),
            fragment.revision,
            &app_config::AppConfig::default(),
        )
        .unwrap();
        let saved = std::fs::read_to_string(&config).unwrap();

        assert!(result.backup_path.contains("github-copilot"));
        assert!(saved.contains(r#""command":"deno""#));
        assert!(saved.contains(r#""command":"python""#));
        assert!(!saved.contains(r#""command":"node""#));
    }

    #[test]
    fn mixed_client_mcp_edits_are_scoped_guarded_and_reversible() {
        use crate::domains::tools::{read_config_file_domain, save_config_file_domain};
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        for (adapter, desktop_path, client_path, source_id, settings_id, original) in [
            (
                crate::adapters::qoder::create(home),
                ".qoder/mcp.json",
                ".qoder/settings.json",
                "qoder-cli-mcp",
                "ordinary-settings",
                r#"{
  // private settings
  "mcp":{"lazyLoad":true}, "ui":{"theme":"dark"},
  "mcpServers":{"same":{"command":"echo","args":["before"],"disabled":false,"env":{"FLAG":"private-value"}},},
}"#,
            ),
            (
                crate::adapters::qoder_cn::create(home),
                ".qoder-cn/mcp.json",
                ".qoder-cn/settings.json",
                "qoder-cli-mcp",
                "ordinary-settings",
                r#"{
  // private settings
  "mcp":{"lazyLoad":true}, "ui":{"theme":"dark"},
  "mcpServers":{"same":{"command":"echo","args":["before"],"disabled":false,"env":{"FLAG":"private-value"}},},
}"#,
            ),
            (
                crate::adapters::trae::create(home),
                "Library/Application Support/Trae/User/mcp.json",
                ".trae/traecli.toml",
                "trae-cli-mcp",
                "trae-cli-config",
                r#"# private settings
trae_chat_inline_images = true
[mcp_servers.same]
command = "/usr/bin/false"
args = ["before"]
enabled = false
[mcp_servers.same.env]
FLAG = "private-value"
"#,
            ),
            (
                crate::adapters::cursor::create(home),
                ".cursor/mcp.json",
                ".grok/config.toml",
                "grok-tui-mcp",
                "grok-tui-config",
                r#"# private settings
disabled_mcp_servers = ["same"]
[mcp_servers.same]
command = "/usr/bin/true"
args = ["before"]
enabled = true
[mcp_servers.same.env]
FLAG = "private-value"

[compat.cursor]
skills = true # keep
"#,
            ),
        ] {
            let id = adapter.id().to_owned();
            let registry = ToolRegistry::for_config_test(adapter, true);
            let config = app_config::AppConfig::default();
            let desktop = home.join(desktop_path);
            let path = home.join(client_path);
            for p in [&desktop, &path] {
                fs::create_dir_all(p.parent().unwrap()).unwrap();
            }
            let other = if id == "trae" {
                r#"{"mcpServers":{"same":{"command":"desktop"}},"servers":{"same":{"command":"launcher"}}}"#
            } else {
                r#"{"mcpServers":{"same":{"command":"desktop"}}}"#
            };
            fs::write(&desktop, other).unwrap();
            fs::write(&path, original).unwrap();
            let list = || list_mcp_config_sources_for_config_domain(&registry, id.clone(), &config);
            let open = || {
                read_mcp_server_config_fragment_domain(
                    &registry,
                    id.clone(),
                    source_id.into(),
                    "same".into(),
                )
                .unwrap()
            };
            let save = |body: String, revision| {
                save_mcp_server_config_fragment_domain(
                    &registry,
                    id.clone(),
                    source_id.into(),
                    "same".into(),
                    body,
                    revision,
                    &config,
                )
            };
            let sources = list();
            assert_eq!(sources.len(), if id == "trae" { 3 } else { 2 });
            assert!(sources
                .iter()
                .all(|s| s.editable && s.server_count == Some(1)));
            assert!(!serde_json::to_string(&sources)
                .unwrap()
                .contains("private-value"));
            assert_eq!(
                sources.iter().find(|s| s.id == source_id).unwrap().servers[0].enabled,
                matches!(id.as_str(), "qoder" | "qoder-cn")
            );
            let entry = open();
            assert!(!entry.content.contains("private settings"));
            assert!(save(
                format!("{}\n[extra]", entry.content),
                entry.revision.clone()
            )
            .is_err());
            if id == "trae" {
                for invalid in ["url='https://example.invalid'", "args=[1]", "enabled=1"] {
                    let body = format!("[mcp_servers.same]\ncommand='x'\n{invalid}");
                    assert!(save(body, entry.revision.clone()).is_err());
                    assert_eq!(fs::read_to_string(&path).unwrap(), original);
                }
            }
            let external = original.replace("private settings", "other settings");
            fs::write(&path, &external).unwrap();
            let file = read_config_file_domain(&registry, id.clone(), settings_id.into()).unwrap();
            let change = |s: &str| {
                s.replace("before", "after")
                    .replace("\"disabled\":false", "\"disabled\":true")
            };
            let saved = save(change(&entry.content), entry.revision.clone()).unwrap();
            assert!(!open().content.contains("before"));
            assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), external);
            let expected = change(&external);
            assert_eq!(fs::read_to_string(&path).unwrap(), expected);
            assert_eq!(
                save(entry.content.clone(), entry.revision).unwrap_err(),
                STALE_EDIT
            );
            assert_eq!(
                save_config_file_domain(
                    &registry,
                    id.clone(),
                    settings_id.into(),
                    file.content,
                    file.revision,
                    &config
                )
                .unwrap_err(),
                STALE_EDIT
            );
            let restored = save(entry.content, saved.revision).unwrap();
            assert_eq!(fs::read_to_string(restored.backup_path).unwrap(), expected);
            assert_eq!(fs::read_to_string(&path).unwrap(), external);
            assert_eq!(fs::read_to_string(&desktop).unwrap(), other);
            fs::write(&desktop, "{").unwrap();
            let diagnostics = get_mcp_diagnostics_for_config_domain(&registry, id, &config);
            assert_eq!(diagnostics.servers.len(), 1);
        }
    }

    #[test]
    fn pi_agent_edits_native_entry_without_packages_or_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".pi/agent");
        let path = dir.join("mcp.json");
        let registry =
            ToolRegistry::for_config_test(crate::adapters::pi_agent::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        let list =
            || list_mcp_config_sources_for_config_domain(&registry, "pi-agent".into(), &config);
        let read = || {
            read_mcp_server_config_fragment_domain(
                &registry,
                "pi".into(),
                "pi-mcp-config".into(),
                "localprobe".into(),
            )
        };
        let save = |fragment: &str, revision| {
            save_mcp_server_config_fragment_domain(
                &registry,
                "pi_agent".into(),
                "pi-mcp-config".into(),
                "localprobe".into(),
                fragment.into(),
                revision,
                &config,
            )
        };
        let missing = list();
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].state, McpDiagnosticState::Missing);
        assert!(!missing[0].editable);
        assert!(save("{}", None).is_err());
        assert!(!path.exists());

        fs::create_dir_all(&dir).unwrap();
        let original =
            r#"{"command":"node","args":["mock.mjs","before"],"env":{"FLAG":"private-value"}}"#;
        let next = original.replace("before", "after");
        let source = format!(
            r#"{{"mcpServers":{{"localprobe":{original},"other":{{"url":"https://example.invalid/path?x=hidden","enabled":false}}}},"servers":{{"ignored":{{}}}},"extra": 0.1234567890123456789}}"#
        );
        fs::write(&path, &source).unwrap();
        let sources = list();
        assert_eq!(sources.len(), 1);
        assert!(sources[0].editable);
        assert_eq!(sources[0].server_count, Some(2));
        let summary = serde_json::to_string(&sources).unwrap();
        assert!(
            !summary.contains("private-value")
                && !summary.contains("hidden")
                && !summary.contains("mock.mjs")
        );
        let remote = sources[0]
            .servers
            .iter()
            .find(|s| s.name == "other")
            .unwrap();
        assert_eq!(remote.server_type, "streamable-http");
        let opened = read().unwrap();
        assert!(opened.editable && opened.revision.is_some());
        assert_eq!(opened.content, original);
        assert!(save(&next, None).is_err());
        for bad in [
            r#"{"command":"node",}"#,
            "[]",
            "{}",
            r#"{"command":"a","command":"b"}"#,
            r#"{"command":"node","env":{"flag":123}}"#,
            r#"{"command":"node","args":[2]}"#,
            r#"{"url":"ftp://example.invalid"}"#,
            r#"{"type":"sse","url":"https://example.invalid"}"#,
        ] {
            assert!(save(bad, opened.revision.clone()).is_err());
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
        let external = source.replace("hidden", "changed");
        fs::write(&path, &external).unwrap();
        let saved = save(&next, opened.revision.clone()).unwrap();
        assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), external);
        let expected = external.replace(original, &next);
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        assert_eq!(read().unwrap().content, next);
        assert_eq!(save(original, opened.revision).unwrap_err(), STALE_EDIT);
        let restored = save(original, saved.revision).unwrap();
        assert_eq!(fs::read_to_string(restored.backup_path).unwrap(), expected);
        assert_eq!(fs::read_to_string(&path).unwrap(), external);
        assert!(!dir.join("settings.json").exists());

        for invalid in [
            r#"{"mcpServers":{"localprobe":{},"localprobe":{}}}"#,
            r#"{/*invalid*/"mcpServers":{}}"#,
        ] {
            fs::write(&path, invalid).unwrap();
            assert_eq!(list()[0].state, McpDiagnosticState::Malformed);
            assert!(read().is_err());
        }
    }

    #[test]
    fn pi_agent_custom_path_retains_native_validation_redaction_and_exact_replacement() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("selected.json");
        let fragment = r#"{"command":"/private/bin/node","args":["private-argument"]}"#;
        let raw = format!(r#"{{"extra": 1.0000, "mcpServers":{{"demo":{fragment}}}}}"#);
        fs::write(&path, &raw).unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::pi_agent::create(tmp.path()), true);
        let mut config = app_config::AppConfig::default();
        config
            .tool_capability_overrides
            .entry("pi-agent".into())
            .or_default()
            .custom_mcp_config_path = Some(path.to_string_lossy().into_owned());
        let sources = list_mcp_config_sources_for_config_domain(&registry, "pi".into(), &config);
        assert_eq!(sources.len(), 1);
        let source = &sources[0];
        assert_eq!(source.path.as_deref(), path.to_str());
        assert_eq!(source.servers[0].command.as_deref(), Some("node"));
        assert!(source.servers[0].args.is_empty());
        let diagnostics =
            get_mcp_diagnostics_for_config_domain(&registry, "pi-agent".into(), &config);
        assert!(diagnostics.servers[0].args.is_empty());
        let opened = read_mcp_server_config_fragment_for_config_domain(
            &registry,
            "pi-agent".into(),
            source.id.clone(),
            "demo".into(),
            &config,
        )
        .unwrap();
        assert_eq!(opened.content, fragment);
        let save = |body: &str| {
            save_mcp_server_config_fragment_domain(
                &registry,
                "pi-agent".into(),
                source.id.clone(),
                "demo".into(),
                body.into(),
                opened.revision.clone(),
                &config,
            )
        };
        assert!(save("{}").is_err());
        let next = r#"{"command":"deno"}"#;
        save(next).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            raw.replace(fragment, next)
        );
        assert_eq!(save(next).unwrap_err(), STALE_EDIT);
        assert!(!tmp.path().join(".pi/agent/mcp.json").exists());
    }

    #[test]
    fn pi_agent_keeps_extension_only_source_separate_and_read_only() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".pi/agent");
        let shared = tmp.path().join(".config/mcp/mcp.json");
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(shared.parent().unwrap()).unwrap();
        let body = r#"{"mcpServers":{"same":{"command":"shared","args":["private-arg"]}}}"#;
        fs::write(&shared, body).unwrap();
        fs::write(dir.join("mcp.json"), body.replace("shared", "native")).unwrap();
        let registry =
            ToolRegistry::for_config_test(crate::adapters::pi_agent::create(tmp.path()), true);
        let config = app_config::AppConfig::default();
        let list =
            || list_mcp_config_sources_for_config_domain(&registry, "pi-agent".into(), &config);
        for settings in [
            "{",
            r#"{"packages":["npm:not-pi-mcp-adapter"]}"#,
            r#"{"packages":[]}"#,
        ] {
            fs::write(dir.join("settings.json"), settings).unwrap();
            assert_eq!(list().len(), 1);
            assert!(list()[0].editable);
        }
        for settings in [
            r#"{"packages":[{"source":"npm:pi-mcp-adapter"}]}"#,
            r#"{"packages":["npm:pi-mcp-adapter@1.0.0"]}"#,
        ] {
            fs::write(dir.join("settings.json"), settings).unwrap();
            let sources = list();
            assert_eq!(sources.len(), 2);
            for (id, command, editable) in [
                ("pi-mcp-config", "native", true),
                ("shared-mcp-config", "shared", false),
            ] {
                let entry = sources.iter().find(|s| s.id == id).unwrap();
                assert_eq!(entry.editable, editable);
                assert!(entry.servers[0].args.is_empty());
                let detail = read_mcp_server_config_fragment_domain(
                    &registry,
                    "pi-agent".into(),
                    id.into(),
                    "same".into(),
                )
                .unwrap();
                assert_eq!(detail.editable, editable);
                assert!(detail.content.contains(command));
            }
        }
        assert!(save_mcp_server_config_fragment_domain(
            &registry,
            "pi-agent".into(),
            "shared-mcp-config".into(),
            "same".into(),
            "{}".into(),
            None,
            &config
        )
        .is_err());
        assert_eq!(fs::read_to_string(&shared).unwrap(), body);
        fs::write(
            &shared,
            r#"{"mcpServers":{"valid":{"command":"echo"},"bad":123}}"#,
        )
        .unwrap();
        let shared_source = || {
            list()
                .into_iter()
                .find(|s| s.id == "shared-mcp-config")
                .unwrap()
        };
        let mixed = shared_source();
        assert!(mixed.has_warnings);
        assert_eq!(mixed.server_count, Some(1));
        assert_eq!(mixed.servers[0].name, "valid");
        for invalid in [
            "[]",
            r#"{"mcpServers":[]}"#,
            r#"{"mcpServers":{"bad":123}}"#,
        ] {
            fs::write(&shared, invalid).unwrap();
            assert_eq!(shared_source().state, McpDiagnosticState::Malformed);
        }
        fs::write(&shared, "{").unwrap();
        let diagnostics =
            get_mcp_diagnostics_for_config_domain(&registry, "pi-agent".into(), &config);
        assert_eq!(diagnostics.servers.len(), 1);
        assert_eq!(diagnostics.servers[0].name, "same");
    }

    #[test]
    fn read_server_fragment_returns_selected_server_only() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("mcp.json");
        std::fs::write(
            &config,
            r#"{"mcpServers":{"demo":{"command":"node"},"other":{"command":"python"}}}"#,
        )
        .unwrap();
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::Writable,
            source_path: config.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Ok(vec![server()]),
        });

        let fragment = read_mcp_server_config_fragment_domain(
            &registry,
            "mcp-test".to_string(),
            "mcp".to_string(),
            "demo".to_string(),
        )
        .unwrap();

        assert_eq!(fragment.server_name, "demo");
        assert!(fragment.content.contains(r#""command":"node""#));
        assert!(!fragment.content.contains("mcpServers"));
        assert!(!fragment.content.contains("python"));
    }

    #[test]
    fn read_server_fragment_supports_top_level_mcp_hash_source() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("opencode.json");
        std::fs::write(
            &config,
            r#"{"mcp":{"demo":{"command":"node"},"other":{"command":"python"}}}"#,
        )
        .unwrap();
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::Writable,
            source_path: format!("{}#mcp", config.to_string_lossy()),
            format: ToolCapabilityFormat::Json,
            result: Ok(vec![server()]),
        });

        let fragment = read_mcp_server_config_fragment_domain(
            &registry,
            "mcp-test".to_string(),
            "mcp".to_string(),
            "demo".to_string(),
        )
        .unwrap();

        assert_eq!(fragment.server_name, "demo");
        assert!(fragment.content.contains(r#""command":"node""#));
        assert!(!fragment.content.contains("\"mcp\""));
        assert!(!fragment.content.contains("python"));
    }

    #[test]
    fn mainstream_tools_keep_source_text_and_reject_stale_entries() {
        let home = tempfile::tempdir().unwrap();
        let config = app_config::AppConfig::default();
        for (adapter, relative, original) in [
            (
                Box::new(crate::adapters::claude_code::ClaudeCodeAdapter::new(home.path().into())) as Box<dyn ToolAdapter>,
                ".claude.json",
                "{\n  \"z\": 1,\n  \"mcpServers\": {\n    \"demo\": { \"command\": \"node\" }\n  },\n  \"a\": 2\n}\n",
            ),
            (
                Box::new(crate::adapters::codex::CodexAdapter::new(home.path().into())) as Box<dyn ToolAdapter>,
                ".codex/config.toml",
                "# keep\nz = 1\n\n[mcp_servers.demo]\ncommand = \"node\" # entry\n\n# keep too\n[a]\nb = 2\n",
            ),
            (
                crate::adapters::hermes_agent::create(home.path()),
                ".hermes/config.yaml",
                "# keep\nz: 1\nmcp_servers:\n  demo:\n    command: node # entry\n# keep too\na: 2\n",
            ),
        ] {
            let path = home.path().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, original).unwrap();
            let id = adapter.id().to_string();
            let registry = ToolRegistry::for_config_test(adapter, true);
            let read = || {
                read_mcp_server_config_fragment_for_config_domain(
                    &registry, id.clone(), "mcp-config".into(), "demo".into(), &config,
                )
                .unwrap()
            };
            let save = |content: String, revision| {
                save_mcp_server_config_fragment_domain(
                    &registry, id.clone(), "mcp-config".into(), "demo".into(), content, revision, &config,
                )
            };
            let first = read();
            let edited = first.content.replace("node", "deno");
            // The selected entry changed outside Modus.
            let external = original.replace("node", "bun");
            fs::write(&path, &external).unwrap();
            assert_eq!(save(edited.clone(), first.revision.clone()).unwrap_err(), STALE_EDIT, "{id}");
            assert_eq!(save(edited.clone(), None).unwrap_err(), STALE_EDIT, "{id}");
            assert_eq!(fs::read_to_string(&path).unwrap(), external);
            // Changes elsewhere in the file are merged.
            let sibling = original.replacen('1', "3", 1);
            fs::write(&path, &sibling).unwrap();
            let saved = save(edited, first.revision).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), sibling.replace("node", "deno"));
            assert_eq!(fs::read_to_string(saved.backup_path).unwrap(), sibling);
            assert_eq!(saved.revision, read().revision, "{id}");
        }
    }

    #[test]
    fn repeated_saves_write_a_trailing_comment_once() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".codex/config.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[mcp_servers.demo]\ncommand = \"node\"\n").unwrap();
        let adapter = crate::adapters::codex::CodexAdapter::new(home.path().into());
        let registry = ToolRegistry::for_config_test(Box::new(adapter), true);
        let config = app_config::AppConfig::default();
        let opened = read_mcp_server_config_fragment_for_config_domain(
            &registry, "codex".into(), "mcp-config".into(), "demo".into(), &config,
        )
        .unwrap();
        let save = |content: String, revision| {
            save_mcp_server_config_fragment_domain(
                &registry, "codex".into(), "mcp-config".into(), "demo".into(), content, revision, &config,
            )
            .unwrap()
        };
        let first = save(format!("{}# note\n", opened.content), opened.revision);
        save(first.content.replace("node", "deno"), first.revision);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "[mcp_servers.demo]\ncommand = \"deno\"\n# note\n"
        );
    }

    #[test]
    fn identical_entry_in_a_new_section_is_not_overwritten() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".claude.json");
        let adapter = crate::adapters::claude_code::ClaudeCodeAdapter::new(home.path().into());
        let registry = ToolRegistry::for_config_test(Box::new(adapter), true);
        let config = app_config::AppConfig::default();
        fs::write(&path, r#"{"mcp_servers":{"demo":{"command":"node"}}}"#).unwrap();
        let opened = read_mcp_server_config_fragment_for_config_domain(
            &registry, "claude-code".into(), "mcp-config".into(), "demo".into(), &config,
        )
        .unwrap();
        let changed = r#"{"mcp_servers":{"demo":{"command":"node"}},"mcpServers":{"demo":{"command":"node"}}}"#;
        fs::write(&path, changed).unwrap();
        let error = save_mcp_server_config_fragment_domain(
            &registry, "claude-code".into(), "mcp-config".into(), "demo".into(),
            r#"{"command":"deno"}"#.into(), opened.revision, &config,
        )
        .unwrap_err();
        assert_eq!(error, STALE_EDIT);
        assert_eq!(fs::read_to_string(&path).unwrap(), changed);
    }

    #[test]
    fn inactive_tool_cannot_save_mcp_fragment() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(".kiro/settings/mcp.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = r#"{"mcpServers":{"demo":{"command":"node"}}}"#;
        fs::write(&path, original).unwrap();

        for (detected, enabled) in [(true, false), (false, true)] {
            let registry = ToolRegistry::for_config_test(crate::adapters::kiro::create(home.path()), detected);
            let mut config = app_config::AppConfig::default();
            config.initialized = true;
            if enabled {
                config.managed_tools.push("kiro".into());
            }
            let error = save_mcp_server_config_fragment_domain(
                &registry, "kiro".into(), "mcp-config".into(), "demo".into(),
                r#"{"command":"deno"}"#.into(), None, &config,
            ).unwrap_err();
            assert!(error.contains("not enabled for management"));
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
    }

    #[test]
    fn save_server_fragment_validates_backs_up_and_replaces_only_selected_server() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("mcp.json");
        std::fs::write(
            &config,
            r#"{"mcpServers":{"demo":{"command":"node"},"other":{"command":"python"}}}"#,
        )
        .unwrap();
        let registry = test_registry(McpTestAdapter {
            access: ToolCapabilityAccess::Writable,
            source_path: config.to_string_lossy().to_string(),
            format: ToolCapabilityFormat::Json,
            result: Ok(vec![server()]),
        });

        let fragment = read_mcp_server_config_fragment_domain(
            &registry,
            "mcp-test".into(),
            "mcp".into(),
            "demo".into(),
        )
        .unwrap();
        let result = save_mcp_server_config_fragment_domain(
            &registry,
            "mcp-test".to_string(),
            "mcp".to_string(),
            "demo".to_string(),
            r#"{"command":"deno"}"#.to_string(),
            fragment.revision,
            &app_config::AppConfig::default(),
        )
        .unwrap();
        let saved = std::fs::read_to_string(&config).unwrap();

        assert!(result.backup_path.contains("mcp-config"));
        assert!(std::path::Path::new(&result.backup_path).exists());
        assert!(saved.contains(r#""command":"deno""#));
        assert!(saved.contains(r#""command":"python""#));
        assert!(!saved.contains(r#""command":"node""#));
    }
}
