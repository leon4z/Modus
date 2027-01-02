// Purpose: Declarative adapters for tools whose first support phase is capability discovery.

use super::{Member,
    command_exists, discover_rule_sources_for_adapter, get_file_modified, AgentFolder, Folders,
    MacAppInventory,
    RuleFormat, RuleSource, ToolAdapter, ToolCapability, ToolCapabilityAccess,
    ToolCapabilityActionEvidence, ToolCapabilityFormat, ToolCapabilityKind, ToolCapabilityScope,
    ToolCapabilitySourceConfidence, ToolCapabilitySourceKind, ToolCapabilitySupportingSource,
    ToolPresence, ToolSourceDiagnosticState,
};
use crate::platform::tool_capabilities::ToolCapabilityAction;
use crate::platform::tool_catalog::{capabilities as catalog_capabilities, registry};
use std::borrow::Cow;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct RuleFileDeclaration {
    pub label: &'static str,
    pub relative_path: &'static str,
    pub format: RuleFormat,
}

#[derive(Debug, Clone)]
pub struct DeclaredCapability {
    pub id: &'static str,
    pub kind: ToolCapabilityKind,
    pub scope: ToolCapabilityScope,
    pub access: ToolCapabilityAccess,
    pub format: ToolCapabilityFormat,
    pub source_path: String,
    pub label: &'static str,
    pub diagnostics: Vec<ToolSourceDiagnosticState>,
    pub source_confidence: ToolCapabilitySourceConfidence,
    pub notes: &'static str,
    pub source_kind: ToolCapabilitySourceKind,
    pub primary_config_dir: Option<String>,
    pub supporting_sources: Vec<ToolCapabilitySupportingSource>,
    pub action_evidence: Vec<ToolCapabilityActionEvidence>,
}

impl DeclaredCapability {
    fn is_existing_only_rule_file(&self) -> bool {
        let allows = |action| {
            self.action_evidence
                .iter()
                .any(|e| e.supported && e.action == action)
        };
        self.kind == ToolCapabilityKind::Rule
            && self.format == ToolCapabilityFormat::Markdown
            && allows(ToolCapabilityAction::Save)
            && !allows(ToolCapabilityAction::Create)
    }
}

pub struct DeclaredToolAdapter {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    config_dir: PathBuf,
    primary_config_dir: Option<PathBuf>,
    agent_folders: Vec<(PathBuf, &'static [&'static str])>,
    folders: Folders,
    detection_paths: Vec<PathBuf>,
    mac_app_home: Option<PathBuf>,
    mac_app_probes: Vec<(&'static str, Option<u64>)>,
    mac_ide_probes: Vec<(&'static str, Option<u64>)>,
    detection_commands: Vec<&'static str>,
    cli_probe: Option<fn() -> bool>,
    rules: Vec<RuleFileDeclaration>,
    skills_dir: Option<PathBuf>,
    supports_generic_skills: bool,
    allow_external_generic_symlink: bool,
    capabilities: Vec<DeclaredCapability>,
    existing_rules: Option<Box<dyn Fn(&Path) -> Vec<ToolCapability> + Send + Sync>>,
    members: Option<(PathBuf, MembersIn, fn(&Path) -> Box<dyn ToolAdapter>)>,
}

/// Lists the members below the folder of an agent.
type MembersIn = fn(&Path) -> Vec<Member>;

impl DeclaredToolAdapter {
    pub fn new(
        id: &'static str,
        name: &'static str,
        icon: &'static str,
        config_dir: PathBuf,
        capabilities: Vec<DeclaredCapability>,
    ) -> Self {
        Self {
            id,
            name,
            icon,
            config_dir,
            primary_config_dir: None,
            agent_folders: vec![],
            folders: Folders::default(),
            detection_paths: vec![],
            mac_app_home: None,
            mac_app_probes: vec![],
            mac_ide_probes: vec![],
            detection_commands: vec![],
            cli_probe: None,
            rules: vec![],
            skills_dir: None,
            supports_generic_skills: false,
            allow_external_generic_symlink: false,
            capabilities,
            existing_rules: None,
            members: None,
        }
    }

    /// For agents whose members each have a whole copy of the configuration directory.
    pub fn with_members(mut self, home: &Path, list: MembersIn, create: fn(&Path) -> Box<dyn ToolAdapter>) -> Self {
        self.members = Some((home.to_path_buf(), list, create));
        self
    }

    fn cli_detected(&self) -> bool {
        self.cli_probe.is_some_and(|probe| probe())
            || self.detection_commands.iter().any(|command| command_exists(command))
    }

    fn scan_apps(&self) -> MacAppInventory {
        self.mac_app_home.as_deref()
            .map(|home| MacAppInventory::scan(&MacAppInventory::standard_directories(home)))
            .unwrap_or_default()
    }

    pub fn with_existing_rules(
        mut self,
        discover: impl Fn(&Path) -> Vec<ToolCapability> + Send + Sync + 'static,
    ) -> Self {
        self.existing_rules = Some(Box::new(discover));
        self
    }

    /// Only for agents where this is not simply the configuration directory.
    pub fn with_agent_folder(mut self, path: PathBuf, clients: &'static [&'static str]) -> Self {
        self.agent_folders.push((path, clients));
        self
    }

    /// The sources at the places Settings gave them. Those in a missing folder are left out.
    fn placed_capabilities(&self) -> Cow<'_, [DeclaredCapability]> {
        if self.folders.is_empty() {
            return Cow::Borrowed(&self.capabilities);
        }
        let place = |capability: &DeclaredCapability| {
            let mut capability = capability.clone();
            capability.source_path = self.folders.usable_source(&capability.source_path)?;
            if let Some(dir) = &mut capability.primary_config_dir {
                *dir = self.folders.usable_source(dir)?;
            }
            for source in &mut capability.supporting_sources {
                source.source_path = self.folders.usable_source(&source.source_path)?;
            }
            Some(capability)
        };
        Cow::Owned(self.capabilities.iter().filter_map(place).collect())
    }

    pub fn with_skills_dir(mut self, skills_dir: PathBuf) -> Self {
        self.skills_dir = Some(skills_dir);
        self
    }

    pub fn with_generic_skills(mut self, allow_external_generic_symlink: bool) -> Self {
        self.supports_generic_skills = true;
        self.allow_external_generic_symlink = allow_external_generic_symlink;
        self
    }

    pub fn with_external_generic_symlink(mut self) -> Self {
        self.allow_external_generic_symlink = true;
        self
    }

    pub fn with_detection_commands(mut self, commands: &[&'static str]) -> Self {
        self.detection_commands = commands.to_vec();
        self
    }

    pub fn with_primary_config_dir(mut self, config_dir: PathBuf) -> Self {
        self.primary_config_dir = Some(config_dir);
        self
    }

    pub fn with_detection_paths(mut self, paths: &[PathBuf]) -> Self {
        self.detection_paths = paths.to_vec();
        self
    }

    pub fn with_cli_probe(mut self, probe: fn() -> bool) -> Self {
        self.cli_probe = Some(probe);
        self
    }

    pub fn with_mac_ide(
        mut self,
        home: &Path,
        bundle_id: &'static str,
        major: Option<u64>,
    ) -> Self {
        self.mac_app_home = Some(home.to_path_buf());
        self.mac_ide_probes.push((bundle_id, major));
        self
    }

    pub fn with_mac_app(
        mut self,
        home: &Path,
        bundle_id: &'static str,
        major: Option<u64>,
    ) -> Self {
        self.mac_app_home = Some(home.to_path_buf());
        self.mac_app_probes.push((bundle_id, major));
        self
    }
}

pub fn adapter_from_catalog(id: &'static str, home: &Path) -> DeclaredToolAdapter {
    let definition = registry::definition(id).expect("missing catalog definition");
    let mut adapter = DeclaredToolAdapter::new(
        definition.id,
        definition.name,
        definition.icon,
        definition.config_dir.resolve_path(home),
        catalog_capabilities::declared_capabilities_for_tool(definition, home),
    );
    if let Some(skills_dir) = definition.skills_dir {
        adapter = adapter.with_skills_dir(skills_dir.resolve_path(home));
    }
    if definition.supports_generic_skills {
        adapter = adapter.with_generic_skills(definition.allow_external_generic_symlink);
    } else if definition.allow_external_generic_symlink {
        adapter = adapter.with_external_generic_symlink();
    }
    adapter
}

impl ToolAdapter for DeclaredToolAdapter {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        self.name
    }

    fn icon(&self) -> &str {
        self.icon
    }

    fn config_dir(&self) -> PathBuf {
        self.folders.path(&self.config_dir)
    }

    fn default_config_dir(&self) -> PathBuf {
        self.config_dir.clone()
    }

    fn agent_folders(&self) -> Vec<AgentFolder> {
        let only: &[(PathBuf, &[&str])] = &[(self.config_dir.clone(), &[])];
        let all = if self.agent_folders.is_empty() { only } else { &self.agent_folders };
        all.iter()
            .map(|(default, clients)| AgentFolder {
                path: self.folders.path(default),
                default: default.clone(),
                clients,
            })
            .collect()
    }

    fn follow_folders(&mut self, folders: Folders) {
        self.folders = folders;
    }

    fn members(&self) -> Vec<Member> {
        self.members.as_ref().map(|(_, list, _)| list(&self.config_dir())).unwrap_or_default()
    }

    fn for_member(&self, member: &Member) -> Option<Box<dyn ToolAdapter>> {
        let (home, _, create) = self.members.as_ref()?;
        let mut adapter = create(home);
        let moved = (self.config_dir.to_str()?, member.root.to_str()?);
        adapter.follow_folders(Folders::new(home, [moved]));
        // A folder that Modus would not accept in Settings must not fall back to the default one.
        (adapter.config_dir() == member.root).then_some(adapter)
    }

    fn primary_config_dir(&self) -> PathBuf {
        let default = self
            .primary_config_dir
            .clone()
            .or_else(|| {
                self.capabilities.iter().find_map(|capability| {
                    capability.primary_config_dir.as_ref().map(PathBuf::from)
                })
            })
            .unwrap_or_else(|| self.config_dir.clone());
        self.folders.path(&default)
    }

    fn private_source_paths(&self) -> Vec<PathBuf> {
        use crate::platform::tool_catalog::availability::source_path;
        std::iter::once(self.config_dir())
            .chain(self.skills_dir())
            .chain(self.placed_capabilities().iter()
                .filter(|cap| self.id != "trae-cn" || !cap.id.starts_with("trae-cli-"))
                .filter(|capability| !matches!(capability.scope, ToolCapabilityScope::Project | ToolCapabilityScope::Shared))
                .flat_map(|capability| {
                    source_path(&capability.source_path).into_iter().chain(capability.supporting_sources.iter()
                        .filter_map(|source| source_path(&source.source_path)))
                }))
            .filter(|path| path.is_absolute())
            .collect()
    }

    fn detect(&self) -> bool {
        self.presence().detected
    }

    fn presence(&self) -> ToolPresence {
        self.presence_with_apps(&self.scan_apps())
    }

    fn presence_with_apps(&self, apps: &MacAppInventory) -> ToolPresence {
        if registry::is_trae_desktop(self.id) {
            return crate::adapters::trae::Clients::detect(self.id, apps, self.cli_detected()).presence;
        }
        let has_explicit_probe = !self.detection_paths.is_empty()
            || !self.detection_commands.is_empty()
            || self.cli_probe.is_some()
            || !self.mac_ide_probes.is_empty()
            || !self.mac_app_probes.is_empty();
        if has_explicit_probe {
            ToolPresence::from_clients(
                self.detection_paths.iter().any(|path| path.exists())
                    || self.mac_app_probes.iter().any(|(id, major)| apps.matches(id, *major)),
                self.mac_ide_probes.iter().any(|(id, major)| apps.matches(id, *major)),
                self.cli_detected(),
            )
        } else {
            ToolPresence::unlabeled(self.config_dir().exists())
        }
    }

    fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
        let mut sources = vec![];
        let mut seen = HashSet::new();
        for declaration in &self.rules {
            let path = self.config_dir().join(declaration.relative_path);
            if !path.exists() {
                continue;
            }
            let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            sources.push(RuleSource {
                path: path.to_string_lossy().to_string(),
                format: declaration.format.clone(),
                content,
                last_modified: get_file_modified(&path),
                label: declaration.label.to_string(),
                group: String::new(),
                diagnostic: None,
            });
            seen.insert(path);
        }

        for source in discover_rule_sources_for_adapter(self.id(), &self.capabilities())? {
            let path = PathBuf::from(&source.path);
            if seen.insert(path) {
                sources.push(source);
            }
        }
        Ok(sources)
    }

    fn write_rule(&self, path: &str, content: &str) -> Result<(), String> {
        let target = PathBuf::from(shellexpand::tilde(path).to_string());
        write_registered_rule(self, &target, content)
    }

    fn skills_dir(&self) -> Option<PathBuf> {
        self.folders.usable(self.skills_dir.as_deref()?)
    }

    fn supports_generic_skills(&self) -> bool {
        self.supports_generic_skills
    }

    fn allow_external_generic_symlink(&self) -> bool {
        self.allow_external_generic_symlink
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        let apps = if registry::is_trae_desktop(self.id) && self.cli_detected() {
            self.scan_apps()
        } else {
            MacAppInventory::default()
        };
        self.capabilities_with_apps(&apps)
    }

    fn capabilities_with_apps(&self, apps: &MacAppInventory) -> Vec<ToolCapability> {
        let clients = registry::is_trae_desktop(self.id)
            .then(|| crate::adapters::trae::Clients::detect(self.id, apps, self.cli_detected()));
        let declared = self.placed_capabilities();
        declared
            .iter()
            .filter(|cap| clients.as_ref().is_none_or(|clients| clients.includes(cap.id)))
            .filter_map(|capability| {
                // Optional native client files are discovered again on each refresh.
                if matches!(
                    capability.id,
                    "trae-cli-mcp"
                        | "codebuddy-cli-mcp"
                        | "trae-cli-config"
                        | "trae-cli-agents"
                        | "trae-cli-override"
                        | "opencode-cli"
                        | "opencode-tui"
                        | "opencode-tui-jsonc"
                ) {
                    let path = Path::new(capability.source_path.split('#').next()?);
                    if !path.is_file()
                        || !crate::platform::config_writeback::Snapshot::is_direct(path)
                    {
                        return None;
                    }
                }
                if matches!(
                    capability.id,
                    "cli-skills" | "gemini-skills" | "trae-cli-skills"
                ) {
                    let path = Path::new(&capability.source_path);
                    if !path.is_dir()
                        || !crate::platform::config_writeback::Snapshot::is_direct(path)
                    {
                        return None;
                    }
                }
                if (self.id == "deepseek-harness"
                    && matches!(capability.kind, ToolCapabilityKind::OrdinaryConfig | ToolCapabilityKind::Mcp))
                    || (self.id == "antigravity-2" && capability.kind == ToolCapabilityKind::OrdinaryConfig)
                {
                    let path = capability.source_path.split('#').next()?;
                    if !crate::platform::config_writeback::Snapshot::is_direct(Path::new(path)) {
                        return None;
                    }
                }
                let mut access = capability.access.clone();
                let mut action_evidence = capability.action_evidence.clone();
                // A directory at a fixed Markdown path is never a declared rule tree.
                if capability.kind == ToolCapabilityKind::Rule
                    && capability.format == ToolCapabilityFormat::Markdown
                    && Path::new(&capability.source_path).is_dir()
                {
                    return None;
                }
                if capability.is_existing_only_rule_file() {
                    let path = Path::new(&capability.source_path);
                    let metadata = fs::symlink_metadata(path).ok()?;
                    // Keep linked files visible without following a link for writes or
                    // treating a directory occupying the fixed path as a rule tree.
                    if metadata.is_symlink() && path.is_file() {
                        access = ToolCapabilityAccess::ReadOnly;
                        action_evidence.retain(|entry| {
                            matches!(
                                entry.action,
                                ToolCapabilityAction::View
                                    | ToolCapabilityAction::Read
                                    | ToolCapabilityAction::Diagnose
                            )
                        });
                    } else if !metadata.is_file() {
                        return None;
                    }
                }
                let mut projected = ToolCapability {
                    id: capability.id.to_string(),
                    kind: capability.kind.clone(),
                    scope: capability.scope.clone(),
                    access,
                    format: capability.format.clone(),
                    source_path: capability.source_path.clone(),
                    label: self.folders.label(capability.label),
                    diagnostics: capability.diagnostics.clone(),
                    source_confidence: capability.source_confidence.clone(),
                    notes: capability.notes.to_string(),
                    source_kind: capability.source_kind.clone(),
                    primary_config_dir: capability.primary_config_dir.clone(),
                    supporting_sources: capability.supporting_sources.clone(),
                    action_evidence,
                };
                if capability.id == "agents-rule" {
                    // On case-insensitive volumes use the same spelling as the directory scan.
                    let path = Path::new(&capability.source_path);
                    if path.is_file() && !path.is_symlink() {
                        let actual = path.canonicalize().ok()?;
                        if actual.extension() != path.extension() {
                            return None;
                        }
                        let name = actual.file_name()?;
                        projected.source_path = path.with_file_name(name).to_string_lossy().into_owned();
                        projected.label = projected.label.replace(
                            path.file_name()?.to_str()?, name.to_str()?,
                        );
                    }
                }
                if capability.id == "shared-skills" {
                    if let Some(clients) = &clients {
                        clients.project_shared_skills(&mut projected, &declared);
                    }
                }
                Some(projected)
            })
            .chain(
                self.existing_rules
                    .iter()
                    .zip(self.folders.usable(&self.config_dir))
                    .flat_map(|(discover, dir)| discover(&dir)),
            )
            .collect()
    }
}

pub(crate) fn write_registered_rule(
    adapter: &dyn ToolAdapter,
    target: &Path,
    content: &str,
) -> Result<(), String> {
    use crate::platform::tool_capabilities::{effective_capabilities, rule_sources};
    let capabilities = effective_capabilities::resolve_effective_capabilities(
        adapter.id(),
        &adapter.capabilities(),
        &crate::platform::config::load_config(),
    );
    let matches = rule_sources::rule_capabilities_matching_path_for_adapter(
        adapter.id(),
        &capabilities,
        target,
    );
    if matches.is_empty() {
        return Err("Rule writing is not enabled for this target".into());
    }
    if matches.iter().any(|cap| {
        cap.action_evidence.is_empty() || cap.has_supported_action(&ToolCapabilityAction::Create)
    }) {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        return fs::write(target, content).map_err(|e| e.to_string());
    }
    // A save-only source can disappear between discovery and opening.
    let mut options = fs::OpenOptions::new();
    options.write(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options.open(target).map_err(|e| e.to_string())?;
    file.try_lock().map_err(|e| e.to_string())?;
    file.write_all(content.as_bytes())
        .and_then(|_| file.set_len(content.len() as u64))
        .map_err(|e| e.to_string())
}

/// The folder an agent keeps its files in. `value` replaces the default and has to be usable.
pub(crate) fn resolve_home(home: &Path, value: Option<&OsStr>, default: &str) -> Option<PathBuf> {
    let resolved = declared_home(home, value, default)?;
    if value.is_none() {
        return Some(resolved);
    }
    let directory_or_missing = match resolved.symlink_metadata() {
        Ok(_) => resolved.is_dir(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    };
    directory_or_missing.then_some(resolved)
}

pub(crate) fn declared_home(home: &Path, value: Option<&OsStr>, default: &str) -> Option<PathBuf> {
    let Some(value) = value else {
        return Some(home.join(default));
    };
    let value = value.to_str()?.trim();
    if value.contains(['#', '*']) {
        return None;
    }
    let resolved = match value.strip_prefix("~/") {
        Some(relative) if Path::new(relative).is_relative() && !relative.is_empty() => {
            home.join(relative)
        }
        _ => PathBuf::from(value),
    };
    (resolved.is_absolute()
        && !resolved
            .components()
            .any(|component| component == Component::ParentDir))
    .then_some(resolved)
}

pub(crate) fn existing_rule(id: String, label: String, path: &Path) -> Option<ToolCapability> {
    if !path.symlink_metadata().ok()?.is_file() || path.to_str()?.contains(['#', '*']) {
        return None;
    }
    let source = native_user_source(
        "existing-rule",
        ToolCapabilityKind::Rule,
        ToolCapabilityScope::Global,
        ToolCapabilityFormat::Markdown,
        path,
        "Existing rule",
        &[ToolCapabilityAction::Edit, ToolCapabilityAction::Save],
    );
    Some(ToolCapability {
        id,
        label,
        kind: source.kind,
        scope: source.scope,
        access: source.access,
        format: source.format,
        source_path: source.source_path,
        diagnostics: source.diagnostics,
        source_confidence: source.source_confidence,
        notes: source.notes.into(),
        source_kind: source.source_kind,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: source.action_evidence,
    })
}

pub fn file_diagnostics() -> Vec<ToolSourceDiagnosticState> {
    vec![
        ToolSourceDiagnosticState::Missing,
        ToolSourceDiagnosticState::Empty,
        ToolSourceDiagnosticState::Loaded,
        ToolSourceDiagnosticState::Unreadable,
        ToolSourceDiagnosticState::Malformed,
    ]
}

pub fn directory_diagnostics() -> Vec<ToolSourceDiagnosticState> {
    vec![
        ToolSourceDiagnosticState::Missing,
        ToolSourceDiagnosticState::Loaded,
        ToolSourceDiagnosticState::Unreadable,
    ]
}

pub(crate) fn ide_settings(home: &Path, app: &str) -> DeclaredCapability {
    native_user_source(
        "ide-settings",
        ToolCapabilityKind::OrdinaryConfig,
        ToolCapabilityScope::Global,
        ToolCapabilityFormat::Jsonc,
        &home
            .join("Library/Application Support")
            .join(app)
            .join("User/settings.json"),
        "IDE · settings.json",
        &[ToolCapabilityAction::Edit, ToolCapabilityAction::Save],
    )
}

// Opt in only for a verified user directory whose Markdown files load by default.
pub(crate) fn agents_markdown_target(directory: &Path) -> DeclaredCapability {
    const FILENAME: &str = "AGENTS.md";
    use ToolCapabilityAction::{Create, Edit, Inject, Save};
    native_user_source(
        "agents-rule",
        ToolCapabilityKind::Rule,
        ToolCapabilityScope::Global,
        ToolCapabilityFormat::Markdown,
        &directory.join(FILENAME),
        FILENAME,
        &[Create, Edit, Save, Inject],
    )
}

pub(crate) fn native_user_source(
    id: &'static str,
    kind: ToolCapabilityKind,
    scope: ToolCapabilityScope,
    format: ToolCapabilityFormat,
    path: &Path,
    label: &'static str,
    write_actions: &[crate::adapters::ToolCapabilityAction],
) -> DeclaredCapability {
    use crate::adapters::ToolCapabilityAction::{Diagnose, Read, View};
    let directory = matches!(
        format,
        ToolCapabilityFormat::Directory | ToolCapabilityFormat::SkillDirectory
    );
    let actions = [View, Read, Diagnose].into_iter().chain(write_actions.iter().cloned());
    let source_path = path.to_string_lossy();
    DeclaredCapability {
        id,
        kind,
        scope,
        access: if write_actions
            .iter()
            .all(|action| *action == ToolCapabilityAction::Copy)
        {
            ToolCapabilityAccess::ReadOnly
        } else {
            ToolCapabilityAccess::Writable
        },
        format,
        source_path: source_path.to_string(),
        label,
        diagnostics: if directory { directory_diagnostics() } else { file_diagnostics() },
        source_confidence: ToolCapabilitySourceConfidence::CertifiedLocalProductBehavior,
        notes: "",
        source_kind: ToolCapabilitySourceKind::FeatureSource,
        primary_config_dir: None,
        supporting_sources: vec![],
        action_evidence: crate::platform::tool_capabilities::runtime_action_gates(
            label,
            &source_path,
            &actions.collect::<Vec<_>>(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mcp_capability(path: String, format: ToolCapabilityFormat) -> DeclaredCapability {
        mcp_capability_with_scope(path, format, ToolCapabilityScope::Global)
    }

    fn mcp_capability_with_scope(
        path: String,
        format: ToolCapabilityFormat,
        scope: ToolCapabilityScope,
    ) -> DeclaredCapability {
        mcp_capability_with_scope_and_access(path, format, scope, ToolCapabilityAccess::ReadOnly)
    }

    fn mcp_capability_with_scope_and_access(
        path: String,
        format: ToolCapabilityFormat,
        scope: ToolCapabilityScope,
        access: ToolCapabilityAccess,
    ) -> DeclaredCapability {
        DeclaredCapability {
            id: "mcp",
            kind: ToolCapabilityKind::Mcp,
            scope,
            access,
            format,
            source_path: path,
            label: "MCP",
            diagnostics: file_diagnostics(),
            source_confidence: ToolCapabilitySourceConfidence::OfficialDocs,
            notes: "",
            source_kind: ToolCapabilitySourceKind::FeatureSource,
            primary_config_dir: None,
            supporting_sources: vec![],
            action_evidence: vec![],
        }
    }

    #[test]
    fn declared_mcp_reader_reports_malformed_json_as_error() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("mcp.json");
        fs::write(&path, "{").unwrap();
        let adapter = DeclaredToolAdapter::new(
            "declared",
            "Declared",
            "D",
            tmp.path().to_path_buf(),
            vec![mcp_capability(
                path.to_string_lossy().to_string(),
                ToolCapabilityFormat::Json,
            )],
        );

        assert!(adapter.read_mcp_servers().is_err());
    }

    #[test]
    fn declared_mcp_reader_loads_servers_without_env_values() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("mcp.json");
        fs::write(
            &path,
            r#"{
              "mcpServers": {
                "demo": {
                  "command": "node",
                  "disabled": true,
                  "env": { "API_KEY": "secret-value" }
                }
              }
            }"#,
        )
        .unwrap();
        let adapter = DeclaredToolAdapter::new(
            "declared",
            "Declared",
            "D",
            tmp.path().to_path_buf(),
            vec![mcp_capability(
                path.to_string_lossy().to_string(),
                ToolCapabilityFormat::Json,
            )],
        );

        let servers = adapter.read_mcp_servers().unwrap();

        assert_eq!(servers.len(), 1);
        assert!(!servers[0].enabled);
        assert_eq!(
            servers[0].activation_state,
            crate::platform::tool_capabilities::skills::McpServerActivationState::Disabled
        );
        assert_eq!(servers[0].env_keys, vec!["API_KEY".to_string()]);
        assert!(!format!("{servers:?}").contains("secret-value"));
    }

    #[test]
    fn declared_mcp_reader_loads_writable_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("writable-mcp.json");
        fs::write(
            &path,
            r#"{"mcpServers":{"writable-demo":{"command":"node"}}}"#,
        )
        .unwrap();
        let adapter = DeclaredToolAdapter::new(
            "declared",
            "Declared",
            "D",
            tmp.path().to_path_buf(),
            vec![mcp_capability_with_scope_and_access(
                path.to_string_lossy().to_string(),
                ToolCapabilityFormat::Json,
                ToolCapabilityScope::Global,
                ToolCapabilityAccess::Writable,
            )],
        );

        let servers = adapter.read_mcp_servers().unwrap();

        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "writable-demo");
    }

    #[test]
    fn declared_mcp_reader_loads_top_level_mcp_server_map_without_env_values() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("opencode.json");
        fs::write(
            &path,
            r#"{
              "mcp": {
                "opencode-demo": {
                  "command": "node",
                  "env": { "API_KEY": "secret-value" }
                }
              }
            }"#,
        )
        .unwrap();
        let adapter = DeclaredToolAdapter::new(
            "declared",
            "Declared",
            "D",
            tmp.path().to_path_buf(),
            vec![mcp_capability_with_scope_and_access(
                format!("{}#mcp", path.to_string_lossy()),
                ToolCapabilityFormat::Json,
                ToolCapabilityScope::Global,
                ToolCapabilityAccess::Writable,
            )],
        );

        let servers = adapter.read_mcp_servers().unwrap();

        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "opencode-demo");
        assert_eq!(servers[0].env_keys, vec!["API_KEY".to_string()]);
        assert!(!format!("{servers:?}").contains("secret-value"));
    }

    #[test]
    fn declared_mcp_reader_ignores_project_scope_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let global_path = tmp.path().join("global-mcp.json");
        let project_path = tmp.path().join("project-mcp.json");
        fs::write(&global_path, r#"{"mcpServers":{}}"#).unwrap();
        fs::write(
            &project_path,
            r#"{"mcpServers":{"project-only":{"command":"node"}}}"#,
        )
        .unwrap();
        let adapter = DeclaredToolAdapter::new(
            "declared",
            "Declared",
            "D",
            tmp.path().to_path_buf(),
            vec![
                mcp_capability(
                    global_path.to_string_lossy().to_string(),
                    ToolCapabilityFormat::Json,
                ),
                mcp_capability_with_scope(
                    project_path.to_string_lossy().to_string(),
                    ToolCapabilityFormat::Json,
                    ToolCapabilityScope::Project,
                ),
            ],
        );

        let servers = adapter.read_mcp_servers().unwrap();

        assert!(servers.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn command_detection_requires_executable_file() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let command_path = tmp.path().join("opencode");
        fs::write(&command_path, "").unwrap();

        let mut permissions = fs::metadata(&command_path).unwrap().permissions();
        permissions.set_mode(0o644);
        fs::set_permissions(&command_path, permissions).unwrap();
        assert!(!crate::platform::tool_adapters::is_executable_file(
            &command_path
        ));

        let mut permissions = fs::metadata(&command_path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&command_path, permissions).unwrap();
        assert!(crate::platform::tool_adapters::is_executable_file(
            &command_path
        ));
    }

    #[test]
    fn declared_detection_accepts_explicit_identity_path() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("missing-config");
        let app_dir = tmp.path().join("Fixture.app");
        fs::create_dir_all(&app_dir).unwrap();
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![])
            .with_detection_paths(&[app_dir]);

        assert!(adapter.detect());
    }

    #[test]
    fn declared_presence_labels_app_only_detection() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("missing-config");
        let app_dir = tmp.path().join("App Only.app");
        fs::create_dir_all(&app_dir).unwrap();
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![])
            .with_detection_paths(&[app_dir]);

        let presence = adapter.presence();

        assert!(presence.detected);
        assert!(presence.app_detected);
        assert!(!presence.cli_detected);
        assert_eq!(presence.label, "APP");
    }

    #[test]
    fn declared_presence_labels_cli_only_detection() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("missing-config");
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![])
            .with_detection_commands(&["sh"]);

        let presence = adapter.presence();

        assert!(presence.detected);
        assert!(!presence.app_detected);
        assert!(presence.cli_detected);
        assert_eq!(presence.label, "CLI");
    }

    #[test]
    fn declared_presence_labels_app_partial_when_cli_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("missing-config");
        let app_dir = tmp.path().join("Partial.app");
        fs::create_dir_all(&app_dir).unwrap();
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![])
            .with_detection_paths(&[app_dir])
            .with_detection_commands(&["modus-command-that-should-not-exist"]);

        let presence = adapter.presence();

        assert!(presence.detected);
        assert!(presence.app_detected);
        assert!(!presence.cli_detected);
        assert_eq!(presence.label, "APP");
    }

    #[test]
    fn declared_presence_labels_cli_partial_when_app_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("missing-config");
        let app_dir = tmp.path().join("Missing.app");
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![])
            .with_detection_paths(&[app_dir])
            .with_detection_commands(&["sh"]);

        let presence = adapter.presence();

        assert!(presence.detected);
        assert!(!presence.app_detected);
        assert!(presence.cli_detected);
        assert_eq!(presence.label, "CLI");
    }

    #[test]
    fn declared_presence_labels_app_and_cli_when_both_present() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("missing-config");
        let app_dir = tmp.path().join("Both.app");
        fs::create_dir_all(&app_dir).unwrap();
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![])
            .with_detection_paths(&[app_dir])
            .with_detection_commands(&["sh"]);

        let presence = adapter.presence();

        assert!(presence.detected);
        assert!(presence.app_detected);
        assert!(presence.cli_detected);
        assert_eq!(presence.label, "APP+CLI");
    }

    #[test]
    fn declared_detection_ignores_config_dir_when_explicit_probe_is_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("leftover-config");
        let app_dir = tmp.path().join("Missing.app");
        fs::create_dir_all(&config_dir).unwrap();
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![])
            .with_detection_paths(&[app_dir]);

        assert!(!adapter.detect());
    }

    #[test]
    fn declared_presence_keeps_config_fallback_unlabeled_when_no_explicit_probe_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let config_dir = tmp.path().join("config");
        fs::create_dir_all(&config_dir).unwrap();
        let adapter = DeclaredToolAdapter::new("declared", "Declared", "D", config_dir, vec![]);

        let presence = adapter.presence();

        assert!(presence.detected);
        assert!(!presence.app_detected);
        assert!(!presence.cli_detected);
        assert_eq!(presence.label, "");
    }
}
