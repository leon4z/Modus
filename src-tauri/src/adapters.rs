// Purpose: Tool adapter registry root and compatibility export surface.

#[path = "adapters/antigravity_2.rs"]
pub mod antigravity_2;
#[path = "adapters/deepseek_harness.rs"]
pub mod deepseek_harness;
#[path = "adapters/claude_code.rs"]
pub mod claude_code;
#[path = "adapters/codex.rs"]
pub mod codex;
#[path = "adapters/openclaw.rs"]
pub mod openclaw;

#[path = "adapters/codebuddy.rs"]
pub mod codebuddy;
#[path = "adapters/continue.rs"]
pub mod continue_adapter;
#[path = "adapters/cursor.rs"]
pub mod cursor;
#[path = "adapters/github_copilot.rs"]
pub mod github_copilot;
#[path = "adapters/goose.rs"]
pub mod goose;
#[path = "adapters/hermes_agent.rs"]
pub mod hermes_agent;
#[path = "adapters/kiro.rs"]
pub mod kiro;
#[path = "adapters/kimi_code.rs"]
pub mod kimi_code;
#[path = "adapters/minimax_code.rs"]
pub mod minimax_code;
#[path = "adapters/opencode.rs"]
pub mod opencode;
#[path = "adapters/openhands.rs"]
pub mod openhands;
#[path = "adapters/pi_agent.rs"]
pub mod pi_agent;
#[path = "adapters/qoder.rs"]
pub mod qoder;
#[path = "adapters/qoder_cn.rs"]
pub mod qoder_cn;
#[path = "adapters/trae.rs"]
pub mod trae;
#[path = "adapters/trae_cn.rs"]
pub mod trae_cn;
#[path = "adapters/windsurf.rs"]
pub mod windsurf;
#[path = "adapters/workbuddy.rs"]
pub mod workbuddy;
#[path = "adapters/workbuddy_ai.rs"]
pub mod workbuddy_ai;
#[path = "adapters/zcode.rs"]
pub mod zcode;

// Compatibility exports keep existing domain imports stable during the shared
// support migration. Remove them once consumers import the platform/scenario
// owners directly.
#[allow(unused_imports)]
pub use crate::platform::tool_adapters::{
    adapter_can_manage_global_rule_target, adapter_can_write_path,
    adapter_has_default_global_rule_file_target, declared as declared_tool, ToolAdapter,
    ToolPresence,
};
pub(crate) use crate::platform::tool_capabilities::capability_matches_eligible_global_rule_target;
#[allow(unused_imports)]
pub use crate::platform::tool_capabilities::rule_sources::{
    can_write_rule_path_for_adapter, discover_rule_sources_for_adapter,
    rule_capabilities_matching_path_for_adapter,
};
#[allow(unused_imports)]
pub use crate::platform::tool_capabilities::{
    capability_declared_source_path, capability_existing_source_file,
    capability_is_eligible_global_rule_target, capability_projections, directory_capability,
    effective_capabilities, get_file_modified, rule_sources, skills, tool_capability, RuleFormat,
    RuleSource, ToolCapability, ToolCapabilityAccess, ToolCapabilityAction,
    ToolCapabilityActionEvidence, ToolCapabilityFormat, ToolCapabilityKind, ToolCapabilityScope,
    ToolCapabilitySourceConfidence, ToolCapabilitySourceKind, ToolCapabilitySupportingSource,
    ToolCapabilitySupportingSourceRole, ToolSourceDiagnosticState,
};
#[cfg(test)]
pub use crate::scenario::dev_tool;

use crate::platform::tool_adapters::members::{member_address, split_member};
use crate::platform::tool_adapters::{Folders, MacAppInventory};
#[cfg(test)]
use crate::platform::tool_adapters::{AgentFolder, Member};
use crate::platform::tool_capabilities::capability_source_is_directory;
use crate::platform::tool_catalog::{availability, registry as tool_catalog_registry};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimaryConfigHealth {
    Unknown,
    Ok,
    Missing,
    Unreadable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedTool {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub config_dir: String,
    #[serde(default)]
    pub folders: Vec<ToolFolder>,
    #[serde(default)]
    pub primary_config_dir: String,
    #[serde(default = "default_primary_config_health")]
    pub primary_config_health: PrimaryConfigHealth,
    pub skills_dir: String,
    #[serde(default = "default_primary_config_health")]
    pub primary_skills_health: PrimaryConfigHealth,
    #[serde(default = "default_primary_config_health")]
    pub rule_directory_health: PrimaryConfigHealth,
    #[serde(default = "default_primary_config_health")]
    pub global_rule_file_health: PrimaryConfigHealth,
    #[serde(default = "default_primary_config_health")]
    pub mcp_config_health: PrimaryConfigHealth,
    #[serde(default = "default_primary_config_health")]
    pub tool_config_health: PrimaryConfigHealth,
    pub detected: bool,
    #[serde(default)]
    pub presence_app_detected: bool,
    #[serde(default)]
    pub presence_ide_detected: bool,
    #[serde(default)]
    pub presence_cli_detected: bool,
    #[serde(default)]
    pub presence_label: String,
    pub rule_sources: Vec<RuleSource>,
    pub supports_generic_skills: bool,
    #[serde(default)]
    pub certified_global_rule_target: String,
    #[serde(default)]
    pub certified_shared_skill_direct_read: bool,
    pub read_paths: Vec<String>,
    pub managed_anchor: String,
    pub allow_external_generic_symlink: bool,
    pub capabilities: Vec<ToolCapability>,
}

/// One of the helpers inside an agent, as the pages and the command line name it.
#[derive(Debug, Clone, Serialize)]
pub struct AgentMember {
    /// What to pass instead of an agent id to work on this member alone.
    pub address: String,
    pub agent: String,
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_agent: bool,
    pub root: PathBuf,
    pub rule_file: PathBuf,
    pub skills_dir: PathBuf,
    /// Its Skills are really those of another member, so they are only changed there.
    pub linked: bool,
    /// It has MCP servers, plugins, hooks and a configuration file of its own. Otherwise they are
    /// those of the agent, for all its members.
    pub own_settings: bool,
    /// Its settings are really those of another member.
    pub settings_linked: bool,
    /// The settings of the agent name the only Skills this member may use. Modus leaves that list alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only_skills: Option<Vec<String>>,
}

/// A folder of a built-in agent that Settings can move.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFolder {
    pub default_path: String,
    pub path: String,
    /// The clients that use it. Empty when every client shares one folder.
    pub clients: Vec<String>,
    /// The chosen folder is gone. A missing default only means the agent was never opened.
    pub missing: bool,
}

fn default_primary_config_health() -> PrimaryConfigHealth {
    PrimaryConfigHealth::Unknown
}

pub struct ToolRegistry {
    adapters: Vec<Box<dyn ToolAdapter>>,
    mac_app_directories: Vec<PathBuf>,
    /// The agent itself while one of its members stands in for it.
    aside: Option<Box<dyn ToolAdapter>>,
    /// Stands for one member alone, see `of`.
    for_member: bool,
}

/// The registry with one member in the place of its agent, until this is dropped. Everything that
/// works on an agent then works on the member, and cannot reach the files of the others.
pub struct Focus<'a> {
    registry: &'a mut ToolRegistry,
    index: Option<usize>,
}

impl std::ops::Deref for Focus<'_> {
    type Target = ToolRegistry;
    fn deref(&self) -> &ToolRegistry {
        self.registry
    }
}

impl Drop for Focus<'_> {
    fn drop(&mut self) {
        if let (Some(index), Some(agent)) = (self.index, self.registry.aside.take()) {
            self.registry.adapters[index] = agent;
        }
    }
}

/// The registry as one member needs it, for what does not have to change the registry itself.
pub struct Seen<'a> {
    all: &'a ToolRegistry,
    alone: Option<(ToolRegistry, AgentMember)>,
    agent: String,
}

impl Seen<'_> {
    /// The id to use with this registry.
    pub fn agent(&self) -> &str {
        &self.agent
    }

    /// Nothing when this is the agent itself.
    pub fn member(&self) -> Option<&AgentMember> {
        self.alone.as_ref().map(|(_, member)| member)
    }
}

impl std::ops::Deref for Seen<'_> {
    type Target = ToolRegistry;
    fn deref(&self) -> &ToolRegistry {
        self.alone.as_ref().map_or(self.all, |(alone, _)| alone)
    }
}

fn without_chosen_rule_files(config: &crate::platform::config::AppConfig) -> crate::platform::config::AppConfig {
    let mut config = config.clone();
    for overrides in config.tool_capability_overrides.values_mut() {
        overrides.custom_global_rule_target = None;
    }
    config
}

fn same_place(one: &Path, other: &Path) -> bool {
    one == other || one.canonicalize().is_ok_and(|one| other.canonicalize().is_ok_and(|other| one == other))
}

/// Lightweight (tool_id, skills_dir) pair used by the scenario-runner
/// to enumerate dev tool skill directories without holding a registry borrow.
#[derive(Debug, Clone)]
pub struct ToolSkillsLocation {
    pub tool_id: String,
    pub skills_dir: PathBuf,
}

fn capability_path_string(capability: &ToolCapability) -> Option<String> {
    capability_declared_source_path(capability).map(|path| path.to_string_lossy().to_string())
}

fn skill_capability_projections(
    adapter_id: &str,
    capabilities: &[ToolCapability],
) -> Vec<capability_projections::ToolCapabilityProjection> {
    capability_projections::project_capabilities(
        adapter_id,
        capability_projections::ToolCapabilityModule::Skills,
        capabilities,
    )
}

fn certified_global_rule_target_path(adapter_id: &str, capabilities: &[ToolCapability]) -> String {
    capability_projections::project_capabilities(
        adapter_id,
        capability_projections::ToolCapabilityModule::Rules,
        capabilities,
    )
    .into_iter()
    .find(|projection| {
        if projection.source_role
            != capability_projections::ToolCapabilitySourceRole::RuleGlobalTarget
            || !projection.allows(&capability_projections::ToolCapabilityAction::Inject)
        {
            return false;
        }
        let Some(source) = capability_declared_source_path(&projection.evidence) else {
            return false;
        };
        !capability_source_is_directory(&projection.evidence, &source)
    })
    .and_then(|projection| capability_path_string(&projection.evidence))
    .unwrap_or_default()
}

fn has_user_configured_rule_source(adapter_id: &str, capabilities: &[ToolCapability]) -> bool {
    capability_projections::project_capabilities(
        adapter_id,
        capability_projections::ToolCapabilityModule::Rules,
        capabilities,
    )
    .into_iter()
    .any(|projection| {
        projection.source_role
            == capability_projections::ToolCapabilitySourceRole::RuleNativeFileSource
            && projection.exclusion_reason.is_none()
            && projection.evidence.source_confidence
                == ToolCapabilitySourceConfidence::UserConfigured
    })
}

fn detected_rule_sources(
    adapter: &dyn ToolAdapter,
    base_capabilities: &[ToolCapability],
    effective_capabilities: &[ToolCapability],
    protected: &availability::ProtectedSources,
) -> Vec<RuleSource> {
    if tool_catalog_registry::is_trae_desktop(adapter.id())
        || !protected.is_empty()
        || has_user_configured_rule_source(adapter.id(), effective_capabilities)
    {
        return rule_sources::discover_rule_sources_with_policy(
            adapter.id(),
            effective_capabilities,
            protected,
        )
        .unwrap_or_default();
    }
    let mut sources = adapter.read_rules().unwrap_or_else(|_| {
        rule_sources::discover_rule_sources_with_policy(adapter.id(), base_capabilities, protected)
            .unwrap_or_default()
    });
    // The adapter knows only its own files, not the one chosen in Settings.
    let chosen: Vec<_> = effective_capabilities
        .iter()
        .filter(|capability| capability.id == effective_capabilities::CUSTOM_GLOBAL_RULE_FILE)
        .cloned()
        .collect();
    let chosen =
        rule_sources::discover_rule_sources_with_policy(adapter.id(), &chosen, protected);
    for source in chosen.unwrap_or_default() {
        if !sources.iter().any(|known| known.path == source.path) {
            sources.push(source);
        }
    }
    sources
}

fn first_skill_projection_path(
    projections: &[capability_projections::ToolCapabilityProjection],
    source_role: capability_projections::ToolCapabilitySourceRole,
    action: capability_projections::ToolCapabilityAction,
) -> Option<String> {
    projections
        .iter()
        .find(|projection| projection.source_role == source_role && projection.allows(&action))
        .and_then(|projection| capability_path_string(&projection.evidence))
}

fn compatibility_skill_read_paths(
    projections: &[capability_projections::ToolCapabilityProjection],
) -> Vec<String> {
    let mut paths = vec![];
    for role in [
        capability_projections::ToolCapabilitySourceRole::SkillToolDirectory,
        capability_projections::ToolCapabilitySourceRole::SkillCompoundSource,
        capability_projections::ToolCapabilitySourceRole::SkillSharedSource,
    ] {
        if let Some(path) = first_skill_projection_path(
            projections,
            role,
            capability_projections::ToolCapabilityAction::View,
        ) {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

fn declared_market_adapters(home: &std::path::Path) -> Vec<Box<dyn ToolAdapter>> {
    vec![
        cursor::create(home),
        qoder::create(home),
        qoder_cn::create(home),
        opencode::create(home),
        codebuddy::create(home),
        workbuddy::create(home),
        workbuddy_ai::create(home),
        hermes_agent::create(home),
        kiro::create(home),
        kimi_code::create(home),
        minimax_code::create(home),
        zcode::create(home),
        pi_agent::create(home),
        github_copilot::create(home),
        windsurf::create(home),
        antigravity_2::create(home),
        deepseek_harness::create(home),
        trae::create(home),
        trae_cn::create(home),
    ]
}

fn primary_config_health_for_path(path: &Path, detected: bool) -> PrimaryConfigHealth {
    if !detected {
        return PrimaryConfigHealth::Unknown;
    }
    if path.as_os_str().is_empty() {
        return PrimaryConfigHealth::Unknown;
    }
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => match std::fs::read_dir(&path) {
            Ok(_) => PrimaryConfigHealth::Ok,
            Err(_) => PrimaryConfigHealth::Unreadable,
        },
        Ok(_) => PrimaryConfigHealth::Unreadable,
        Err(error) if error.kind() == ErrorKind::NotFound => PrimaryConfigHealth::Missing,
        Err(_) => PrimaryConfigHealth::Unreadable,
    }
}

#[derive(Clone, Copy)]
enum SourcePathKind {
    Directory,
    File,
}

fn source_path_health_for_path(
    path: &Path,
    detected: bool,
    kind: SourcePathKind,
) -> PrimaryConfigHealth {
    if !detected || path.as_os_str().is_empty() {
        return PrimaryConfigHealth::Unknown;
    }
    match std::fs::metadata(path) {
        Ok(metadata) => match kind {
            SourcePathKind::Directory if metadata.is_dir() => match std::fs::read_dir(path) {
                Ok(_) => PrimaryConfigHealth::Ok,
                Err(_) => PrimaryConfigHealth::Unreadable,
            },
            SourcePathKind::File if metadata.is_file() => match std::fs::File::open(path) {
                Ok(_) => PrimaryConfigHealth::Ok,
                Err(_) => PrimaryConfigHealth::Unreadable,
            },
            _ => PrimaryConfigHealth::Unreadable,
        },
        Err(error) if error.kind() == ErrorKind::NotFound => PrimaryConfigHealth::Missing,
        Err(_) => PrimaryConfigHealth::Unreadable,
    }
}

fn first_projection_source_health(
    adapter_id: &str,
    capabilities: &[ToolCapability],
    module: capability_projections::ToolCapabilityModule,
    roles: &[capability_projections::ToolCapabilitySourceRole],
    kind: SourcePathKind,
    detected: bool,
) -> PrimaryConfigHealth {
    let projection = capability_projections::project_capabilities(adapter_id, module, capabilities)
        .into_iter()
        .find(|projection| {
            if !roles.contains(&projection.source_role) || projection.exclusion_reason.is_some() {
                return false;
            }
            let Some(source) = capability_declared_source_path(&projection.evidence) else {
                return false;
            };
            match kind {
                SourcePathKind::Directory => {
                    capability_source_is_directory(&projection.evidence, &source)
                }
                SourcePathKind::File => {
                    !capability_source_is_directory(&projection.evidence, &source)
                }
            }
        });
    projection
        .and_then(|projection| capability_declared_source_path(&projection.evidence))
        .map(|path| source_path_health_for_path(&path, detected, kind))
        .unwrap_or(PrimaryConfigHealth::Unknown)
}

fn tool_capability_overrides_for_adapter<'a>(
    config: &'a crate::platform::config::AppConfig,
    adapter_id: &str,
) -> Option<&'a crate::platform::config::ToolCapabilityOverrides> {
    let canonical_tool_id =
        crate::platform::tool_catalog::normalization::canonical_tool_id(adapter_id);
    config
        .tool_capability_overrides
        .get(&canonical_tool_id)
        .or_else(|| config.tool_capability_overrides.get(adapter_id))
}

fn configured_source_path_health(
    source_path: Option<String>,
    detected: bool,
    kind: SourcePathKind,
    protected: &availability::ProtectedSources,
) -> Option<PrimaryConfigHealth> {
    source_path.map(PathBuf::from)
        .filter(|path| !protected.blocks(path, matches!(kind, SourcePathKind::Directory)))
        .map(|path| source_path_health_for_path(&path, detected, kind))
}

fn tool_folders(adapter: &dyn ToolAdapter, capabilities: &[ToolCapability]) -> Vec<ToolFolder> {
    let in_use = |path: &Path| {
        capabilities.iter().any(|capability| Path::new(&capability.source_path).starts_with(path))
    };
    let all = adapter.agent_folders().into_iter().enumerate();
    all.filter(|(_, folder)| folder.default.is_absolute())
        .filter(|(index, folder)| *index == 0 || folder.path != folder.default || in_use(&folder.path))
        .map(|(_, folder)| ToolFolder {
            missing: folder.path != folder.default && !folder.path.is_dir(),
            default_path: folder.default.to_string_lossy().into_owned(),
            path: folder.path.to_string_lossy().into_owned(),
            clients: folder.clients.iter().map(|client| client.to_string()).collect(),
        })
        .collect()
}

fn configured_rule_directory_health(
    overrides: Option<&crate::platform::config::ToolCapabilityOverrides>,
    detected: bool,
    protected: &availability::ProtectedSources,
) -> Option<PrimaryConfigHealth> {
    let overrides = overrides?;
    if overrides
        .normalized_rule_source_type()
        .unwrap_or("directory")
        != "directory"
    {
        return None;
    }
    configured_source_path_health(
        overrides.normalized_rule_source_path(),
        detected,
        SourcePathKind::Directory,
        protected,
    )
}

fn trimmed_custom_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.contains('*') {
        return None;
    }
    Some(trimmed.to_string())
}

fn custom_tool_is_configured(tool: &crate::platform::config::CustomTool) -> bool {
    [
        tool.rule_directory.as_str(),
        tool.global_rule_file.as_str(),
        tool.rule_file.as_str(),
        tool.skills_dir.as_str(),
        tool.mcp_config.as_str(),
        tool.tool_config.as_str(),
    ]
    .iter()
    .any(|value| trimmed_custom_value(value).is_some())
        || tool.shared_skill_direct_read
}

fn custom_tool_scoped_config(
    config: &crate::platform::config::AppConfig,
    canonical_tool_id: &str,
    tool: &crate::platform::config::CustomTool,
) -> crate::platform::config::AppConfig {
    let mut scoped = config.clone();
    scoped.tool_paths.insert(
        canonical_tool_id.to_string(),
        crate::platform::config::ToolPaths {
            config_dir: tool.config_dir.clone(),
            skills_dir: tool.skills_dir.clone(),
        },
    );
    let global_rule_file = trimmed_custom_value(&tool.global_rule_file)
        .or_else(|| trimmed_custom_value(&tool.rule_file));
    scoped.tool_capability_overrides.insert(
        canonical_tool_id.to_string(),
        crate::platform::config::ToolCapabilityOverrides {
            custom_rule_source_type: trimmed_custom_value(&tool.rule_directory)
                .map(|_| "directory".to_string()),
            custom_rule_source_path: trimmed_custom_value(&tool.rule_directory),
            custom_global_rule_target: global_rule_file,
            custom_mcp_config_path: trimmed_custom_value(&tool.mcp_config),
            custom_tool_config_path: trimmed_custom_value(&tool.tool_config),
            shared_skill_direct_read: tool.shared_skill_direct_read.then_some(true),
        },
    );
    scoped
}

fn detected_custom_tool(
    config: &crate::platform::config::AppConfig,
    tool: &crate::platform::config::CustomTool,
    builtin_ids: &HashSet<String>,
) -> Option<DetectedTool> {
    let canonical_tool_id =
        crate::platform::tool_catalog::normalization::canonical_tool_id(&tool.id);
    if canonical_tool_id.trim().is_empty()
        || !availability::is_available(&canonical_tool_id)
        || builtin_ids.contains(&canonical_tool_id)
        || !custom_tool_is_configured(tool)
    {
        return None;
    }

    let scoped_config = custom_tool_scoped_config(config, &canonical_tool_id, tool);
    let protected = availability::ProtectedSources::new(config);
    let detected = true;
    let capabilities = effective_capabilities::resolve_effective_capabilities(
        &canonical_tool_id,
        &[],
        &scoped_config,
    );
    let rule_sources =
        rule_sources::discover_rule_sources_for_adapter(&canonical_tool_id, &capabilities)
            .unwrap_or_default();
    let skill_projections = skill_capability_projections(&canonical_tool_id, &capabilities);
    let skills_dir = first_skill_projection_path(
        &skill_projections,
        capability_projections::ToolCapabilitySourceRole::SkillToolDirectory,
        capability_projections::ToolCapabilityAction::View,
    )
    .or_else(|| {
        first_skill_projection_path(
            &skill_projections,
            capability_projections::ToolCapabilitySourceRole::SkillCompoundSource,
            capability_projections::ToolCapabilityAction::View,
        )
    })
    .unwrap_or_default();
    let read_paths = compatibility_skill_read_paths(&skill_projections);
    let managed_anchor = first_skill_projection_path(
        &skill_projections,
        capability_projections::ToolCapabilitySourceRole::SkillToolDirectory,
        capability_projections::ToolCapabilityAction::Install,
    )
    .or_else(|| {
        first_skill_projection_path(
            &skill_projections,
            capability_projections::ToolCapabilitySourceRole::SkillCompoundSource,
            capability_projections::ToolCapabilityAction::Install,
        )
    })
    .unwrap_or_default();
    let supports_generic_skills = skill_projections.iter().any(|projection| {
        projection.source_role
            == capability_projections::ToolCapabilitySourceRole::SkillSharedSource
            && projection.allows(&capability_projections::ToolCapabilityAction::View)
    });
    let config_dir = available_path(tool.config_dir.trim().to_string(), &protected);
    let capability_overrides = scoped_config
        .tool_capability_overrides
        .get(&canonical_tool_id);

    Some(DetectedTool {
        id: canonical_tool_id,
        name: if tool.name.trim().is_empty() {
            tool.id.clone()
        } else {
            tool.name.trim().to_string()
        },
        icon: if tool.icon.trim().is_empty() {
            "wrench".to_string()
        } else {
            tool.icon.trim().to_string()
        },
        folders: vec![],
        primary_config_health: primary_config_health_for_path(
            &PathBuf::from(&config_dir),
            detected,
        ),
        config_dir: config_dir.clone(),
        primary_config_dir: config_dir,
        primary_skills_health: primary_config_health_for_path(
            &PathBuf::from(&skills_dir),
            detected,
        ),
        rule_directory_health: configured_rule_directory_health(capability_overrides, detected, &protected)
            .unwrap_or(PrimaryConfigHealth::Unknown),
        global_rule_file_health: configured_source_path_health(
            capability_overrides.and_then(|overrides| overrides.normalized_global_rule_target()),
            detected,
            SourcePathKind::File,
            &protected,
        )
        .unwrap_or(PrimaryConfigHealth::Unknown),
        mcp_config_health: configured_source_path_health(
            capability_overrides.and_then(|overrides| overrides.normalized_mcp_config_path()),
            detected,
            SourcePathKind::File,
            &protected,
        )
        .unwrap_or(PrimaryConfigHealth::Unknown),
        tool_config_health: configured_source_path_health(
            capability_overrides.and_then(|overrides| overrides.normalized_tool_config_path()),
            detected,
            SourcePathKind::File,
            &protected,
        )
        .unwrap_or(PrimaryConfigHealth::Unknown),
        skills_dir,
        detected,
        presence_app_detected: false,
        presence_ide_detected: false,
        presence_cli_detected: false,
        presence_label: String::new(),
        rule_sources,
        supports_generic_skills,
        certified_global_rule_target: String::new(),
        certified_shared_skill_direct_read: false,
        read_paths,
        managed_anchor,
        allow_external_generic_symlink: true,
        capabilities,
    })
}

fn available_path(path: String, protected: &availability::ProtectedSources) -> String {
    if protected.blocks(Path::new(&path), true) {
        String::new()
    } else {
        path
    }
}

pub(crate) fn builtin_tool_adapters(home: &std::path::Path) -> Vec<Box<dyn ToolAdapter>> {
    let mut adapters: Vec<Box<dyn ToolAdapter>> = vec![
        Box::new(claude_code::ClaudeCodeAdapter::new(home.to_path_buf())),
        Box::new(codex::CodexAdapter::new(home.to_path_buf())),
        Box::new(openclaw::OpenClawAdapter::new(home.to_path_buf())),
    ];
    adapters.extend(declared_market_adapters(home));
    adapters
}

fn dev_tool_adapters(home: &std::path::Path) -> Vec<Box<dyn ToolAdapter>> {
    vec![
        Box::new(crate::scenario::dev_tool::DevToolAdapter::new(
            "dev-tool1",
            "Dev Tool 1",
            "🔧",
            home.join(".dev-tool1"),
            true,
        )),
        Box::new(crate::scenario::dev_tool::DevToolAdapter::new(
            "dev-tool2",
            "Dev Tool 2",
            "🔩",
            home.join(".dev-tool2"),
            false,
        )),
        Box::new(crate::scenario::dev_tool::DevToolAdapter::new(
            "dev-tool3",
            "Dev Tool 3",
            "🧪",
            home.join(".dev-tool3"),
            false,
        )),
    ]
}

fn tool_adapters_for_runtime(
    home: &std::path::Path,
    runtime_shape: crate::platform::env::RuntimeShape,
) -> Vec<Box<dyn ToolAdapter>> {
    if runtime_shape.uses_sandbox_tools() {
        dev_tool_adapters(home)
    } else {
        builtin_tool_adapters(home)
    }
}

fn detected_tool(
    adapter: &dyn ToolAdapter,
    presence: ToolPresence,
    declared: Vec<ToolCapability>,
    config: &crate::platform::config::AppConfig,
    protected: &availability::ProtectedSources,
) -> DetectedTool {
    let detected = presence.detected;
    let (base_capabilities, capabilities) =
        effective_capabilities::resolve_capability_layers(adapter.id(), &declared, config, protected);
    let base_skill_projections =
        skill_capability_projections(adapter.id(), &base_capabilities);
    let certified_global_rule_target =
        certified_global_rule_target_path(adapter.id(), &base_capabilities);
    let certified_shared_skill_direct_read =
        base_skill_projections.iter().any(|projection| {
            projection.source_role
                == capability_projections::ToolCapabilitySourceRole::SkillSharedSource
                && projection
                    .allows(&capability_projections::ToolCapabilityAction::View)
        });
    let rule_sources = if detected {
        detected_rule_sources(adapter, &base_capabilities, &capabilities, protected)
    } else {
        vec![]
    };
    let skill_projections = skill_capability_projections(adapter.id(), &capabilities);
    let skills_dir = first_skill_projection_path(
        &skill_projections,
        capability_projections::ToolCapabilitySourceRole::SkillToolDirectory,
        capability_projections::ToolCapabilityAction::View,
    )
    .or_else(|| {
        first_skill_projection_path(
            &skill_projections,
            capability_projections::ToolCapabilitySourceRole::SkillCompoundSource,
            capability_projections::ToolCapabilityAction::View,
        )
    })
    .unwrap_or_default();
    let read_paths = compatibility_skill_read_paths(&skill_projections);
    let managed_anchor = first_skill_projection_path(
        &skill_projections,
        capability_projections::ToolCapabilitySourceRole::SkillToolDirectory,
        capability_projections::ToolCapabilityAction::Install,
    )
    .or_else(|| {
        first_skill_projection_path(
            &skill_projections,
            capability_projections::ToolCapabilitySourceRole::SkillCompoundSource,
            capability_projections::ToolCapabilityAction::Install,
        )
    })
    .unwrap_or_default();
    let supports_generic_skills = skill_projections.iter().any(|projection| {
        projection.source_role
            == capability_projections::ToolCapabilitySourceRole::SkillSharedSource
            && projection.allows(&capability_projections::ToolCapabilityAction::View)
    });
    let primary_config_dir = available_path(
        adapter.primary_config_dir().to_string_lossy().to_string(),
        protected,
    );
    let config_dir =
        available_path(adapter.config_dir().to_string_lossy().to_string(), protected);
    let capability_overrides =
        tool_capability_overrides_for_adapter(config, adapter.id());
    DetectedTool {
        id: adapter.id().to_string(),
        name: if adapter.id() == "trae" && presence.cli_detected && !presence.app_detected {
            "TRAE CLI".into()
        } else {
            adapter.name().to_string()
        },
        icon: adapter.icon().to_string(),
        folders: tool_folders(adapter, &capabilities),
        primary_config_health: primary_config_health_for_path(
            &PathBuf::from(&primary_config_dir),
            detected,
        ),
        config_dir,
        primary_config_dir,
        primary_skills_health: primary_config_health_for_path(
            &PathBuf::from(&skills_dir),
            detected,
        ),
        rule_directory_health: first_projection_source_health(
            adapter.id(),
            &capabilities,
            capability_projections::ToolCapabilityModule::Rules,
            &[capability_projections::ToolCapabilitySourceRole::RuleNativeFileSource],
            SourcePathKind::Directory,
            detected,
        ),
        global_rule_file_health: configured_source_path_health(
            capability_overrides
                .and_then(|overrides| overrides.normalized_global_rule_target()),
            detected,
            SourcePathKind::File,
            protected,
        )
        .unwrap_or_else(|| {
            first_projection_source_health(
                adapter.id(),
                &capabilities,
                capability_projections::ToolCapabilityModule::Rules,
                &[capability_projections::ToolCapabilitySourceRole::RuleGlobalTarget],
                SourcePathKind::File,
                detected,
            )
        }),
        mcp_config_health: first_projection_source_health(
            adapter.id(),
            &capabilities,
            capability_projections::ToolCapabilityModule::Mcp,
            &[capability_projections::ToolCapabilitySourceRole::McpGlobalConfig],
            SourcePathKind::File,
            detected,
        ),
        tool_config_health: first_projection_source_health(
            adapter.id(),
            &capabilities,
            capability_projections::ToolCapabilityModule::OrdinaryConfig,
            &[capability_projections::ToolCapabilitySourceRole::OrdinaryConfigFile],
            SourcePathKind::File,
            detected,
        ),
        skills_dir,
        detected,
        presence_app_detected: presence.app_detected,
        presence_ide_detected: presence.ide_detected,
        presence_cli_detected: presence.cli_detected,
        presence_label: presence.label,
        rule_sources,
        supports_generic_skills,
        certified_global_rule_target,
        certified_shared_skill_direct_read,
        read_paths,
        managed_anchor,
        allow_external_generic_symlink: adapter.allow_external_generic_symlink(),
        capabilities,
    }
}

impl ToolRegistry {
    pub(crate) fn register_native_sources(&self) {
        availability::register_native_sources(|| {
            self.adapters.iter()
                .map(|adapter| (adapter.id().to_string(), adapter.private_source_paths()))
                .collect()
        });
    }

    #[cfg(test)]
    pub(crate) fn from_adapters_for_tests(adapters: Vec<Box<dyn ToolAdapter>>) -> Self {
        Self {
            adapters,
            mac_app_directories: Vec::new(),
            aside: None,
            for_member: false,
        }
    }

    // Keep the real configuration capabilities without probing the developer's apps or PATH.
    #[cfg(test)]
    pub(crate) fn for_config_test(adapter: Box<dyn ToolAdapter>, detected: bool) -> Self {
        struct Fixture(Box<dyn ToolAdapter>, bool);
        impl ToolAdapter for Fixture {
            fn id(&self) -> &str { self.0.id() }
            fn name(&self) -> &str { self.0.name() }
            fn icon(&self) -> &str { self.0.icon() }
            fn config_dir(&self) -> PathBuf { self.0.config_dir() }
            fn default_config_dir(&self) -> PathBuf { self.0.default_config_dir() }
            fn agent_folders(&self) -> Vec<AgentFolder> { self.0.agent_folders() }
            fn follow_folders(&mut self, folders: Folders) { self.0.follow_folders(folders) }
            fn members(&self) -> Vec<Member> { self.0.members() }
            fn for_member(&self, member: &Member) -> Option<Box<dyn ToolAdapter>> {
                Some(Box::new(Fixture(self.0.for_member(member)?, self.1)))
            }
            fn detect(&self) -> bool { self.1 }
            fn capabilities(&self) -> Vec<ToolCapability> { self.0.capabilities() }
            fn read_rules(&self) -> Result<Vec<RuleSource>, String> { Ok(vec![]) }
            fn write_rule(&self, _: &str, _: &str) -> Result<(), String> { unreachable!() }
        }
        Self::from_adapters_for_tests(vec![Box::new(Fixture(adapter, detected))])
    }

    #[cfg(test)]
    pub(crate) fn builtin_for_tests(home: &Path) -> Self {
        Self::from_adapters_for_tests(builtin_tool_adapters(home))
    }

    /// `moves` are pairs of a built-in folder and the one to use, below `home`.
    #[cfg(test)]
    pub(crate) fn for_moved_test(
        mut adapter: Box<dyn ToolAdapter>,
        home: &Path,
        moves: &[(&str, &str)],
    ) -> Self {
        let at = |path: &str| home.join(path).to_string_lossy().into_owned();
        let moves: Vec<_> = moves.iter().map(|(from, to)| (at(from), at(to))).collect();
        adapter.follow_folders(Folders::new(home, moves.iter().map(|(from, to)| (from.as_str(), to.as_str()))));
        Self::for_config_test(adapter, true)
    }

    pub fn new() -> Self {
        let home = crate::platform::env::home_dir();
        let mut registry = Self::for_runtime(&home, crate::platform::env::runtime_shape());
        registry.follow_settings(&home, &crate::platform::config::load_config());
        registry
    }

    /// Call again after the folder of a tool was changed in Settings.
    pub(crate) fn follow_settings(
        &mut self,
        home: &Path,
        config: &crate::platform::config::AppConfig,
    ) {
        for adapter in &mut self.adapters {
            let folders = Folders::saved(home, config, adapter.id());
            adapter.follow_folders(folders);
        }
    }

    fn for_runtime(home: &Path, runtime_shape: crate::platform::env::RuntimeShape) -> Self {
        let mac_app_directories = if runtime_shape.uses_sandbox_tools() {
            Vec::new()
        } else {
            MacAppInventory::standard_directories(home).into()
        };
        Self {
            adapters: tool_adapters_for_runtime(home, runtime_shape),
            mac_app_directories,
            aside: None,
            for_member: false,
        }
    }

    /// Looks the member up again, so one that is gone is an error and never another member.
    /// Returns the agent id to use with it.
    pub fn focus(&mut self, address: &str) -> Result<(Focus<'_>, String), String> {
        let (agent, member) = split_member(address);
        let agent = tool_catalog_registry::canonical_id(agent);
        let Some(member) = member else {
            return Ok((Focus { registry: self, index: None }, agent));
        };
        let index = self.adapters.iter().position(|adapter| adapter.id() == agent).ok_or("member_gone")?;
        let found = self.adapters[index].members().into_iter().find(|known| known.id == member).ok_or("member_gone")?;
        if !found.is_agent {
            let stand_in = self.adapters[index].for_member(&found).ok_or("member_gone")?;
            self.aside = Some(std::mem::replace(&mut self.adapters[index], stand_in));
            return Ok((Focus { registry: self, index: Some(index) }, agent));
        }
        Ok((Focus { registry: self, index: None }, agent))
    }

    /// The agent, or one member alone. Looks the member up again, like `focus`.
    pub fn of(&self, address: &str) -> Result<Seen<'_>, String> {
        let (agent, member) = split_member(address);
        let agent = tool_catalog_registry::canonical_id(agent);
        let adapter = self.adapters.iter().find(|adapter| adapter.id() == agent);
        let (Some(id), Some(adapter)) = (member, adapter) else {
            return Ok(Seen { all: self, alone: None, agent: address.to_string() });
        };
        let found = adapter.members().into_iter().find(|known| known.id == id).ok_or("member_gone")?;
        if found.is_agent {
            return Ok(Seen { all: self, alone: None, agent });
        }
        let member = self.members().into_iter().find(|known| known.address == address).ok_or("member_gone")?;
        let alone = Self {
            adapters: vec![adapter.for_member(&found).ok_or("member_gone")?],
            mac_app_directories: self.mac_app_directories.clone(),
            aside: None,
            for_member: true,
        };
        Ok(Seen { all: self, alone: Some((alone, member)), agent })
    }

    /// For a change to the rule file or folder at `path`. A member can have its folder inside that
    /// of another one, and the closest member owns what is there.
    pub fn of_rule(&self, address: &str, path: &str) -> Result<Seen<'_>, String> {
        let seen = self.of(address)?;
        let Some(asked) = seen.member() else { return Ok(seen) };
        let path = PathBuf::from(shellexpand::tilde(path).to_string());
        let owner = self.members().into_iter()
            .filter(|member| member.agent == asked.agent && path.starts_with(&member.root))
            .max_by_key(|member| member.root.components().count());
        match owner {
            Some(owner) if owner.address != asked.address => Err("rule_of_other_member".into()),
            _ => Ok(seen),
        }
    }

    /// The settings that count here. A file the user chose for the global rule of an agent is no
    /// file of its members, and may even belong to one of them.
    pub(crate) fn settings_for<'a>(&self, config: &'a crate::platform::config::AppConfig) -> Cow<'a, crate::platform::config::AppConfig> {
        if self.for_member { Cow::Owned(without_chosen_rule_files(config)) } else { Cow::Borrowed(config) }
    }

    /// For changes to MCP servers, plugins, hooks and configuration files.
    pub fn settings_of(&self, address: &str) -> Result<Seen<'_>, String> {
        let seen = self.of(address)?;
        match seen.member() {
            Some(member) if !member.own_settings => Err("members_share".into()),
            Some(member) if member.settings_linked => Err("member_settings_linked".into()),
            _ => Ok(seen),
        }
    }

    /// For changes. Refuses a member whose Skills are really those of another one.
    pub fn focus_to_change(&mut self, address: &str) -> Result<(Focus<'_>, String), String> {
        if self.members().iter().any(|member| member.address == address && member.linked) {
            return Err("member_linked".into());
        }
        self.focus(address)
    }

    /// For changes to a Skill that is only known by its place.
    pub fn focus_on_skill(&mut self, path: &Path) -> Result<Focus<'_>, String> {
        let common: Vec<PathBuf> = self.adapters.iter().filter_map(|adapter| adapter.skills_dir()).collect();
        let owner = self.members().into_iter()
            .filter(|member| !member.is_agent && path.starts_with(&member.skills_dir))
            // What is also the folder of the agent itself stays with the agent.
            .filter(|member| !common.contains(&member.skills_dir))
            .max_by_key(|member| member.skills_dir.components().count());
        match owner {
            Some(owner) => self.focus_to_change(&owner.address).map(|(focus, _)| focus),
            None => Ok(Focus { registry: self, index: None }),
        }
    }

    /// The members of every agent that has more to offer than the agent itself.
    pub fn members(&self) -> Vec<AgentMember> {
        let agents = self.aside.iter().chain(&self.adapters);
        agents
            .filter(|adapter| availability::is_available(adapter.id()))
            .flat_map(|adapter| {
                let all = adapter.members();
                let shown = all.iter().any(|member| !member.is_agent);
                // OpenClaw has a folder that belongs to none of its members. A workspace can lead there too.
                let common = adapter.skills_dir().filter(|_| !all.iter().any(|member| member.is_agent));
                all.iter()
                    .filter(|_| shown)
                    .map(|member| AgentMember {
                        address: if member.is_agent { adapter.id().into() } else { member_address(adapter.id(), &member.id) },
                        agent: adapter.id().into(),
                        id: member.id.clone(),
                        name: member.name.clone(),
                        is_default: member.is_default,
                        is_agent: member.is_agent,
                        root: member.root.clone(),
                        rule_file: member.rule_file.clone(),
                        skills_dir: member.skills_dir(),
                        linked: member.borrows_skills(&all) || common.as_ref().is_some_and(|common| same_place(&member.skills_dir(), common)),
                        own_settings: all.iter().any(|member| member.is_agent),
                        settings_linked: common.is_none() && member.borrows_settings(&all),
                        only_skills: member.only_skills.clone(),
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Every folder with Skills of an agent that has members, whichever of them is in its place now.
    pub(crate) fn skill_folders_of_members(&self) -> Vec<PathBuf> {
        let mut folders = vec![];
        for adapter in self.aside.iter().chain(&self.adapters) {
            let members = adapter.members();
            if members.iter().all(|member| member.is_agent) {
                continue;
            }
            folders.extend(adapter.skills_dir());
            for stand_in in members.iter().filter(|member| !member.is_agent).filter_map(|member| adapter.for_member(member)) {
                folders.extend(stand_in.capabilities().into_iter()
                    .filter(|source| source.kind == ToolCapabilityKind::Skill && source.scope == ToolCapabilityScope::Tool)
                    .map(|source| PathBuf::from(source.source_path)));
            }
        }
        folders
    }

    /// Every member that is not simply the agent, in the shape of an agent of its own. `id` is the address.
    pub(crate) fn detect_members(&self, agents: &[DetectedTool], config: &crate::platform::config::AppConfig) -> Vec<DetectedTool> {
        let config = &without_chosen_rule_files(config);
        let protected = availability::ProtectedSources::new(config);
        let mut found = vec![];
        for adapter in &self.adapters {
            let Some(agent) = agents.iter().find(|tool| tool.id == adapter.id() && tool.detected) else {
                continue;
            };
            for member in adapter.members().iter().filter(|member| !member.is_agent) {
                let Some(stand_in) = adapter.for_member(member) else { continue };
                let presence = ToolPresence::unlabeled(agent.detected);
                let declared = stand_in.capabilities();
                let mut tool = detected_tool(stand_in.as_ref(), presence, declared, config, &protected);
                tool.id = member_address(adapter.id(), &member.id);
                tool.name = format!("{} · {}", agent.name, member.name);
                found.push(tool);
            }
        }
        found
    }

    pub fn detect_all(&self) -> Vec<DetectedTool> {
        let config = crate::platform::config::load_config();
        self.detect_all_for_config(&config)
    }

    pub(crate) fn detect_all_for_config(
        &self,
        config: &crate::platform::config::AppConfig,
    ) -> Vec<DetectedTool> {
        let config = &*self.settings_for(config);
        let protected = availability::ProtectedSources::new(config);
        let apps = MacAppInventory::scan(&self.mac_app_directories);
        let mut tools: Vec<DetectedTool> = self
            .adapters
            .iter()
            .filter(|adapter| availability::is_available(adapter.id()))
            .map(|adapter| {
                let presence = adapter.presence_with_apps(&apps);
                let declared = adapter.capabilities_with_apps(&apps);
                detected_tool(adapter.as_ref(), presence, declared, config, &protected)
            })
            .collect();
        let builtin_ids: HashSet<String> = self.adapters.iter().map(|adapter| adapter.id().to_string())
            .chain(tool_catalog_registry::known_ids())
            .collect();
        tools.extend(
            config
                .custom_tools
                .iter()
                .filter_map(|tool| detected_custom_tool(config, tool, &builtin_ids)),
        );
        tools
    }

    pub fn get_adapter(&self, id: &str) -> Option<&dyn ToolAdapter> {
        let canonical = tool_catalog_registry::canonical_id(id);
        if !availability::is_available(&canonical) {
            return None;
        }
        self.adapters
            .iter()
            .find(|a| a.id() == canonical)
            .map(|a| a.as_ref())
    }

    pub fn tool_ids(&self) -> Vec<String> {
        self.adapters.iter().filter(|a| availability::is_available(a.id()))
            .map(|a| a.id().to_string()).collect()
    }

    pub fn iter_tool_skills_dirs(&self) -> Vec<ToolSkillsLocation> {
        self.adapters
            .iter()
            .filter(|adapter| availability::is_available(adapter.id()))
            .filter_map(|a| {
                a.skills_dir().map(|dir| ToolSkillsLocation {
                    tool_id: a.id().to_string(),
                    skills_dir: dir,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capability(id: &str, access: ToolCapabilityAccess) -> ToolCapability {
        ToolCapability {
            id: id.to_string(),
            kind: ToolCapabilityKind::Rule,
            scope: ToolCapabilityScope::Project,
            access,
            format: ToolCapabilityFormat::Markdown,
            source_path: "AGENTS.md".to_string(),
            label: "AGENTS.md".to_string(),
            diagnostics: vec![ToolSourceDiagnosticState::Missing],
            source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
            notes: String::new(),
            source_kind: ToolCapabilitySourceKind::FeatureSource,
            primary_config_dir: None,
            supporting_sources: vec![],
            action_evidence: vec![],
        }
    }

    fn tool_ids_for_runtime(runtime_shape: crate::platform::env::RuntimeShape) -> Vec<String> {
        ToolRegistry::for_runtime(Path::new("/tmp/modus-home"), runtime_shape).tool_ids()
    }

    fn deferred_research_tool_ids() -> std::collections::BTreeSet<String> {
        ["continue", "goose", "openhands"]
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn development_sandbox_uses_only_dev_tool_adapters() {
        let registry = ToolRegistry::for_runtime(
            Path::new("/tmp/modus-home"),
            crate::platform::env::RuntimeShape::DevelopmentSandbox,
        );
        assert!(registry.mac_app_directories.is_empty());
        assert_eq!(registry.tool_ids(), vec!["dev-tool1", "dev-tool2", "dev-tool3"]);
    }

    #[test]
    fn pre_release_and_release_use_real_tool_adapters() {
        let pre_release = tool_ids_for_runtime(crate::platform::env::RuntimeShape::PreRelease);
        let release = tool_ids_for_runtime(crate::platform::env::RuntimeShape::Release);

        for ids in [&pre_release, &release] {
            assert!(ids.iter().any(|id| id == "codex"));
            assert!(ids.iter().any(|id| id == "openclaw"));
            assert!(!ids.iter().any(|id| id.starts_with("dev-tool")));
        }
        assert_eq!(pre_release, release);
    }

    #[test]
    fn runtime_builtin_adapters_exclude_deferred_research_only_tools() {
        let ids = tool_ids_for_runtime(crate::platform::env::RuntimeShape::Release);

        for tool_id in deferred_research_tool_ids() {
            assert!(
                !ids.contains(&tool_id),
                "{tool_id} is research-only and must not enter current runtime detection"
            );
        }
    }

    #[test]
    fn capability_writable_gate_only_allows_writable() {
        assert!(capability("a", ToolCapabilityAccess::Writable).is_writable());
        assert!(!capability("b", ToolCapabilityAccess::ReadOnly).is_writable());
        assert!(!capability("c", ToolCapabilityAccess::Readable).is_writable());
        assert!(!capability("d", ToolCapabilityAccess::Unknown).is_writable());
        assert!(!capability("e", ToolCapabilityAccess::Unsupported).is_writable());
    }

    #[test]
    fn default_capabilities_do_not_assume_write_for_shared_skills() {
        let adapter = dev_tool::DevToolAdapter::new(
            "dev",
            "Dev",
            "D",
            PathBuf::from("/tmp/modus-missing-dev-tool"),
            true,
        );
        let capabilities = adapter.capabilities();
        let shared = capabilities
            .iter()
            .find(|capability| capability.id == "shared-skills")
            .expect("expected shared skill capability");

        assert_eq!(shared.access, ToolCapabilityAccess::ReadOnly);
        assert!(!shared.is_writable());
    }

    struct DefaultSkillAdapter;

    impl ToolAdapter for DefaultSkillAdapter {
        fn id(&self) -> &str {
            "default-skill"
        }
        fn name(&self) -> &str {
            "Default Skill"
        }
        fn icon(&self) -> &str {
            "D"
        }
        fn config_dir(&self) -> PathBuf {
            PathBuf::from("/tmp/default-skill")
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
        fn skills_dir(&self) -> Option<PathBuf> {
            Some(PathBuf::from("/tmp/default-skill/skills"))
        }
    }

    #[test]
    fn default_dedicated_skill_capability_is_not_writable_without_confidence() {
        let adapter = DefaultSkillAdapter;
        let capabilities = adapter.capabilities();
        let dedicated = capabilities
            .iter()
            .find(|capability| capability.id == "dedicated-skills")
            .expect("expected dedicated skill capability");

        assert_eq!(dedicated.access, ToolCapabilityAccess::ReadOnly);
        assert_eq!(
            dedicated.source_confidence,
            ToolCapabilitySourceConfidence::Unknown
        );
        assert!(!dedicated.is_writable());
    }

    #[test]
    fn custom_tool_records_become_detected_capability_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let rules_dir = tmp.path().join("rules");
        let skills_dir = tmp.path().join("skills");
        std::fs::create_dir_all(&rules_dir).unwrap();
        std::fs::create_dir_all(&skills_dir).unwrap();
        let global_rule = tmp.path().join("RULES.md");
        let mcp_config = tmp.path().join("mcp.json");
        let tool_config = tmp.path().join("settings.json");
        std::fs::write(&global_rule, "# rules").unwrap();
        std::fs::write(&mcp_config, r#"{"mcpServers":{}}"#).unwrap();
        std::fs::write(&tool_config, "{}").unwrap();

        let mut config = crate::platform::config::default_config();
        config
            .custom_tools
            .push(crate::platform::config::CustomTool {
                id: "custom-tool".to_string(),
                name: "Custom Tool".to_string(),
                icon: "wrench".to_string(),
                config_dir: tmp.path().to_string_lossy().to_string(),
                rule_directory: rules_dir.to_string_lossy().to_string(),
                global_rule_file: global_rule.to_string_lossy().to_string(),
                skills_dir: skills_dir.to_string_lossy().to_string(),
                shared_skill_direct_read: true,
                mcp_config: mcp_config.to_string_lossy().to_string(),
                tool_config: tool_config.to_string_lossy().to_string(),
                rule_file: String::new(),
            });
        let registry = ToolRegistry::from_adapters_for_tests(vec![]);
        let tools = registry.detect_all_for_config(&config);
        let tool = tools
            .iter()
            .find(|tool| tool.id == "custom-tool")
            .expect("custom tool row");

        assert!(tool.detected);
        assert_eq!(tool.name, "Custom Tool");
        assert_eq!(tool.skills_dir, skills_dir.to_string_lossy().to_string());
        assert!(tool.supports_generic_skills);
        assert!(!tool.presence_app_detected);
        assert!(!tool.presence_cli_detected);
        assert_eq!(tool.presence_label, "");
        assert!(tool.capabilities.iter().any(|capability| {
            capability.kind == ToolCapabilityKind::Rule
                && capability.source_confidence == ToolCapabilitySourceConfidence::UserConfigured
                && capability.source_path == rules_dir.to_string_lossy().to_string()
        }));
        assert!(capability_projections::project_capabilities(
            &tool.id,
            capability_projections::ToolCapabilityModule::Mcp,
            &tool.capabilities,
        )
        .iter()
        .any(|projection| projection.source_role
            == capability_projections::ToolCapabilitySourceRole::McpGlobalConfig));
        assert!(capability_projections::project_capabilities(
            &tool.id,
            capability_projections::ToolCapabilityModule::OrdinaryConfig,
            &tool.capabilities,
        )
        .iter()
        .any(|projection| projection.source_role
            == capability_projections::ToolCapabilitySourceRole::OrdinaryConfigFile));
    }

    #[test]
    fn custom_tool_does_not_override_builtin_adapter_row() {
        let adapter = DefaultSkillAdapter;
        let mut config = crate::platform::config::default_config();
        config
            .custom_tools
            .push(crate::platform::config::CustomTool {
                id: "default-skill".to_string(),
                name: "Custom Collision".to_string(),
                icon: "wrench".to_string(),
                config_dir: "/tmp/custom-collision".to_string(),
                rule_directory: "/tmp/custom-collision/rules".to_string(),
                global_rule_file: String::new(),
                skills_dir: "/tmp/custom-collision/skills".to_string(),
                shared_skill_direct_read: false,
                mcp_config: String::new(),
                tool_config: String::new(),
                rule_file: String::new(),
            });
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)]);
        let tools = registry.detect_all_for_config(&config);

        assert_eq!(
            tools
                .iter()
                .filter(|tool| tool.id == "default-skill")
                .count(),
            1
        );
        assert_eq!(
            tools
                .iter()
                .find(|tool| tool.id == "default-skill")
                .map(|tool| tool.name.as_str()),
            Some("Default Skill")
        );
    }

    #[test]
    fn custom_tool_without_feature_sources_stays_out_of_discovery() {
        let mut config = crate::platform::config::default_config();
        config
            .custom_tools
            .push(crate::platform::config::CustomTool {
                id: "custom-draft".to_string(),
                name: "Custom Draft".to_string(),
                icon: "wrench".to_string(),
                config_dir: "/tmp/custom-draft".to_string(),
                rule_directory: String::new(),
                global_rule_file: String::new(),
                skills_dir: String::new(),
                shared_skill_direct_read: false,
                mcp_config: String::new(),
                tool_config: String::new(),
                rule_file: String::new(),
            });
        let registry = ToolRegistry::from_adapters_for_tests(vec![]);
        let tools = registry.detect_all_for_config(&config);

        assert!(tools.iter().all(|tool| tool.id != "custom-draft"));
    }

    struct ProjectionSkillAdapter {
        capabilities: Vec<ToolCapability>,
    }

    impl ToolAdapter for ProjectionSkillAdapter {
        fn id(&self) -> &str {
            "projection-skill"
        }
        fn name(&self) -> &str {
            "Projection Skill"
        }
        fn icon(&self) -> &str {
            "P"
        }
        fn config_dir(&self) -> PathBuf {
            PathBuf::from("/tmp/projection-skill")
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
        fn capabilities(&self) -> Vec<ToolCapability> {
            self.capabilities.clone()
        }
    }

    struct HealthAdapter {
        config_dir: PathBuf,
        detected: bool,
    }

    impl ToolAdapter for HealthAdapter {
        fn id(&self) -> &str {
            "health-test"
        }
        fn name(&self) -> &str {
            "Health Test"
        }
        fn icon(&self) -> &str {
            "H"
        }
        fn config_dir(&self) -> PathBuf {
            self.config_dir.clone()
        }
        fn detect(&self) -> bool {
            self.detected
        }
        fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
            Ok(vec![])
        }
        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
    }

    struct PresenceAdapter {
        app_detected: bool,
        cli_detected: bool,
    }

    impl ToolAdapter for PresenceAdapter {
        fn id(&self) -> &str {
            "presence-test"
        }
        fn name(&self) -> &str {
            "Presence Test"
        }
        fn icon(&self) -> &str {
            "P"
        }
        fn config_dir(&self) -> PathBuf {
            PathBuf::from("/tmp/presence-test")
        }
        fn detect(&self) -> bool {
            self.presence().detected
        }
        fn presence(&self) -> ToolPresence {
            ToolPresence::from_presence(self.app_detected, self.cli_detected)
        }
        fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
            Ok(vec![])
        }
        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn detected_tool_payload_includes_structured_presence_fields() {
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(PresenceAdapter {
            app_detected: true,
            cli_detected: true,
        })]);

        let tool = registry.detect_all().pop().expect("expected tool");

        assert!(tool.detected);
        assert!(tool.presence_app_detected);
        assert!(tool.presence_cli_detected);
        assert_eq!(tool.presence_label, "APP+CLI");
    }

    #[cfg(target_os = "macos")]
    fn write_desktop_fixture(bundle: &Path, id: &str, version: Option<plist::Value>) {
        let contents = bundle.join("Contents");
        std::fs::create_dir_all(&contents).unwrap();
        let mut info = plist::Dictionary::from_iter([(
            "CFBundleIdentifier".to_string(),
            plist::Value::String(id.to_string()),
        )]);
        if let Some(version) = version {
            info.insert("CFBundleShortVersionString".to_string(), version);
        }
        plist::to_file_xml(contents.join("Info.plist"), &info).unwrap();
    }

    #[test]
    fn every_built_in_agent_moves_with_its_folders_and_never_falls_back() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        for index in 0..builtin_tool_adapters(home).len() {
            let mut adapter = builtin_tool_adapters(home).remove(index);
            let id = adapter.id().to_string();
            let sources = |adapter: &dyn ToolAdapter| -> Vec<(String, String)> {
                adapter.capabilities().into_iter().map(|cap| (cap.id, cap.source_path)).collect()
            };
            let known = adapter.agent_folders();
            assert!(!known.is_empty(), "{id}");
            let new = |index: usize| home.join(format!("new-{id}-{index}"));
            for (index, folder) in known.iter().enumerate() {
                assert_eq!(folder.path, folder.default, "{id}");
                for root in [&folder.default, &new(index)] {
                    std::fs::create_dir_all(root.join("workspace")).unwrap();
                }
            }
            let before = sources(adapter.as_ref());
            let chosen: Vec<_> = known.iter().enumerate()
                .map(|(index, folder)| (folder.default.to_string_lossy().into_owned(), new(index).to_string_lossy().into_owned()))
                .collect();
            let folders = Folders::new(home, chosen.iter().map(|(from, to)| (from.as_str(), to.as_str())));
            adapter.follow_folders(folders.clone());

            let expected: Vec<_> = before.iter()
                .map(|(id, source)| (id.clone(), folders.usable_source(source).unwrap())).collect();
            assert_eq!(sources(adapter.as_ref()), expected, "{id}");
            assert_ne!(before, expected, "{id}");
            assert_eq!(adapter.config_dir(), folders.path(&adapter.default_config_dir()), "{id}");
            if let Some(skills) = adapter.skills_dir() {
                assert!(skills.starts_with(new(0)), "{id}");
            }

            // While the chosen folders are gone, nothing is read from there or from the old place.
            for index in 0..known.len() {
                std::fs::remove_dir_all(new(index)).unwrap();
            }
            for (_, source) in sources(adapter.as_ref()) {
                assert!(known.iter().all(|folder| !Path::new(&source).starts_with(&folder.default)), "{id}: {source}");
                assert!((0..known.len()).all(|index| !Path::new(&source).starts_with(new(index))), "{id}: {source}");
            }
            assert_eq!(adapter.config_dir(), folders.path(&adapter.default_config_dir()), "{id}");
            adapter.follow_folders(Folders::default());
            assert_eq!(sources(adapter.as_ref()), before, "{id}");
        }
    }

    #[test]
    fn settings_lists_a_folder_per_client_only_where_they_differ() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let listed = |adapter: Box<dyn ToolAdapter>, moves: &[(&str, &str)]| {
            let registry = ToolRegistry::for_moved_test(adapter, home, moves);
            let tool = registry.detect_all_for_config(&Default::default()).remove(0);
            tool.folders.into_iter().map(|folder| {
                let short = |path: &str| path.replace(&format!("{}/", home.display()), "");
                (short(&folder.default_path), short(&folder.path), folder.clients.join("+"), folder.missing)
            }).collect::<Vec<_>>()
        };
        let row = |default: &str, path: &str, clients: &str, missing| {
            (default.to_string(), path.to_string(), clients.to_string(), missing)
        };
        assert_eq!(listed(antigravity_2::create(home), &[]), [row(".gemini", ".gemini", "", false)]);
        assert_eq!(listed(opencode::create(home), &[(".config/opencode", "gone")]),
            [row(".config/opencode", "gone", "", true)]);
        std::fs::create_dir(home.join("grok")).unwrap();
        assert_eq!(listed(cursor::create(home), &[(".grok", "grok")]), [
            row(".cursor", ".cursor", "APP+CLI", false),
            row(".grok", "grok", "CLI", false),
        ]);
        assert_eq!(listed(trae::create(home), &[]), [row(".trae", ".trae", "", false)]);
        assert_eq!(listed(trae_cn::create(home), &[]), [row(".trae-cn", ".trae-cn", "", false)]);
    }

    #[test]
    fn instructions_named_in_a_moved_opencode_folder_are_read() {
        let temp = tempfile::tempdir().unwrap();
        let at = |path: &str| temp.path().join(path).to_string_lossy().to_string();
        std::fs::create_dir_all(at("new")).unwrap();
        std::fs::create_dir_all(at("docs")).unwrap();
        std::fs::write(at("docs/team.md"), "rule").unwrap();
        std::fs::write(at("new/opencode.json"), r#"{"instructions":["~/docs/team.md"]}"#).unwrap();
        let registry = ToolRegistry::for_moved_test(
            opencode::create(temp.path()), temp.path(), &[(".config/opencode", "new")]);
        let tool = registry.detect_all_for_config(&Default::default()).remove(0);
        assert!(tool.capabilities.iter().any(|cap| cap.source_path == at("docs/team.md")));
    }

    #[test]
    fn a_chosen_global_rule_file_is_listed_once_next_to_the_built_in_ones() {
        let temp = tempfile::tempdir().unwrap();
        let at = |path: &str| temp.path().join(path).to_string_lossy().to_string();
        std::fs::create_dir_all(at(".claude/rules")).unwrap();
        for file in [".claude/CLAUDE.md", ".claude/rules/a.md", "MINE.md", "PLAIN"] {
            std::fs::write(at(file), "rule").unwrap();
        }
        let adapter = claude_code::ClaudeCodeAdapter::new(temp.path().to_path_buf());
        let paths = |target: &str| {
            let mut config = crate::platform::config::default_config();
            let set = config.tool_capability_overrides.entry("claude-code".into()).or_default();
            set.custom_global_rule_target = Some(at(target));
            let base = adapter.capabilities();
            let protected = availability::ProtectedSources::new(&config);
            let (_, effective) = effective_capabilities::resolve_capability_layers(
                "claude-code", &base, &config, &protected);
            let sources = detected_rule_sources(&adapter, &base, &effective, &protected);
            let mut paths: Vec<_> = sources.into_iter()
                .filter(|rule| !matches!(rule.format, RuleFormat::Directory)).map(|rule| rule.path).collect();
            paths.sort();
            paths
        };
        let own = [at(".claude/CLAUDE.md"), at(".claude/rules/a.md")];
        for target in [".claude/rules/a.md", ".claude/CLAUDE.md", "missing.md", "missing", ".claude"] {
            assert_eq!(paths(target), own, "{target}");
        }
        for target in ["MINE.md", "PLAIN"] {
            let with_target = [own[0].clone(), own[1].clone(), at(target)];
            assert_eq!(paths(target), with_target);
        }
    }

    #[test]
    fn trae_profile_follows_the_only_desktop_across_refreshes_and_is_never_duplicated() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let apps = home.join("Applications");
        let cli = home.join(".trae");
        std::fs::create_dir_all(cli.join("skills")).unwrap();
        std::fs::write(cli.join("traecli.toml"), "").unwrap();
        std::fs::write(cli.join("AGENTS.md"), "cli").unwrap();
        let registry = ToolRegistry {
            adapters: vec![
                Box::new(trae::desktop(home, "trae", "Trae").with_cli_probe(|| true)),
                Box::new(trae::desktop(home, "trae-cn", "Trae CN").with_cli_probe(|| true)),
            ],
            mac_app_directories: vec![apps.clone()],
            aside: None,
            for_member: false,
        };
        let refresh = || registry.detect_all_for_config(&crate::platform::config::default_config())
            .into_iter().filter(|row| row.detected).collect::<Vec<_>>();
        let standalone = refresh();
        assert_eq!(standalone.len(), 1);
        assert_eq!(standalone[0].name, "TRAE CLI");
        assert_eq!(standalone[0].presence_label, "CLI");
        assert!(!standalone[0].capabilities.iter().any(|cap| cap.id == "user-rules"));
        write_desktop_fixture(&apps.join("China.app"), "cn.trae.app", None);
        let settings = home.join("Library/Application Support/Trae CN/User/settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"AI.skills.enableAgentsDir":false}"#).unwrap();
        let cn = refresh();
        assert_eq!(cn.len(), 1);
        assert_eq!(cn[0].id, "trae-cn");
        assert_eq!(cn[0].presence_label, "APP+CLI");
        assert!(cn[0].certified_shared_skill_direct_read);
        for (id, suffix) in [
            ("trae-cli-agents", ".trae/AGENTS.md"),
            ("trae-cli-config", ".trae/traecli.toml"),
            ("trae-cli-mcp", ".trae/traecli.toml#mcp_servers"),
            ("trae-cli-skills", ".trae/skills"),
            ("skills", ".trae-cn/skills"),
        ] {
            assert!(cn[0].capabilities.iter().any(|cap| cap.id == id
                && Path::new(&cap.source_path) == home.join(suffix)), "{id}");
        }
        write_desktop_fixture(&apps.join("Global.app"), "com.trae.app", None);
        let both = refresh();
        assert_eq!(both.len(), 2);
        assert!(both.iter().all(|row| row.presence_label == "APP+CLI"));
        for row in &both {
            assert_eq!(row.certified_shared_skill_direct_read, row.id == "trae");
        }
        assert_eq!(both.iter().flat_map(|row| &row.capabilities)
            .filter(|cap| cap.id == "trae-cli-config").count(), 1);
        assert_eq!(both.iter().flat_map(|row| &row.rule_sources)
            .filter(|rule| rule.path.ends_with("/.trae/AGENTS.md")).count(), 1);
        assert!(!home.join(".trae-cn/traecli.toml").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn desktop_inventory_detects_supported_bundles_by_id_on_each_refresh() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let system_apps = temp.path().join("system/Applications");
        let user_apps = home.join("Applications");
        let mut registry = ToolRegistry::for_runtime(
            &home,
            crate::platform::env::RuntimeShape::PreRelease,
        );
        assert_eq!(
            registry.mac_app_directories,
            MacAppInventory::standard_directories(&home),
        );
        registry.mac_app_directories = vec![system_apps.clone(), user_apps.clone()];
        registry.adapters.push(Box::new(
            crate::platform::tool_adapters::declared::DeclaredToolAdapter::new(
                "test-desktop-cli",
                "Desktop CLI Fixture",
                "",
                home.clone(),
                vec![],
            )
            .with_mac_app(&home, "com.example.desktop-cli", None)
            .with_detection_commands(&["sh"]),
        ));

        // Same names, installer IDs, nested .app folders and malformed metadata
        // must not establish presence, including after a supported app is removed.
        for (name, id) in [
            ("Cursor.app", "com.example.lookalike"),
            ("Qoder.app", "com.qoder.installer"),
            ("Qoder CN.app", "com.qodercn.installer"),
            ("CodeBuddy CN.app", "com.tencent.codebuddycn"),
            ("WorkBuddy AI.app", "com.example.workbuddy-ai"),
            ("MiniMax Code.app", "com.minimax.agent.staging"),
            ("OpenCode.app", "ai.opencode.desktop.beta"),
            ("OpenCode Dev.app", "ai.opencode.desktop.dev"),
            ("OpenClaw.app", "ai.openclaw.mac.debug"),
            ("Downloads/ChatGPT.app", "com.openai.codex"),
            ("Unpacked Kiro", "dev.kiro.desktop"),
        ] {
            write_desktop_fixture(&user_apps.join(name), id, None);
        }
        let broken = system_apps.join("Kiro.app/Contents");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join("Info.plist"), "not a plist").unwrap();

        let fixtures = [
            (
                "cursor",
                system_apps.join("Grok Build.app"),
                "com.todesktop.230313mzl4w4u92",
                "3.33.23",
            ),
            (
                "cursor",
                system_apps.join("Cursor.app"),
                "com.todesktop.230313mzl4w4u92",
                "3.33.23",
            ),
            (
                "codebuddy",
                user_apps.join("CodeBuddy.app"),
                "com.tencent.codebuddy",
                "4.12.2",
            ),
            (
                "workbuddy",
                system_apps.join("WorkBuddy.app"),
                "com.tencent.workbuddy.mac",
                "5.12.3",
            ),
            ("workbuddy-ai", system_apps.join("WorkBuddy AI.app"), "com.workbuddy.workbuddy-ai", "5.12.5"),
            ("qoder", system_apps.join("Qoder.app"), "com.qoder.app", "0.6.11"),
            ("qoder", user_apps.join("Qoder IDE.app"), "com.qoder.ide", "1.45.0"),
            ("qoder-cn", system_apps.join("Qoder CN.app"), "com.qodercn.app", "0.6.11"),
            ("qoder-cn", user_apps.join("Qoder CN IDE.app"), "com.aliyun.lingma.ide", "1.45.0"),
            ("kimi-code", system_apps.join("Kimi Code.app"), "com.kimi.code.desktop", "1.8.0"),
            ("minimax-code", system_apps.join("MiniMax Code.app"), "com.minimax.agent.cn", "3.1.29"),
            ("minimax-code", user_apps.join("MiniMax Code.app"), "com.minimax.agent", "3.1.29"),
            ("zcode", system_apps.join("ZCode.app"), "dev.zcode.app", "4.2.1"),
            ("kiro", user_apps.join("Kiro Renamed.APP"), "dev.kiro.desktop", "0.12.263"),
            (
                "antigravity-2",
                system_apps.join("Antigravity Renamed.app"),
                "com.google.antigravity",
                "2.38.0",
            ),
            (
                "antigravity-2",
                user_apps.join("Renamed IDE.app"),
                "com.google.antigravity-ide",
                "2.9.0",
            ),
            (
                "deepseek-harness",
                user_apps.join("DSH Renamed.app"),
                "com.deepseek.dsh",
                "0.2.2-rc.5",
            ),
            (
                "codex",
                system_apps.join("ChatGPT.app"),
                "com.openai.codex",
                "26.1201.41126",
            ),
            (
                "opencode",
                system_apps.join("OpenCode Renamed.app"),
                "ai.opencode.desktop",
                "2.4.6",
            ),
            (
                "openclaw",
                user_apps.join("OpenClaw Renamed.app"),
                "ai.openclaw.mac",
                "2026.12.5",
            ),
            (
                "test-desktop-cli",
                user_apps.join("Test Desktop.app"),
                "com.example.desktop-cli",
                "1.0.0",
            ),
        ];
        let config = crate::platform::config::default_config();
        let before = registry.detect_all_for_config(&config);
        for (tool_id, bundle, id, version) in &fixtures {
            let tool = before.iter().find(|tool| tool.id == *tool_id).unwrap();
            assert!(!tool.presence_app_detected && !tool.presence_ide_detected, "{tool_id}");
            write_desktop_fixture(bundle, id, Some(plist::Value::String((*version).to_string())));
        }

        let installed = registry.detect_all_for_config(&config);
        for (tool_id, bundle, _, _) in &fixtures {
            let rows: Vec<_> = installed.iter().filter(|tool| tool.id == *tool_id).collect();
            assert_eq!(rows.len(), 1, "{tool_id}");
            assert!(rows[0].presence_app_detected, "{tool_id}");
            let previous = before.iter().find(|tool| tool.id == *tool_id).unwrap();
            assert_eq!(
                previous.presence_cli_detected,
                rows[0].presence_cli_detected,
                "{tool_id}",
            );
            let has_ide = matches!(*tool_id, "antigravity-2" | "qoder" | "qoder-cn");
            assert_eq!(rows[0].presence_ide_detected, has_ide, "{tool_id}");
            let expected_label = match (has_ide, previous.presence_cli_detected) {
                (true, true) => "APP+IDE+CLI",
                (true, false) => "APP+IDE",
                (false, true) => "APP+CLI",
                (false, false) => "APP",
            };
            assert_eq!(rows[0].presence_label, expected_label, "{tool_id}");
            std::fs::remove_dir_all(bundle).unwrap();
        }

        let removed = registry.detect_all_for_config(&config);
        for (tool_id, _, _, _) in &fixtures {
            let before = before.iter().find(|tool| tool.id == *tool_id).unwrap();
            let now = removed.iter().find(|tool| tool.id == *tool_id).unwrap();
            assert!(!now.presence_app_detected && !now.presence_ide_detected, "{tool_id}");
            assert_eq!(
                before.presence_cli_detected, now.presence_cli_detected,
                "{tool_id}",
            );
        }
        for (inventory, label) in [(&before, "CLI"), (&installed, "APP+CLI"), (&removed, "CLI")] {
            let fixture = inventory
                .iter()
                .find(|tool| tool.id == "test-desktop-cli")
                .unwrap();
            assert_eq!(fixture.presence_label, label);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn removing_a_migrated_bundle_keeps_saved_management_and_configuration() {
        use crate::domains::tools::active_managed_tool_ids_for_config;
        use crate::platform::config::{default_config, ToolPaths};

        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let user_apps = home.join("Applications");
        let bundle = user_apps.join("WorkBuddy Renamed.app");
        let config_dir = home.join("my-workbuddy-config");
        let mcp = config_dir.join("mcp.json");
        let user_content = r#"{"mcpServers":{}}"#;
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(&mcp, user_content).unwrap();
        let mut config = default_config();
        config.initialized = true;
        config.managed_tools = vec!["workbuddy".to_string()];
        config.tool_paths.insert(
            "workbuddy".to_string(),
            ToolPaths {
                config_dir: config_dir.to_string_lossy().into_owned(),
                skills_dir: String::new(),
            },
        );
        let config_before = serde_json::to_value(&config).unwrap();
        let registry = ToolRegistry {
            adapters: vec![workbuddy::create(home)],
            mac_app_directories: vec![user_apps],
            aside: None,
            for_member: false,
        };
        let install_fixture = || write_desktop_fixture(&bundle, "com.tencent.workbuddy.mac", None);

        install_fixture();
        assert_eq!(
            active_managed_tool_ids_for_config(&registry, &config),
            ["workbuddy"],
        );
        std::fs::remove_dir_all(&bundle).unwrap();
        assert!(active_managed_tool_ids_for_config(&registry, &config).is_empty());
        install_fixture();
        assert_eq!(
            active_managed_tool_ids_for_config(&registry, &config),
            ["workbuddy"],
        );
        assert_eq!(serde_json::to_value(&config).unwrap(), config_before);
        assert_eq!(std::fs::read_to_string(&mcp).unwrap(), user_content);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn antigravity_requires_a_complete_2x_version_on_both_desktop_bundles() {
        let temp = tempfile::tempdir().unwrap();
        let apps = temp.path().join("Applications");
        let registry = ToolRegistry {
            adapters: vec![antigravity_2::create(temp.path())],
            mac_app_directories: vec![apps.clone()],
            aside: None,
            for_member: false,
        };
        let config = crate::platform::config::default_config();
        let bundle = apps.join("Renamed.app");
        for id in ["com.google.antigravity", "com.google.antigravity-ide"] {
            for (version, expected) in [
                (None, false),
                (Some(plist::Value::Integer(2.into())), false),
                (Some(plist::Value::String("2".into())), false),
                (Some(plist::Value::String("2.invalid".into())), false),
                (Some(plist::Value::String("2.4.5.beta".into())), false),
                (Some(plist::Value::String("1.9.0".into())), false),
                (Some(plist::Value::String("2.4.5".into())), true),
                (Some(plist::Value::String("3.0.0".into())), false),
            ] {
                write_desktop_fixture(&bundle, id, version.clone());
                let row = &registry.detect_all_for_config(&config)[0];
                assert_eq!(row.presence_app_detected, expected && id == "com.google.antigravity");
                assert_eq!(row.presence_ide_detected, expected && id == "com.google.antigravity-ide");
            }
        }
    }

    #[test]
    fn present_tool_reports_missing_primary_config_health() {
        let tmp = tempfile::tempdir().unwrap();
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(HealthAdapter {
            config_dir: tmp.path().join("missing-config"),
            detected: true,
        })]);

        let tool = registry.detect_all().pop().expect("expected detected tool");

        assert!(tool.detected);
        assert_eq!(tool.primary_config_health, PrimaryConfigHealth::Missing);
    }

    #[test]
    fn absent_tool_ignores_leftover_primary_config_health() {
        let tmp = tempfile::tempdir().unwrap();
        let leftover = tmp.path().join("leftover-config");
        std::fs::create_dir_all(&leftover).unwrap();
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(HealthAdapter {
            config_dir: leftover,
            detected: false,
        })]);

        let tool = registry.detect_all().pop().expect("expected tool");

        assert!(!tool.detected);
        assert_eq!(tool.primary_config_health, PrimaryConfigHealth::Unknown);
    }

    #[test]
    fn detected_tool_compatibility_skill_fields_are_projection_derived() {
        let adapter = ProjectionSkillAdapter {
            capabilities: vec![
                tool_capability(
                    "tool-skills",
                    ToolCapabilityKind::Skill,
                    ToolCapabilityScope::Tool,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::SkillDirectory,
                    "/tmp/projection-skill/skills",
                    "Tool Skills",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
                tool_capability(
                    "shared-skills",
                    ToolCapabilityKind::Skill,
                    ToolCapabilityScope::Shared,
                    ToolCapabilityAccess::ReadOnly,
                    ToolCapabilityFormat::SkillDirectory,
                    "/tmp/shared-skills",
                    "Shared Skills",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
            ],
        };
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)]);

        let tool = registry.detect_all().pop().expect("expected detected tool");

        assert_eq!(tool.primary_config_dir, "/tmp/projection-skill");
        assert_eq!(tool.skills_dir, "/tmp/projection-skill/skills");
        assert_eq!(
            tool.read_paths,
            vec![
                "/tmp/projection-skill/skills".to_string(),
                "/tmp/shared-skills".to_string()
            ]
        );
        assert_eq!(tool.managed_anchor, "/tmp/projection-skill/skills");
        assert!(tool.supports_generic_skills);
    }

    #[test]
    fn present_tool_uses_user_skill_dir_override_for_skill_health_and_default_path() {
        let tmp = tempfile::tempdir().unwrap();
        let default_skills = tmp.path().join("default-missing-skills");
        let override_skills = tmp.path().join("override-skills");
        std::fs::create_dir_all(&override_skills).unwrap();
        let mut config = crate::platform::config::default_config();
        config.tool_paths.insert(
            "projection-skill".to_string(),
            crate::platform::config::ToolPaths {
                config_dir: String::new(),
                skills_dir: override_skills.to_string_lossy().to_string(),
            },
        );
        let adapter = ProjectionSkillAdapter {
            capabilities: vec![tool_capability(
                "tool-skills",
                ToolCapabilityKind::Skill,
                ToolCapabilityScope::Tool,
                ToolCapabilityAccess::Writable,
                ToolCapabilityFormat::SkillDirectory,
                default_skills.to_string_lossy().as_ref(),
                "Tool Skills",
                ToolCapabilitySourceConfidence::OfficialDocs,
                "test",
            )],
        };
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)]);

        let tool = registry
            .detect_all_for_config(&config)
            .pop()
            .expect("expected detected tool");

        assert_eq!(
            tool.skills_dir,
            override_skills.to_string_lossy().to_string()
        );
        assert_eq!(tool.primary_skills_health, PrimaryConfigHealth::Ok);
    }

    #[test]
    fn present_tool_reports_visible_source_path_health() {
        let tmp = tempfile::tempdir().unwrap();
        let missing_rule_dir = tmp.path().join("missing-rules");
        let missing_global_rule = tmp.path().join("missing-global.md");
        let missing_mcp = tmp.path().join("missing-mcp.json");
        let existing_config = tmp.path().join("settings.json");
        std::fs::write(&existing_config, "{}").unwrap();
        let adapter = ProjectionSkillAdapter {
            capabilities: vec![
                tool_capability(
                    "rules",
                    ToolCapabilityKind::Rule,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Directory,
                    missing_rule_dir.to_string_lossy().as_ref(),
                    "Rules",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
                tool_capability(
                    "global-rule",
                    ToolCapabilityKind::Rule,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Markdown,
                    missing_global_rule.to_string_lossy().as_ref(),
                    "Global Rule",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
                tool_capability(
                    "mcp",
                    ToolCapabilityKind::Mcp,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Json,
                    missing_mcp.to_string_lossy().as_ref(),
                    "MCP",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
                tool_capability(
                    "settings",
                    ToolCapabilityKind::OrdinaryConfig,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Json,
                    existing_config.to_string_lossy().as_ref(),
                    "Settings",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
            ],
        };
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)]);

        let tool = registry.detect_all().pop().expect("expected detected tool");

        assert_eq!(tool.rule_directory_health, PrimaryConfigHealth::Missing);
        assert_eq!(tool.global_rule_file_health, PrimaryConfigHealth::Missing);
        assert_eq!(tool.mcp_config_health, PrimaryConfigHealth::Missing);
        assert_eq!(tool.tool_config_health, PrimaryConfigHealth::Ok);
    }

    #[test]
    fn a_chosen_global_rule_file_is_the_one_whose_health_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let default_rule_dir = tmp.path().join("rules");
        let default_global_rule = tmp.path().join("CLAUDE.md");
        let default_mcp = tmp.path().join("mcp.json");
        let default_config = tmp.path().join("settings.json");
        std::fs::create_dir_all(&default_rule_dir).unwrap();
        std::fs::write(&default_global_rule, "").unwrap();
        std::fs::write(&default_mcp, "{}").unwrap();
        std::fs::write(&default_config, "{}").unwrap();
        let custom_global_rule = tmp.path().join("CLAUDE.md1");
        let mut config = crate::platform::config::default_config();
        config.tool_capability_overrides.insert(
            "projection-skill".to_string(),
            crate::platform::config::ToolCapabilityOverrides {
                custom_global_rule_target: Some(custom_global_rule.to_string_lossy().to_string()),
                ..Default::default()
            },
        );
        let adapter = ProjectionSkillAdapter {
            capabilities: vec![
                tool_capability(
                    "rules",
                    ToolCapabilityKind::Rule,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Directory,
                    default_rule_dir.to_string_lossy().as_ref(),
                    "Rules",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
                tool_capability(
                    "global-rule",
                    ToolCapabilityKind::Rule,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Markdown,
                    default_global_rule.to_string_lossy().as_ref(),
                    "Global Rule",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
                tool_capability(
                    "mcp",
                    ToolCapabilityKind::Mcp,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Json,
                    default_mcp.to_string_lossy().as_ref(),
                    "MCP",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
                tool_capability(
                    "settings",
                    ToolCapabilityKind::OrdinaryConfig,
                    ToolCapabilityScope::Global,
                    ToolCapabilityAccess::Writable,
                    ToolCapabilityFormat::Json,
                    default_config.to_string_lossy().as_ref(),
                    "Settings",
                    ToolCapabilitySourceConfidence::OfficialDocs,
                    "test",
                ),
            ],
        };
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)]);

        let tool = registry
            .detect_all_for_config(&config)
            .pop()
            .expect("expected detected tool");

        assert_eq!(tool.global_rule_file_health, PrimaryConfigHealth::Missing);
        assert_eq!(tool.rule_directory_health, PrimaryConfigHealth::Ok);
        assert_eq!(tool.mcp_config_health, PrimaryConfigHealth::Ok);
        assert_eq!(tool.tool_config_health, PrimaryConfigHealth::Ok);
    }

    #[test]
    fn detected_tool_managed_anchor_requires_writable_skill_projection() {
        let adapter = ProjectionSkillAdapter {
            capabilities: vec![tool_capability(
                "tool-skills",
                ToolCapabilityKind::Skill,
                ToolCapabilityScope::Tool,
                ToolCapabilityAccess::ReadOnly,
                ToolCapabilityFormat::SkillDirectory,
                "/tmp/projection-skill/skills",
                "Tool Skills",
                ToolCapabilitySourceConfidence::OfficialDocs,
                "test",
            )],
        };
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(adapter)]);

        let tool = registry.detect_all().pop().expect("expected detected tool");

        assert_eq!(tool.skills_dir, "/tmp/projection-skill/skills");
        assert_eq!(tool.managed_anchor, "");
        assert!(!tool.supports_generic_skills);
    }

    #[test]
    fn declared_market_capabilities_represent_uncertain_and_unsupported_states() {
        let home = std::path::Path::new("/tmp/modus-home");
        let mut adapters = declared_market_adapters(home);
        adapters.push(continue_adapter::create(home));
        let find_adapter = |id: &str| {
            adapters
                .iter()
                .find(|adapter| adapter.id() == id)
                .expect("expected declared adapter")
        };

        let continue_capabilities = find_adapter("continue").capabilities();
        assert!(!continue_capabilities
            .iter()
            .any(|capability| capability.kind == ToolCapabilityKind::OrdinaryConfig));
        let continue_mcp = continue_capabilities
            .iter()
            .find(|capability| capability.id == "mcp-config")
            .expect("expected Continue MCP capability");
        assert_eq!(continue_mcp.access, ToolCapabilityAccess::ReadOnly);

        let windsurf_capabilities = find_adapter("windsurf").capabilities();
        let mcp_support = windsurf_capabilities
            .iter()
            .find(|capability| capability.id == "mcp-config")
            .expect("expected Windsurf MCP capability");
        assert_eq!(mcp_support.access, ToolCapabilityAccess::Writable);
        assert_eq!(mcp_support.format, ToolCapabilityFormat::Json);
        assert_eq!(
            mcp_support.source_path,
            "/tmp/modus-home/.codeium/windsurf/mcp_config.json"
        );
        let mcp_projection = capability_projections::project_capability(
            "windsurf",
            capability_projections::ToolCapabilityModule::Mcp,
            mcp_support,
        );
        assert!(mcp_projection.allows(&capability_projections::ToolCapabilityAction::Save));
        assert!(!mcp_projection.allows(&capability_projections::ToolCapabilityAction::Sync));

        let skills = windsurf_capabilities
            .iter()
            .find(|capability| capability.id == "skills")
            .expect("expected Windsurf Skill capability");
        assert_eq!(skills.access, ToolCapabilityAccess::Writable);
        assert_eq!(
            skills.source_path,
            "/tmp/modus-home/.codeium/windsurf/skills"
        );
        let shared_skills = windsurf_capabilities
            .iter()
            .find(|capability| capability.id == "shared-skills")
            .expect("expected Windsurf shared Skill capability");
        assert_eq!(shared_skills.access, ToolCapabilityAccess::ReadOnly);
        assert_eq!(
            shared_skills.source_confidence,
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior
        );
        let ordinary_config = windsurf_capabilities
            .iter()
            .find(|capability| capability.id == "ordinary-config")
            .expect("expected Windsurf ordinary config boundary");
        assert_eq!(ordinary_config.access, ToolCapabilityAccess::Unsupported);
        assert_eq!(
            ordinary_config.diagnostics,
            vec![ToolSourceDiagnosticState::Unsupported]
        );
    }

    #[test]
    fn grok_build_keeps_cursor_identity_and_limits_rules_to_user_files() {
        let adapters = declared_market_adapters(std::path::Path::new("/tmp/modus-home"));
        let cursor = adapters
            .iter()
            .find(|adapter| adapter.id() == "cursor")
            .expect("expected Cursor declared adapter");
        let capabilities = cursor.capabilities();

        assert_eq!(cursor.name(), "Grok Build");
        assert!(capabilities
            .iter()
            .filter(|c| c.kind == ToolCapabilityKind::Rule)
            .all(|c| c.source_path.starts_with("/tmp/modus-home/")
                && !c.source_path.ends_with(".cursorrules")));
        assert!(capabilities.iter().any(|capability| {
            capability.id == "ordinary-config"
                && capability.source_path == "/tmp/modus-home/.cursor/cli-config.json"
        }));
    }

    #[test]
    fn trae_variant_adapters_use_verified_runtime_capability_boundaries() {
        let adapters = declared_market_adapters(std::path::Path::new("/tmp/modus-home"));
        let trae = adapters
            .iter()
            .find(|adapter| adapter.id() == "trae")
            .expect("expected Trae declared adapter");
        assert_eq!(trae.icon(), "trae");
        let trae_capabilities = trae.capabilities();
        let trae_user_rules = trae_capabilities
            .iter()
            .find(|capability| capability.id == "user-rules")
            .expect("expected Trae user rules capability");
        assert_eq!(trae_user_rules.access, ToolCapabilityAccess::Writable);
        assert_eq!(
            trae_user_rules.source_confidence,
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior
        );
        assert!(!capability_projections::project_capability(
            "trae",
            capability_projections::ToolCapabilityModule::Rules,
            trae_user_rules,
        )
        .allows(&capability_projections::ToolCapabilityAction::Inject));
        let trae_skills = trae_capabilities
            .iter()
            .find(|capability| capability.id == "skills")
            .expect("expected Trae Skill capability");
        assert_eq!(trae_skills.access, ToolCapabilityAccess::Writable);
        let trae_skill_projection = capability_projections::project_capability(
            "trae",
            capability_projections::ToolCapabilityModule::Skills,
            trae_skills,
        );
        assert_eq!(
            trae_skill_projection.source_role,
            capability_projections::ToolCapabilitySourceRole::SkillToolDirectory
        );
        assert_eq!(
            trae_skill_projection.evidence.source_path,
            "/tmp/modus-home/.trae/skills"
        );
        assert!(
            trae_skill_projection.allows(&capability_projections::ToolCapabilityAction::Install)
        );
        let trae_shared_skills = trae_capabilities
            .iter()
            .find(|capability| capability.id == "shared-skills")
            .expect("expected Trae shared Skill evidence");
        assert_eq!(trae_shared_skills.access, ToolCapabilityAccess::ReadOnly);
        assert!(capability_projections::project_capability(
            "trae",
            capability_projections::ToolCapabilityModule::Skills,
            trae_shared_skills,
        )
        .allows(&capability_projections::ToolCapabilityAction::View));

        let trae_cn = adapters
            .iter()
            .find(|adapter| adapter.id() == "trae-cn")
            .expect("expected Trae CN declared adapter");
        assert!(trae_cn.supports_generic_skills());
        assert!(trae_cn.allow_external_generic_symlink());
        let trae_cn_capabilities = trae_cn.capabilities();
        let trae_cn_rules = trae_cn_capabilities
            .iter()
            .find(|capability| capability.id == "user-rules")
            .expect("expected Trae CN Rules capability");
        assert_eq!(trae_cn_rules.access, ToolCapabilityAccess::Writable);
        assert!(!capability_projections::project_capability(
            "trae-cn",
            capability_projections::ToolCapabilityModule::Rules,
            trae_cn_rules,
        )
        .allows(&capability_projections::ToolCapabilityAction::Inject));
        let trae_cn_shared_skills = trae_cn_capabilities
            .iter()
            .find(|capability| capability.id == "shared-skills")
            .expect("expected Trae CN shared Skill evidence");
        assert_eq!(trae_cn_shared_skills.access, ToolCapabilityAccess::ReadOnly);
        assert_eq!(
            trae_cn_shared_skills.source_confidence,
            ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior
        );
        assert!(capability_projections::project_capability(
            "trae-cn",
            capability_projections::ToolCapabilityModule::Skills,
            trae_cn_shared_skills,
        )
        .allows(&capability_projections::ToolCapabilityAction::View));
        let trae_cn_mcp = trae_cn_capabilities
            .iter()
            .find(|capability| capability.id == "mcp-config")
            .expect("expected Trae CN MCP capability");
        assert!(capability_projections::project_capability(
            "trae-cn",
            capability_projections::ToolCapabilityModule::Mcp,
            trae_cn_mcp,
        )
        .allows(&capability_projections::ToolCapabilityAction::Save));
    }

    fn adapter_file_stem_for_tool_id(tool_id: &str) -> String {
        tool_id.replace('-', "_")
    }

    fn adapter_entry_file_stems() -> Vec<String> {
        let adapter_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("adapters");
        let mut entries = std::fs::read_dir(adapter_dir)
            .unwrap()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                    path.file_stem()
                        .map(|stem| stem.to_string_lossy().to_string())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        entries.sort();
        entries
    }

    #[test]
    fn every_builtin_tool_has_visible_adapter_entry_file() {
        let mut expected = crate::platform::tool_catalog::registry::known_ids()
            .into_iter()
            .map(|id| adapter_file_stem_for_tool_id(&id))
            .collect::<Vec<_>>();
        expected.sort();

        assert_eq!(adapter_entry_file_stems(), expected);
    }

    #[test]
    fn adapter_directory_contains_only_tool_entry_files() {
        let expected = adapter_entry_file_stems();
        let supported = crate::platform::tool_catalog::registry::known_ids()
            .into_iter()
            .map(|id| adapter_file_stem_for_tool_id(&id))
            .collect::<std::collections::BTreeSet<_>>();

        assert!(expected.iter().all(|entry| supported.contains(entry)));
    }

    #[test]
    fn active_tools_have_editable_user_sources_in_each_domain() {
        let temp = tempfile::tempdir().unwrap();
        for root in [".workbuddy", ".workbuddy-ai"] {
            std::fs::create_dir_all(temp.path().join(root)).unwrap();
            std::fs::write(temp.path().join(root).join("SOUL.md"), "device").unwrap();
        }
        std::fs::create_dir_all(temp.path().join(".openclaw/workspace")).unwrap();
        let mut missing = Vec::new();
        let mut count = 0;
        for adapter in builtin_tool_adapters(temp.path()) {
            if adapter.id() == "windsurf" {
                continue;
            }
            count += 1;
            let caps = adapter.capabilities();
            for kind in [
                ToolCapabilityKind::Rule,
                ToolCapabilityKind::Skill,
                ToolCapabilityKind::Mcp,
                ToolCapabilityKind::OrdinaryConfig,
            ] {
                if !caps.iter().any(|cap| {
                    cap.kind == kind
                        && cap.scope != ToolCapabilityScope::Project
                        && cap.is_readable()
                        && cap.has_supported_action(&ToolCapabilityAction::Save)
                }) {
                    missing.push(format!("{} {kind:?}", adapter.id()));
                }
            }
        }
        assert_eq!(count, 21);
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn runtime_builtin_registry_matches_current_support_catalog_ids() {
        let mut registered = builtin_tool_adapters(std::path::Path::new("/tmp/modus-home"))
            .into_iter()
            .map(|adapter| adapter.id().to_string())
            .collect::<Vec<_>>();
        registered.sort();

        let deferred = deferred_research_tool_ids();
        let mut expected = crate::platform::tool_catalog::registry::known_ids()
            .into_iter()
            .filter(|id| !deferred.contains(id))
            .collect::<Vec<_>>();
        expected.sort();

        assert_eq!(registered, expected);
    }
}
