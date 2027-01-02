// Purpose: Own Dashboard aggregation over detected and managed tools.

use super::*;
use crate::adapters::{AgentMember, DetectedTool, PrimaryConfigHealth, RuleFormat, RuleSource, ToolRegistry};
use crate::domains::agents::{overview, troubles, Hook, Overview, PluginSummary};
use crate::domains::mcp::{get_mcp_diagnostics_for_config_domain, unreadable_mcp_files};
use crate::domains::skills::list_detected_tool_skills;
use crate::domains::tools::active_managed_tool_ids;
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
    tool.folders.iter().any(|folder| folder.missing)
        || is_custom_tool
            && [
                tool.primary_config_health,
                tool.primary_skills_health,
                tool.rule_directory_health,
                tool.mcp_config_health,
                tool.tool_config_health,
            ]
            .into_iter()
            .any(missing)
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
        // What every member of OpenClaw has is different, so this is what its default member has.
        let members: Vec<_> = registry.members().into_iter().filter(|member| member.agent == tool.id).collect();
        let shown = members.iter().find(|member| member.is_default && !member.is_agent);
        let shown = shown.and_then(|member| registry.of(&member.address).ok());
        let known = tool.detected.then(|| match &shown {
            Some(seen) => seen.detect_all().iter().find_map(|own| overview(registry, seen, own)),
            None => overview(registry, &registry.of(&tool.id).ok()?, tool),
        });
        let known = known.flatten();
        let found = known.unwrap_or_else(|| file_counts(registry, tool, config));

        if tool.detected {
            detected_count += 1;
        }
        total_rules += found.rules;
        total_skills += found.skills;
        total_configs += config_count;
        total_mcp += found.mcp;

        // What lies in the folder of the member shown is named after it, and the rest after the agent.
        let shown = shown.as_ref().and_then(|seen| seen.member());
        let (own, common) = found.hook_problems.into_iter()
            .partition(|hook| shown.is_some_and(|member| Path::new(&hook.path).starts_with(&member.root)));
        let mut wrong = problems(
            tool,
            &tool.id,
            custom_path_missing(tool, config),
            unreadable_files(registry, tool, &config_files, config),
            common,
            found.lost_plugins,
        );
        if let Some(member) = shown {
            wrong.extend(problems(tool, &member.address, false, vec![], own, vec![]));
        }
        let others = members.iter().filter(|member| tool.detected && !member.is_agent && shown.is_none_or(|shown| shown.address != member.address));
        for member in others {
            wrong.extend(member_problems(registry, member, config));
        }

        stats.push(ToolStats {
            tool_id: tool.id.clone(),
            tool_name: tool.name.clone(),
            icon: tool.icon.clone(),
            detected: tool.detected,
            rule_count: found.rules,
            skill_count: found.skills,
            config_count,
            mcp_count: found.mcp,
            hook_count: found.hooks,
            plugin_count: found.plugins,
            problems: wrong,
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

/// What is wrong in the files of one member, and not already said about its agent.
fn member_problems(
    registry: &ToolRegistry,
    member: &AgentMember,
    config: &app_config::AppConfig,
) -> Vec<ToolProblem> {
    let Ok(seen) = registry.of(&member.address) else {
        return vec![];
    };
    // A linked file is reported for the member it belongs to.
    let Some(tool) = seen.detect_all_for_config(config).into_iter().next().filter(|_| !member.settings_linked) else {
        return vec![];
    };
    let found = troubles(&seen, &tool);
    if member.own_settings {
        let files = list_config_files_for_config_domain(&seen, tool.id.clone(), config);
        let files = unreadable_files(&seen, &tool, &files, config);
        return problems(&tool, &member.address, false, files, found.hook_problems, found.lost_plugins);
    }
    let own = |hook: &Hook| Path::new(&hook.path).starts_with(&member.root);
    problems(&tool, &member.address, false, vec![], found.hook_problems.into_iter().filter(own).collect(), vec![])
}

/// `address` is the agent, or the member that has the problem.
fn problems(
    tool: &DetectedTool,
    address: &str,
    custom_path_missing: bool,
    files: Vec<UnreadableFile>,
    hooks: Vec<Hook>,
    plugins: Vec<PluginSummary>,
) -> Vec<ToolProblem> {
    if !tool.detected {
        return vec![];
    }
    let problem = |kind, key| ToolProblem {
        kind,
        key,
        tool_ids: vec![address.to_string()],
        ..ToolProblem::default()
    };
    let mut found = Vec::new();
    // A missing default folder only means the agent has not been opened yet.
    let config = if tool.primary_config_health == PrimaryConfigHealth::Unreadable {
        Some("config_unreadable")
    } else {
        custom_path_missing.then_some("config_missing")
    };
    found.extend(config.map(|kind| problem(kind, format!("config:{address}"))));
    found.extend(files.into_iter().map(|file| ToolProblem {
        view: Some(file.view),
        path: Some(file.path.clone()),
        ..problem("unreadable_file", format!("file:{}", file.path))
    }));
    if !hooks.is_empty() {
        let mut keys: Vec<_> = hooks.iter().map(Hook::problem_key).collect();
        keys.sort();
        found.push(ToolProblem {
            key: format!("hooks:{address}:{}", keys.join("\n")),
            hooks,
            ..problem("hooks", String::new())
        });
    }
    found.extend(plugins.into_iter().map(|plugin| ToolProblem {
        name: Some(plugin.name.clone()),
        path: plugin.missing,
        ..problem("plugin_missing", format!("plugin:{address}:{}:{}", plugin.name, plugin.path))
    }));
    found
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
    use crate::adapters::{RuleFormat, RuleSource, ToolAdapter};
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
        assert!(dashboard.tools[0].problems.is_empty());
        assert_eq!(dashboard.detected_count, 1);

        std::fs::write(&mcp_config, "{ broken").unwrap();
        std::fs::write(&tool_config, "// a comment is fine\n{}").unwrap();
        let dashboard = get_dashboard_for_config(&registry, &config);
        let [problem] = &dashboard.tools[0].problems[..] else {
            panic!("one file is broken");
        };
        assert_eq!((problem.kind, problem.view), ("unreadable_file", Some("mcp")));
        assert_eq!(problem.key, format!("file:{}", mcp_config.display()));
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
    fn an_agent_that_was_never_opened_is_no_problem() {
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
        // Installed but never opened, which is nothing to fix.
        assert!(dashboard.tools[0].problems.is_empty());
        assert_eq!(dashboard.detected_count, 1);
    }

    #[test]
    fn dashboard_reports_a_chosen_folder_that_is_gone() {
        let tmp = tempfile::tempdir().unwrap();
        let gone = tmp.path().join("gone").to_string_lossy().to_string();
        let pi = || crate::adapters::pi_agent::create(tmp.path());
        let missing = |registry: &ToolRegistry, change: &dyn Fn(&mut app_config::AppConfig)| {
            let mut config = app_config::default_config();
            config.initialized = true;
            config.managed_tools = vec!["pi-agent".into(), "mine".into()];
            change(&mut config);
            let tools = get_dashboard_for_config(registry, &config).tools;
            tools.iter().flat_map(|tool| &tool.problems).any(|problem| problem.kind == "config_missing")
        };
        let untouched = ToolRegistry::for_moved_test(pi(), tmp.path(), &[]);
        let moved = ToolRegistry::for_moved_test(pi(), tmp.path(), &[(".pi/agent", "gone")]);
        assert!(!missing(&untouched, &|_| {}));
        assert!(missing(&moved, &|_| {}));
        // Modus creates the global rule file when it syncs the rule.
        assert!(!missing(&untouched, &|config| {
            config.tool_capability_overrides.entry("pi-agent".into()).or_default()
                .custom_global_rule_target = Some(gone.clone());
        }));
        assert!(missing(&untouched, &|config| {
            let tool = serde_json::json!({ "id": "mine", "name": "Mine", "mcp_config": gone });
            config.custom_tools = vec![serde_json::from_value(tool).unwrap()];
        }));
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
