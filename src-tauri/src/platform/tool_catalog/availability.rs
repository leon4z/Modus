// Purpose: Apply the release policy independently of built-in identities and user choices.

use super::{normalization::canonical_tool_id, registry};
use crate::platform::{config::AppConfig, env, tool_capabilities::normalized_path};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) const RESOURCE_NAME: &str = "builtin-tool-policy.json";
const UNAVAILABLE: &str = "This tool integration is unavailable in the current Modus release";

#[derive(Default)]
struct Policy {
    disabled: BTreeSet<String>,
    suspended: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseConfig {
    disabled_builtin_tools: Vec<String>,
}

impl Policy {
    fn parse(content: &str) -> Result<Self, String> {
        let config: ReleaseConfig = serde_json::from_str(content).map_err(|err| err.to_string())?;
        let mut policy = Self::default();
        for id in config.disabled_builtin_tools {
            if registry::definition(&id).is_none_or(|definition| definition.id != id) {
                return Err(format!("Expected a canonical built-in tool ID, got {id:?}"));
            }
            if !policy.disabled.insert(id.clone()) {
                return Err(format!("Duplicate built-in tool ID {id:?}"));
            }
        }
        Ok(policy)
    }

    fn read(path: &Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
        Self::parse(&content)
    }

    fn is_available(&self, id: &str) -> bool {
        // Keep old preferences dormant without applying them to TRAE or custom tools.
        if matches!(id.trim(), "trae-solo" | "trae_solo" | "trae-solo-cn" | "trae_solo_cn") {
            return false;
        }
        registry::definition(id)
            .is_none_or(|definition| !self.suspended && !self.disabled.contains(definition.id))
    }
}

static STARTUP_POLICY: OnceLock<Policy> = OnceLock::new();
static NATIVE_SOURCES: OnceLock<BTreeMap<String, Vec<PathBuf>>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    static TEST_POLICY: std::cell::RefCell<Option<Policy>> = const { std::cell::RefCell::new(None) };
    pub(crate) static SOURCE_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn with_policy<T>(f: impl FnOnce(&Policy) -> T) -> T {
    #[cfg(test)]
    let f = match TEST_POLICY.with(|slot| {
        let slot = slot.borrow();
        match slot.as_ref() {
            Some(policy) => Ok(f(policy)),
            None => Err(f),
        }
    }) {
        Ok(result) => return result,
        Err(f) => f,
    };
    static DEFAULT: OnceLock<Policy> = OnceLock::new();
    f(STARTUP_POLICY
        .get()
        .unwrap_or_else(|| DEFAULT.get_or_init(Policy::default)))
}

pub(crate) fn initialize(path: Result<PathBuf, String>) {
    STARTUP_POLICY.get_or_init(|| {
        let loaded = path.and_then(|path| {
            Policy::read(&path).map_err(|err| format!("{}: {err}", path.display()))
        });
        loaded.unwrap_or_else(|err| {
            let message = format!("Built-in tool policy could not be loaded. Built-in integrations are suspended for this session. {err}");
            eprintln!("{message}");
            use crate::platform::logging::{write_log_event, LogEvent, LogLevel};
            let _ = write_log_event(LogEvent {
                level: LogLevel::Error,
                action: "builtin_tool_policy_load".into(),
                result: Some("suspended".into()),
                message: Some(message),
                ..LogEvent::default()
            });
            Policy { suspended: true, ..Policy::default() }
        })
    });
}

pub(crate) fn register_native_sources(sources: impl FnOnce() -> BTreeMap<String, Vec<PathBuf>>) {
    if with_policy(|policy| policy.suspended || !policy.disabled.is_empty()) {
        NATIVE_SOURCES.get_or_init(sources);
    }
}

pub(crate) fn source_resource() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join(RESOURCE_NAME)
}

pub(crate) fn is_available(id: &str) -> bool {
    with_policy(|policy| policy.is_available(id))
}

pub(crate) fn require_tool(id: &str) -> Result<(), String> {
    is_available(id)
        .then_some(())
        .ok_or_else(|| UNAVAILABLE.to_string())
}

pub(crate) fn retain_selections(existing: &[String], incoming: Vec<String>) -> Vec<String> {
    incoming
        .into_iter()
        .filter(|id| is_available(id))
        .chain(existing.iter().filter(|id| !is_available(id)).cloned())
        .collect()
}

fn absolute_source(path: &Path) -> Option<PathBuf> {
    if path.is_absolute() {
        Some(path.to_path_buf())
    } else if path.as_os_str().is_empty() {
        None
    } else {
        std::env::current_dir().ok().map(|cwd| cwd.join(path))
    }
}

// Resolve existing ancestors too, so a missing destination under a symlink
// cannot become a writable alias of a paused source.
fn resolved_source(path: &Path) -> PathBuf {
    for ancestor in path.ancestors() {
        if let Ok(resolved) = ancestor.canonicalize() {
            return normalized_path(
                &resolved.join(path.strip_prefix(ancestor).unwrap_or(Path::new(""))),
            );
        }
    }
    normalized_path(path)
}

pub(crate) fn source_path(value: &str) -> Option<PathBuf> {
    let value = value.split('#').next()?.trim();
    (!value.is_empty() && !value.contains('*'))
        .then(|| PathBuf::from(shellexpand::tilde(value).into_owned()))
        .filter(|path| path.is_absolute())
}

fn declared_paths(definition: &super::types::ToolDefinition, home: &Path) -> Vec<PathBuf> {
    use super::types::PathTemplate;
    std::iter::once(definition.config_dir)
        .chain(definition.skills_dir)
        .chain(
            definition
                .capabilities
                .iter()
                .map(|capability| capability.source_path),
        )
        .filter_map(|template| match template {
            PathTemplate::Home(relative) => Some(home.join(relative.split('#').next()?)),
            _ => None,
        })
        .chain(
            NATIVE_SOURCES
                .get()
                .and_then(|sources| sources.get(definition.id))
                .into_iter()
                .flatten()
                .cloned(),
        )
        .collect()
}

fn saved_paths(config: &AppConfig, id: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for (key, values) in &config.tool_paths {
        if canonical_tool_id(key) == id {
            paths.extend(
                [values.config_dir.as_str(), values.skills_dir.as_str()]
                    .into_iter()
                    .filter_map(source_path),
            );
        }
    }
    for (key, values) in &config.tool_capability_overrides {
        if canonical_tool_id(key) == id {
            paths.extend(
                [
                    values.custom_rule_source_path.as_deref(),
                    values.custom_global_rule_target.as_deref(),
                    values.custom_mcp_config_path.as_deref(),
                    values.custom_tool_config_path.as_deref(),
                ]
                .into_iter()
                .flatten()
                .chain(values.custom_files.values().map(String::as_str))
                .filter_map(source_path),
            );
        }
    }
    paths
}

// Files named by another client's configuration are references, not an
// ownership transfer. Include inactive tools and custom locations here.
pub(crate) fn other_user_roots(home: &Path, owner: &str) -> impl Fn(&Path, bool) -> bool {
    let config = crate::platform::config::load_config();
    let mut roots = vec![
        home.join(".agents"),
        home.join(".gemini"),
        home.join(".grok"),
        home.join("Library/Application Support"),
        crate::platform::env::generic_skills_dir(),
    ];
    for tool in registry::definitions()
        .iter()
        .filter(|tool| tool.id != owner)
    {
        roots.extend(declared_paths(tool, home));
        roots.extend(saved_paths(&config, tool.id));
    }
    for tool in &config.custom_tools {
        roots.extend(
            [
                &tool.config_dir,
                &tool.rule_directory,
                &tool.global_rule_file,
                &tool.rule_file,
                &tool.skills_dir,
                &tool.tool_config,
                &tool.mcp_config,
            ]
            .into_iter()
            .filter_map(|v| source_path(v)),
        );
    }
    let roots: BTreeSet<_> = roots
        .into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| resolved_source(&p))
        .collect();
    move |path: &Path, directory: bool| {
        let path = resolved_source(path);
        roots
            .iter()
            .any(|root| path.starts_with(root) || (directory && root.starts_with(&path)))
    }
}

#[derive(Default)]
pub(crate) struct ProtectedSources {
    roots: Vec<PathBuf>,
    shared: PathBuf,
    #[cfg(unix)]
    files: BTreeSet<(u64, u64)>,
}

#[cfg(unix)]
fn file_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = path.metadata().ok()?;
    (metadata.is_file() && metadata.nlink() > 1).then(|| (metadata.dev(), metadata.ino()))
}

impl ProtectedSources {
    pub(crate) fn current() -> Self {
        if with_policy(|policy| policy.disabled.is_empty() && !policy.suspended) {
            return Self::default();
        }
        Self::new(&crate::platform::config::load_config())
    }

    pub(crate) fn new(config: &AppConfig) -> Self {
        Self::for_home(config, &env::home_dir(), &env::generic_skills_dir())
    }

    fn for_home(config: &AppConfig, home: &Path, shared: &Path) -> Self {
        let roots: Vec<PathBuf> = with_policy(|policy| {
            if !policy.suspended && policy.disabled.is_empty() {
                return Vec::new();
            }
            #[cfg(test)]
            SOURCE_SCANS.with(|scans| scans.set(scans.get() + 1));
            let resolve = |path: PathBuf| [normalized_path(&path), resolved_source(&path)];
            let enabled: BTreeSet<_> = registry::definitions()
                .iter()
                .filter(|definition| policy.is_available(definition.id))
                .flat_map(|definition| declared_paths(definition, home))
                .flat_map(resolve)
                .collect();
            let shared = resolved_source(shared);
            let home = resolved_source(home);
            registry::definitions()
                .iter()
                .filter(|definition| !policy.is_available(definition.id))
                .flat_map(|definition| {
                    declared_paths(definition, &home)
                        .into_iter()
                        .chain(saved_paths(config, definition.id))
                })
                .flat_map(resolve)
                .filter(|root| {
                    !home.starts_with(root)
                        && !shared.starts_with(root)
                        && !root.starts_with(&shared)
                })
                .filter(|root| !enabled.iter().any(|other| other.starts_with(root)))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        });
        let shared = if roots.is_empty() {
            PathBuf::new()
        } else {
            resolved_source(shared)
        };
        #[cfg(unix)]
        let files = roots
            .iter()
            .filter_map(|path| file_identity(path))
            .collect();
        Self {
            roots,
            shared,
            #[cfg(unix)]
            files,
        }
    }

    pub(crate) fn blocks(&self, path: &Path, include_descendants: bool) -> bool {
        if self.roots.is_empty() {
            return false;
        }
        let Some(path) = absolute_source(path) else {
            return false;
        };
        #[cfg(unix)]
        if !self.files.is_empty() && file_identity(&path).is_some_and(|id| self.files.contains(&id))
        {
            return true;
        }
        [normalized_path(&path), resolved_source(&path)]
            .iter()
            .any(|candidate| {
                !candidate.starts_with(&self.shared)
                    && self.roots.iter().any(|root| {
                        candidate.starts_with(root)
                            || (include_descendants && root.starts_with(candidate))
                    })
            })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    pub(crate) fn require(&self, path: &Path, include_descendants: bool) -> Result<(), String> {
        (!self.blocks(path, include_descendants))
            .then_some(())
            .ok_or_else(|| UNAVAILABLE.to_string())
    }
}

pub(crate) fn require_path(path: &Path, include_descendants: bool) -> Result<(), String> {
    ProtectedSources::current().require(path, include_descendants)
}

#[cfg(test)]
pub(crate) fn with_test_policy<T>(content: &str, f: impl FnOnce() -> T) -> T {
    struct Reset(Option<Policy>);
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_POLICY.with(|cell| cell.replace(self.0.take()));
        }
    }
    let policy = Policy::parse(content).unwrap_or_else(|_| Policy {
        suspended: true,
        ..Policy::default()
    });
    let _reset = Reset(TEST_POLICY.with(|cell| cell.replace(Some(policy))));
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_trae_ids_stay_inactive_without_losing_saved_preferences() {
        use crate::platform::tool_catalog::normalization::normalize_config;

        for id in ["trae-solo", "trae_solo", "trae-solo-cn", "trae_solo_cn"] {
            assert!(registry::definition(id).is_none());
            assert!(!is_available(id));
            assert!(retain_selections(&[], vec![id.into()]).is_empty());
            let mut config = AppConfig::default();
            config.managed_tools = vec![id.into()];
            config.tool_paths.entry(id.into()).or_default().config_dir = "/old".into();
            normalize_config(&mut config);
            assert_eq!(config.tool_paths[id].config_dir, "/old");
            assert_eq!(retain_selections(&config.managed_tools, vec!["trae".into()]), ["trae", id]);
            assert!(!config.tool_paths.contains_key("trae"));
            assert!(!config.tool_paths.contains_key("trae-cn"));
        }
    }

    #[test]
    fn bundled_builtin_tool_policy_is_valid() {
        Policy::read(&source_resource()).expect("invalid release built-in tool policy");
    }

    #[test]
    fn validates_policy_ids_and_shape() {
        let policy = Policy::parse(r#"{"disabled_builtin_tools":["windsurf"]}"#).unwrap();
        assert!(!policy.is_available("windsurf"));
        assert!(policy.is_available("codex"));
        assert!(policy.is_available("custom-tool"));
        for bad in [
            "{}",
            "broken",
            r#"{"disabled_builtin_tools":["claude_code"]}"#,
            r#"{"disabled_builtin_tools":["unknown"]}"#,
            r#"{"disabled_builtin_tools":["windsurf","windsurf"]}"#,
            r#"{"disabled_builtin_tools":[],"other":true}"#,
        ] {
            assert!(Policy::parse(bad).is_err(), "{bad}");
        }
        let dir = tempfile::tempdir().unwrap();
        assert!(Policy::read(dir.path()).is_err());
        assert!(Policy::read(&dir.path().join("missing.json")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn exclusive_sources_block_aliases_but_keep_the_shared_directory() {
        let home = tempfile::tempdir().unwrap();
        let tool = home.path().join(".codeium/windsurf");
        let alias = home.path().join("alias");
        let shared = home.path().join(".agents/skills");
        std::fs::create_dir_all(&tool).unwrap();
        std::fs::create_dir_all(&shared).unwrap();
        std::os::unix::fs::symlink(&tool, &alias).unwrap();
        std::os::unix::fs::symlink(&tool, shared.join("inside")).unwrap();
        let native_config = tool.join("mcp_config.json");
        let linked_config = home.path().join("linked-mcp-config.json");
        std::fs::write(&native_config, "{}").unwrap();
        std::fs::hard_link(&native_config, &linked_config).unwrap();
        let mut config = AppConfig::default();
        config
            .tool_capability_overrides
            .entry("windsurf".into())
            .or_default()
            .custom_files.insert("/default/mcp.json".into(), native_config.to_string_lossy().into_owned());
        for policy in [r#"{"disabled_builtin_tools":["windsurf"]}"#, "invalid"] {
            with_test_policy(policy, || {
                let protected = ProtectedSources::for_home(&config, home.path(), &shared);
                assert!(protected.blocks(&tool.join("mcp_config.json"), false));
                assert!(protected.blocks(&alias.join("missing/settings.json"), false));
                assert!(protected.blocks(&shared.join("inside/mcp_config.json"), false));
                assert!(protected.blocks(&linked_config, false));
                assert!(!protected.blocks(&shared.join("SKILL.md"), true));
            });
        }
    }
}
