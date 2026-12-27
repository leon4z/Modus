// Purpose: Verify product pause and recovery against isolated tool sources.

use super::*;

#[cfg(unix)]
#[test]
fn builtin_tool_policy_pauses_and_restores_windsurf_without_touching_user_data() {
    use crate::adapters::{codex::CodexAdapter, windsurf::create_with_detection_path};
    use crate::domains::{mcp, rules, tools};
    use crate::platform::config::{
        AppConfig, CustomTool, DefaultRule, SkillLocalSourceRecord, ToolPaths,
    };
    use crate::platform::tool_catalog::availability::with_test_policy;
    use std::fs;
    use std::os::unix::fs::symlink;

    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let native = home.join(".codeium/windsurf");
    let application = home.join("Windsurf.app");
    let skills = native.join("skills");
    let shared = home.join("shared-skill");
    let user_config = home.join("config.json");
    let rule_file = native.join("memories/global_rules.md");
    let mcp_file = native.join("mcp_config.json");
    let ordinary_file = native.join("ordinary.json");
    let backup = home.join("backups/previous.json");
    let link = skills.join("demo");
    let alias = home.join("other-tool");
    let hard_alias = home.join("linked-mcp.json");
    for directory in [
        &application,
        &skills,
        &shared,
        rule_file.parent().unwrap(),
        backup.parent().unwrap(),
    ] {
        fs::create_dir_all(directory).unwrap();
    }
    fs::write(shared.join("SKILL.md"), "# shared").unwrap();
    symlink(&shared, &link).unwrap();
    symlink(&native, &alias).unwrap();
    for (file, bytes) in [
        (&rule_file, "# Original rules"),
        (
            &mcp_file,
            r#"{"mcpServers":{"demo":{"command":"fixture-only"}}}"#,
        ),
        (&ordinary_file, "{}"),
        (&backup, "original backup"),
    ] {
        fs::write(file, bytes).unwrap();
    }
    fs::hard_link(&mcp_file, &hard_alias).unwrap();
    let unchanged =
        || [&rule_file, &mcp_file, &ordinary_file, &backup].map(|path| fs::read(path).unwrap());
    let original_bytes = unchanged();
    let mut config = AppConfig {
        initialized: true,
        managed_tools: vec!["windsurf".into()],
        handled_new_tool_ids: vec!["windsurf".into()],
        ..AppConfig::default()
    };
    config.tool_paths.insert(
        "windsurf".into(),
        ToolPaths {
            config_dir: native.to_string_lossy().into_owned(),
            skills_dir: skills.to_string_lossy().into_owned(),
        },
    );
    config
        .tool_capability_overrides
        .entry("windsurf".into())
        .or_default()
        .custom_files.insert("/default/mcp.json".into(), mcp_file.to_string_lossy().into_owned());
    config.default_rules = vec![DefaultRule {
        id: "common_rule".into(),
        name: "test".into(),
        content: "test".into(),
        inject_to: vec!["windsurf".into()],
        managed_targets: Some(vec!["windsurf".into()]),
    }];
    config
        .default_rule_injection_baselines
        .custom_rule_pending_targets
        .insert("example".into(), vec!["windsurf".into()]);
    config.skill_local_inventory.sources.insert(
        "demo".into(),
        vec![SkillLocalSourceRecord {
            tool_id: "windsurf".into(),
            abs_path: link.to_string_lossy().into_owned(),
            content_hash: None,
        }],
    );
    config.skill_keep_local_choices = config.skill_local_inventory.sources.clone();
    config.custom_tools = [
        ("other-custom", alias.join("mcp_config.json")),
        ("linked-custom", hard_alias),
    ]
    .into_iter()
    .map(|(id, path)| {
        serde_json::from_value::<CustomTool>(serde_json::json!({
            "id": id, "name": id, "mcp_config": path,
        }))
        .unwrap()
    })
    .collect();
    app_config::save_config_to(&config, &user_config).unwrap();
    let snapshot = serde_json::to_value(app_config::load_config_from(&user_config)).unwrap();
    let registry = || {
        ToolRegistry::from_adapters_for_tests(vec![
            create_with_detection_path(home, application.clone()),
            Box::new(CodexAdapter::new(home.to_path_buf())),
        ])
    };
    let enabled = r#"{"disabled_builtin_tools":[]}"#;
    let paused = r#"{"disabled_builtin_tools":["windsurf"]}"#;

    with_test_policy(enabled, || {
        let registry = registry();
        let tools = registry.detect_all_for_config(&config);
        let windsurf = tools.iter().find(|tool| tool.id == "windsurf").unwrap();
        assert!(windsurf.detected && !windsurf.rule_sources.is_empty());
        assert_eq!(windsurf.managed_anchor, skills.to_string_lossy());
        assert_eq!(
            mcp::get_mcp_diagnostics_for_config_domain(&registry, "windsurf".into(), &config)
                .servers
                .len(),
            1
        );
        assert!(
            tools::list_config_files_for_config_domain(&registry, "windsurf".into(), &config)
                .is_empty()
        );
    });

    for policy in [paused, "malformed policy"] {
        with_test_policy(policy, || {
            let registry = registry();
            assert!(registry.get_adapter("windsurf").is_none());
            let detected = registry.detect_all_for_config(&config);
            assert!(detected.iter().all(|tool| tool.id != "windsurf"));
            for id in ["other-custom", "linked-custom"] {
                let custom = detected.iter().find(|tool| tool.id == id).unwrap();
                assert!(custom.capabilities.is_empty());
                assert!(
                    mcp::get_mcp_diagnostics_for_config_domain(&registry, id.into(), &config)
                        .servers
                        .is_empty()
                );
            }
            assert!(active_managed_tool_ids(&detected, &config).is_empty());
            assert!(mcp::get_mcp_diagnostics_for_config_domain(
                &registry,
                "windsurf".into(),
                &config
            )
            .source_paths
            .is_empty());
            assert!(mcp::read_mcp_server_config_fragment_domain(
                &registry,
                "windsurf".into(),
                "mcp-config".into(),
                "demo".into()
            )
            .is_err());
            assert!(rules::write_rule_domain(
                &registry,
                "windsurf".into(),
                rule_file.to_string_lossy().into_owned(),
                "changed".into(),
                None,
            )
            .is_err());
        });
    }
    with_test_policy(paused, || {
        app_config::update_config_at(&user_config, |config| {
            config.managed_tools = update_selections(&config.managed_tools, vec!["codex".into()]);
            config.handled_new_tool_ids =
                update_selections(&config.handled_new_tool_ids, vec!["codex".into()]);
            Ok(())
        })
        .unwrap();
    });
    let mut restored = app_config::load_config_from(&user_config);
    let current = serde_json::to_value(&restored).unwrap();
    for key in [
        "tool_paths",
        "tool_capability_overrides",
        "default_rules",
        "default_rule_injection_baselines",
        "skill_local_inventory",
        "skill_keep_local_choices",
    ] {
        assert_eq!(current[key], snapshot[key], "{key}");
    }
    assert_eq!(restored.managed_tools, ["codex", "windsurf"]);
    assert_eq!(restored.handled_new_tool_ids, ["codex", "windsurf"]);
    with_test_policy(enabled, || {
        let registry = registry();
        let detected = registry.detect_all_for_config(&restored);
        assert!(active_managed_tool_ids(&detected, &restored).contains(&"windsurf".into()));
        assert_eq!(
            mcp::get_mcp_diagnostics_for_config_domain(&registry, "windsurf".into(), &restored)
                .servers
                .len(),
            1
        );
        restored.managed_tools.retain(|id| id != "windsurf");
        assert!(
            !active_managed_tool_ids_for_config(&registry, &restored).contains(&"windsurf".into())
        );
        fs::remove_dir(&application).unwrap();
        assert!(registry
            .detect_all_for_config(&restored)
            .iter()
            .any(|tool| tool.id == "windsurf" && !tool.detected));
    });
    assert_eq!(unchanged(), original_bytes);
    assert!(fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(fs::read_link(&link).unwrap(), shared);
}

#[test]
fn builtin_tool_policy_blocks_config_reads_and_saves_for_an_installed_adapter() {
    use crate::domains::tools;
    use crate::platform::tool_catalog::availability::with_test_policy;

    let home = tempfile::tempdir().unwrap();
    let config_dir = home.path().join(".codex");
    let settings = config_dir.join("config.toml");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(&settings, "model = \"fixture\"").unwrap();
    let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(
        crate::adapters::codex::CodexAdapter::new(home.path().to_path_buf()),
    )]);
    let files = tools::list_config_files_for_config_domain(
        &registry,
        "codex".into(),
        &app_config::AppConfig::default(),
    );
    let id = files.iter().find(|file| file.exists).unwrap().id.clone();
    with_test_policy(r#"{"disabled_builtin_tools":["codex"]}"#, || {
        assert!(tools::list_config_files_for_config_domain(
            &registry,
            "codex".into(),
            &app_config::AppConfig::default()
        )
        .is_empty());
        assert!(tools::read_config_file_domain(&registry, "codex".into(), id.clone()).is_err());
        assert!(tools::save_config_file_domain(
            &registry,
            "codex".into(),
            id,
            "model = \"blocked\"".into(),
            None,
            &app_config::AppConfig::default(),
        )
        .is_err());
    });
    assert_eq!(
        std::fs::read_to_string(settings).unwrap(),
        "model = \"fixture\""
    );
}
