// Purpose: Own Dashboard aggregation over detected and managed tools.

use super::*;
use crate::adapters::{DetectedTool, PrimaryConfigHealth, RuleFormat, RuleSource, ToolRegistry};
use crate::domains::agents::{overview, Overview};
use crate::domains::mcp::{get_mcp_diagnostics_for_config_domain, unreadable_mcp_files};
use crate::domains::skills::list_detected_tool_skills;
use crate::domains::tools::active_managed_tool_ids;
use crate::platform::tool_catalog::registry::uses_bounded_user_sources;
use std::collections::HashSet;
use std::path::Path;

pub(crate) fn get_dashboard_domain(registry: &ToolRegistry) -> DashboardData {
    let config = app_config::load_config();
    get_dashboard_for_config(registry, &config)
}

/// Default folders are left out, because an agent that was never opened has none yet.
/// So is the global rule file, which Modus creates when it syncs the rule.
fn custom_path_missing(tool: &DetectedTool, config: &app_config::AppConfig) -> bool {
    let missing = |health| health == PrimaryConfigHealth::Missing;
    let is_custom_tool = config
        .custom_tools
        .iter()
        .any(|custom| custom.id == tool.id);
    let overrides = config
        .tool_capability_overrides
        .get(&tool.id)
        .filter(|_| !uses_bounded_user_sources(&tool.id));
    let chosen = |path: fn(&app_config::ToolCapabilityOverrides) -> Option<String>| {
        is_custom_tool || overrides.and_then(path).is_some()
    };
    let moved = |path: &str, default: &str| is_custom_tool || path != default;
    missing(tool.primary_config_health)
        && moved(&tool.primary_config_dir, &tool.default_primary_config_dir)
        || missing(tool.primary_skills_health) && moved(&tool.skills_dir, &tool.default_skills_dir)
        || missing(tool.rule_directory_health)
            && chosen(app_config::ToolCapabilityOverrides::normalized_rule_source_path)
        || is_custom_tool && (missing(tool.mcp_config_health) || missing(tool.tool_config_health))
        || tool.moved_files.iter().any(|file| missing(file.health))
}

pub(crate) fn get_dashboard_for_config(
    registry: &ToolRegistry,
    config: &app_config::AppConfig,
) -> DashboardData {
    let all_tools = registry.detect_all_for_config(config);
    let active_tool_ids: HashSet<String> = active_managed_tool_ids(&all_tools, config)
        .into_iter()
        .collect();

    let mut stats = vec![];
    let mut total_rules = 0;
    let mut total_skills = 0;
    let mut total_configs = 0;
    let mut total_mcp = 0;
    let mut detected_count = 0;

    for tool in &all_tools {
        if !active_tool_ids.contains(&tool.id) {
            continue;
        }

        let config_files = if tool.detected {
            list_config_files_for_config_domain(registry, tool.id.clone(), config)
        } else {
            vec![]
        };
        let config_count = config_files.len();
        // The same numbers as on the agent's own page, plugins included.
        let known = tool.detected.then(|| overview(registry, tool)).flatten();
        let found = known.unwrap_or_else(|| file_counts(registry, tool, config));

        if tool.detected {
            detected_count += 1;
        }
        total_rules += found.rules;
        total_skills += found.skills;
        total_configs += config_count;
        total_mcp += found.mcp;

        stats.push(ToolStats {
            tool_id: tool.id.clone(),
            tool_name: tool.name.clone(),
            icon: tool.icon.clone(),
            detected: tool.detected,
            primary_config_health: tool.primary_config_health,
            custom_path_missing: custom_path_missing(tool, config),
            rule_count: found.rules,
            skill_count: found.skills,
            config_count,
            mcp_count: found.mcp,
            hook_count: found.hooks,
            plugin_count: found.plugins,
            hook_problems: found.hook_problems,
            unreadable_files: unreadable_files(registry, tool, &config_files, config),
        });
    }

    DashboardData {
        tools: stats,
        total_rules,
        total_skills,
        total_configs,
        total_mcp,
        detected_count,
    }
}

/// For agents whose loading rules Modus does not know.
fn file_counts(
    registry: &ToolRegistry,
    tool: &DetectedTool,
    config: &app_config::AppConfig,
) -> Overview {
    let mut found = Overview {
        rules: dashboard_rule_file_count(&tool.rule_sources),
        ..Overview::default()
    };
    if tool.detected {
        found.skills = available_skill_count(tool, &crate::platform::env::generic_skills_dir());
        found.mcp = get_mcp_diagnostics_for_config_domain(registry, tool.id.clone(), config)
            .servers
            .len();
    }
    found
}

fn unreadable_files(
    registry: &ToolRegistry,
    tool: &DetectedTool,
    config_files: &[ConfigFileDescriptor],
    config: &app_config::AppConfig,
) -> Vec<UnreadableFile> {
    if !tool.detected {
        return vec![];
    }
    let mut files: Vec<_> = config_files
        .iter()
        .filter(|file| is_unreadable_config_file(file))
        .map(|file| UnreadableFile {
            path: file.path.clone(),
            view: "config",
        })
        .collect();
    // One file often holds both, and the Agents page can open the whole file.
    for path in unreadable_mcp_files(registry, &tool.id, config) {
        if !files.iter().any(|file| file.path == path) {
            files.push(UnreadableFile { path, view: "mcp" });
        }
    }
    files
}

/// Counts by name, because the Skills page shows same-name sources as one card.
fn available_skill_count(tool: &DetectedTool, shared_dir: &Path) -> usize {
    list_detected_tool_skills(tool, shared_dir)
        .into_iter()
        .filter(|skill| !skill.broken_symlink)
        .map(|skill| skill.name)
        .collect::<HashSet<_>>()
        .len()
}

fn dashboard_rule_file_count(rule_sources: &[RuleSource]) -> usize {
    rule_sources
        .iter()
        .filter(|source| !matches!(source.format, RuleFormat::Directory))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{PrimaryConfigHealth, RuleFormat, RuleSource, ToolAdapter};
    use std::path::PathBuf;

    struct DashboardTestAdapter {
        id: &'static str,
    }

    struct DashboardHealthAdapter {
        id: &'static str,
        detected: bool,
        config_dir: PathBuf,
    }

    struct DashboardRulesAdapter {
        rules: Vec<RuleSource>,
    }

    impl ToolAdapter for DashboardTestAdapter {
        fn id(&self) -> &str {
            self.id
        }

        fn name(&self) -> &str {
            self.id
        }

        fn icon(&self) -> &str {
            "T"
        }

        fn config_dir(&self) -> PathBuf {
            PathBuf::new()
        }

        fn detect(&self) -> bool {
            true
        }

        fn read_rules(&self) -> Result<Vec<crate::adapters::RuleSource>, String> {
            Ok(vec![])
        }

        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
    }

    impl ToolAdapter for DashboardHealthAdapter {
        fn id(&self) -> &str {
            self.id
        }

        fn name(&self) -> &str {
            self.id
        }

        fn icon(&self) -> &str {
            "T"
        }

        fn config_dir(&self) -> PathBuf {
            self.config_dir.clone()
        }

        fn detect(&self) -> bool {
            self.detected
        }

        fn read_rules(&self) -> Result<Vec<crate::adapters::RuleSource>, String> {
            Ok(vec![])
        }

        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
    }

    impl ToolAdapter for DashboardRulesAdapter {
        fn id(&self) -> &str {
            "rules-tool"
        }

        fn name(&self) -> &str {
            "Rules Tool"
        }

        fn icon(&self) -> &str {
            "R"
        }

        fn config_dir(&self) -> PathBuf {
            PathBuf::new()
        }

        fn detect(&self) -> bool {
            true
        }

        fn read_rules(&self) -> Result<Vec<RuleSource>, String> {
            Ok(self.rules.clone())
        }

        fn write_rule(&self, _path: &str, _content: &str) -> Result<(), String> {
            Ok(())
        }
    }

    fn test_registry() -> ToolRegistry {
        ToolRegistry::from_adapters_for_tests(vec![
            Box::new(DashboardTestAdapter { id: "tool-a" }),
            Box::new(DashboardTestAdapter { id: "tool-b" }),
        ])
    }

    #[test]
    fn initialized_empty_managed_scope_shows_no_dashboard_tools() {
        let registry = test_registry();
        let mut config = app_config::default_config();
        config.initialized = true;

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert!(dashboard.tools.is_empty());
        assert_eq!(dashboard.detected_count, 0);
    }

    #[test]
    fn uninitialized_dashboard_can_still_show_detected_tools_for_onboarding() {
        let registry = test_registry();
        let config = app_config::default_config();

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert_eq!(dashboard.tools.len(), 2);
        assert_eq!(dashboard.detected_count, 2);
    }

    #[test]
    fn initialized_dashboard_includes_only_enabled_tools() {
        let registry = test_registry();
        let mut config = app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec!["tool-a".to_string()];

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert_eq!(dashboard.tools.len(), 1);
        assert_eq!(dashboard.tools[0].tool_id, "tool-a");
        assert_eq!(dashboard.detected_count, 1);
    }

    #[test]
    fn initialized_dashboard_canonicalizes_legacy_enabled_tool_id() {
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![Box::new(DashboardTestAdapter {
                id: "claude-code",
            })]);
        let mut config = app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec!["claude_code".to_string()];

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert_eq!(dashboard.tools.len(), 1);
        assert_eq!(dashboard.tools[0].tool_id, "claude-code");
        assert_eq!(dashboard.detected_count, 1);
    }

    #[test]
    fn initialized_dashboard_includes_enabled_custom_tool_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let rules_dir = tmp.path().join("rules");
        let skills_dir = tmp.path().join("skills");
        let skill_dir = skills_dir.join("demo");
        let mcp_config = tmp.path().join("mcp.json");
        let tool_config = tmp.path().join("settings.json");
        std::fs::create_dir_all(&rules_dir).unwrap();
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(rules_dir.join("rule.md"), "# rule").unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
        std::fs::write(&mcp_config, r#"{"mcpServers":{"demo":{"command":"node"}}}"#).unwrap();
        std::fs::write(&tool_config, "{}").unwrap();
        let registry = ToolRegistry::from_adapters_for_tests(vec![]);
        let mut config = app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec!["custom-dashboard".to_string()];
        config
            .custom_tools
            .push(crate::platform::config::CustomTool {
                id: "custom-dashboard".to_string(),
                name: "Custom Dashboard".to_string(),
                icon: "wrench".to_string(),
                config_dir: String::new(),
                rule_directory: rules_dir.to_string_lossy().to_string(),
                global_rule_file: String::new(),
                skills_dir: skills_dir.to_string_lossy().to_string(),
                shared_skill_direct_read: false,
                mcp_config: mcp_config.to_string_lossy().to_string(),
                tool_config: tool_config.to_string_lossy().to_string(),
                rule_file: String::new(),
            });

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert_eq!(dashboard.tools.len(), 1);
        assert_eq!(dashboard.tools[0].tool_id, "custom-dashboard");
        assert_eq!(dashboard.tools[0].rule_count, 1);
        assert_eq!(dashboard.tools[0].skill_count, 1);
        assert_eq!(dashboard.tools[0].config_count, 1);
        assert_eq!(dashboard.tools[0].mcp_count, 1);
        assert_eq!(dashboard.tools[0].unreadable_files, []);
        assert_eq!(dashboard.detected_count, 1);

        std::fs::write(&mcp_config, "{ broken").unwrap();
        std::fs::write(&tool_config, "// a comment is fine\n{}").unwrap();
        let dashboard = get_dashboard_for_config(&registry, &config);
        assert_eq!(
            dashboard.tools[0].unreadable_files,
            [UnreadableFile {
                path: mcp_config.to_string_lossy().to_string(),
                view: "mcp",
            }]
        );
    }

    #[test]
    fn skill_count_includes_directly_read_shared_skills_once_per_name() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("own");
        let shared = tmp.path().join("shared");
        for dir in [
            own.join("own-only"),
            own.join("both"),
            shared.join("both"),
            shared.join("shared-only"),
        ] {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("SKILL.md"), "---\nname: demo\n---\n").unwrap();
        }
        std::os::unix::fs::symlink(tmp.path().join("gone"), own.join("broken")).unwrap();
        let count = |shared_skill_direct_read| {
            let mut config = app_config::default_config();
            config
                .custom_tools
                .push(crate::platform::config::CustomTool {
                    id: "custom-skills".to_string(),
                    name: "Custom Skills".to_string(),
                    icon: "wrench".to_string(),
                    config_dir: String::new(),
                    rule_directory: String::new(),
                    global_rule_file: String::new(),
                    skills_dir: own.to_string_lossy().to_string(),
                    shared_skill_direct_read,
                    mcp_config: String::new(),
                    tool_config: String::new(),
                    rule_file: String::new(),
                });
            let tools =
                ToolRegistry::from_adapters_for_tests(vec![]).detect_all_for_config(&config);
            available_skill_count(&tools[0], &shared)
        };

        assert_eq!(count(false), 2);
        assert_eq!(count(true), 3);
    }

    #[test]
    fn dashboard_rule_count_excludes_directory_group_placeholders() {
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![Box::new(DashboardRulesAdapter {
                rules: vec![
                    RuleSource {
                        path: "/tool/workspace".to_string(),
                        format: RuleFormat::Directory,
                        content: String::new(),
                        last_modified: 0,
                        label: "workspace".to_string(),
                        group: "workspace".to_string(),
                        diagnostic: None,
                    },
                    RuleSource {
                        path: "/tool/workspace/AGENTS.md".to_string(),
                        format: RuleFormat::DirectoryMarkdown,
                        content: "agents".to_string(),
                        last_modified: 0,
                        label: "AGENTS.md".to_string(),
                        group: "workspace".to_string(),
                        diagnostic: None,
                    },
                    RuleSource {
                        path: "/tool/RULES.md".to_string(),
                        format: RuleFormat::SingleMarkdown,
                        content: "rules".to_string(),
                        last_modified: 0,
                        label: "RULES.md".to_string(),
                        group: String::new(),
                        diagnostic: None,
                    },
                ],
            })]);

        let dashboard = get_dashboard_for_config(&registry, &app_config::default_config());

        assert_eq!(dashboard.tools[0].rule_count, 2);
        assert_eq!(dashboard.total_rules, 2);
    }

    #[test]
    fn dashboard_exposes_missing_primary_config_health_for_present_tool() {
        let tmp = tempfile::tempdir().unwrap();
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![Box::new(DashboardHealthAdapter {
                id: "tool-a",
                detected: true,
                config_dir: tmp.path().join("missing-config"),
            })]);
        let mut config = app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec!["tool-a".to_string()];

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert_eq!(dashboard.tools.len(), 1);
        assert_eq!(
            dashboard.tools[0].primary_config_health,
            PrimaryConfigHealth::Missing
        );
        // Installed but never opened, which is nothing to fix.
        assert!(!dashboard.tools[0].custom_path_missing);
        assert_eq!(dashboard.detected_count, 1);
    }

    #[test]
    fn dashboard_reports_paths_the_user_chose_that_do_not_exist() {
        let tmp = tempfile::tempdir().unwrap();
        let gone = tmp.path().join("gone").to_string_lossy().to_string();
        let chosen = gone.clone();
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![Box::new(DashboardHealthAdapter {
                id: "tool-a",
                detected: true,
                config_dir: tmp.path().join("missing-config"),
            })]);
        let missing = |change: &dyn Fn(&mut app_config::AppConfig)| {
            let mut config = app_config::default_config();
            config.initialized = true;
            config.managed_tools = vec!["tool-a".to_string()];
            change(&mut config);
            get_dashboard_for_config(&registry, &config).tools[0].custom_path_missing
        };
        let with = |overrides: app_config::ToolCapabilityOverrides| {
            missing(&|config| {
                config
                    .tool_capability_overrides
                    .insert("tool-a".into(), overrides.clone());
            })
        };

        assert!(with(app_config::ToolCapabilityOverrides {
            custom_rule_source_type: Some("directory".into()),
            custom_rule_source_path: Some(gone.clone()),
            ..Default::default()
        }));
        assert!(!with(app_config::ToolCapabilityOverrides {
            custom_global_rule_target: Some(gone.clone()),
            ..Default::default()
        }));
        for (config_dir, skills_dir) in [(gone.clone(), String::new()), (String::new(), gone)] {
            assert!(missing(&|config| {
                config.tool_paths.insert(
                    "tool-a".into(),
                    app_config::ToolPaths {
                        config_dir: config_dir.clone(),
                        skills_dir: skills_dir.clone(),
                    },
                );
            }));
        }

        let registry =
            ToolRegistry::for_config_test(crate::adapters::pi_agent::create(tmp.path()), true);
        let mut config = app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec!["pi-agent".to_string()];
        let default = tmp.path().join(".pi/agent/mcp.json");
        config.tool_capability_overrides.entry("pi-agent".into()).or_default()
            .custom_files.insert(default.to_string_lossy().into_owned(), chosen);
        assert!(get_dashboard_for_config(&registry, &config).tools[0].custom_path_missing);
    }

    #[test]
    fn dashboard_uses_user_config_dir_override_for_primary_config_health() {
        let tmp = tempfile::tempdir().unwrap();
        let override_config = tmp.path().join("override-config");
        std::fs::create_dir_all(&override_config).unwrap();
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![Box::new(DashboardHealthAdapter {
                id: "tool-a",
                detected: true,
                config_dir: tmp.path().join("default-missing-config"),
            })]);
        let mut config = app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec!["tool-a".to_string()];
        config.tool_paths.insert(
            "tool-a".to_string(),
            app_config::ToolPaths {
                config_dir: override_config.to_string_lossy().to_string(),
                skills_dir: String::new(),
            },
        );

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert_eq!(dashboard.tools.len(), 1);
        assert_eq!(
            dashboard.tools[0].primary_config_health,
            PrimaryConfigHealth::Ok
        );
        assert_eq!(dashboard.detected_count, 1);
    }

    #[test]
    fn dashboard_ignores_leftover_config_health_for_absent_tool() {
        let tmp = tempfile::tempdir().unwrap();
        let leftover = tmp.path().join("leftover-config");
        std::fs::create_dir_all(&leftover).unwrap();
        let registry =
            ToolRegistry::from_adapters_for_tests(vec![Box::new(DashboardHealthAdapter {
                id: "tool-a",
                detected: false,
                config_dir: leftover,
            })]);
        let mut config = app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec!["tool-a".to_string()];

        let dashboard = get_dashboard_for_config(&registry, &config);

        assert!(dashboard.tools.is_empty());
        assert_eq!(dashboard.detected_count, 0);
    }
}
