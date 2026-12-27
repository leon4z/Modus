//! Exercise native rule discovery, target selection and write checks in temporary homes.
use super::preview::{self, Operation};
use crate::adapters::*;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn put(home: &Path, name: &str, text: &str) -> PathBuf {
    let file = home.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, text).unwrap();
    file
}

fn adapters(h: &Path) -> ToolRegistry {
    ToolRegistry::from_adapters_for_tests(builtins(h))
}

fn builtins(h: &Path) -> Vec<Box<dyn ToolAdapter>> {
    vec![
        antigravity_2::create(h),
        Box::new(claude_code::ClaudeCodeAdapter::new(h.into())),
        codebuddy::create(h),
        Box::new(codex::CodexAdapter::new(h.into())),
        deepseek_harness::create(h),
        github_copilot::create(h),
        cursor::create(h),
        hermes_agent::create(h),
        kimi_code::create(h),
        kiro::create(h),
        minimax_code::create(h),
        zcode::create(h),
        Box::new(openclaw::OpenClawAdapter::new(h.into())),
        opencode::create(h),
        pi_agent::create(h),
        qoder::create(h),
        qoder_cn::create(h),
        trae::test_desktop(h, "trae"),
        trae::test_desktop(h, "trae-cn"),
        workbuddy::create(h),
        workbuddy_ai::create(h),
    ]
}

#[test]
fn all_tools_list_native_files_and_prefer_an_explicit_target() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let cases = [
        ("antigravity-2", ".gemini/GEMINI.md"),
        ("claude-code", ".claude/CLAUDE.md"),
        ("codebuddy", ".codebuddy/CODEBUDDY.md"),
        ("codex", ".codex/AGENTS.override.md"),
        ("deepseek-harness", ".dsh/AGENTS.md"),
        ("github-copilot", ".copilot/copilot-instructions.md"),
        ("cursor", ".cursor/rules/AGENTS.mdc"),
        ("hermes-agent", ".hermes/SOUL.md"),
        ("kiro", ".kiro/steering/AGENTS.md"),
        ("kimi-code", ".kimi-code/AGENTS.md"),
        ("minimax-code", ".minimax/AGENTS.md"),
        ("zcode", ".zcode/AGENTS.md"),
        ("openclaw", ".openclaw/workspace/AGENTS.md"),
        ("opencode", ".config/opencode/AGENTS.md"),
        ("pi-agent", ".pi/agent/AGENTS.md"),
        ("qoder", ".qoder/AGENTS.md"),
        ("qoder-cn", ".qoder-cn/AGENTS.md"),
        ("trae", ".trae/user_rules/AGENTS.md"),
        ("trae-cn", ".trae-cn/user_rules/AGENTS.md"),
        ("workbuddy", ".workbuddy/SOUL.md"),
        ("workbuddy-ai", ".workbuddy-ai/SOUL.md"),
    ];
    for (_, path) in cases {
        put(home, path, "text");
    }
    put(home, ".codex/AGENTS.md", "base");
    put(
        home,
        ".workbuddy/auth/workbuddy-desktop.info.logged-out",
        "",
    );
    put(home, &format!("{AI_SESSION}.logged-out"), "");
    let memory = put(home, ".openclaw/workspace/MEMORY.md", "private");
    let mut tools = builtins(home);
    assert_eq!(tools.len(), cases.len());
    for (id, name) in cases {
        let file = home.join(name);
        let index = tools.iter().position(|tool| tool.id() == id).unwrap();
        let tool = tools.swap_remove(index);
        let rules = tool.read_rules().unwrap();
        let registry = ToolRegistry::for_config_test(tool, true);
        assert_eq!(
            rules.iter().filter(|r| Path::new(&r.path) == file).count(),
            1,
            "{id}: {name}"
        );
        assert!(!rules.iter().any(|r| Path::new(&r.path) == memory));
        let mut config = super::app_config::AppConfig::default();
        let target = super::resolve_effective_global_rule_target(&registry, &config, id);
        assert_eq!(
            target.map(|t| PathBuf::from(t.raw_path)),
            Some(file.clone()),
            "{id}"
        );
        let custom = if id == "cursor" {
            home.join(".cursor/rules/custom.mdc")
        } else {
            home.join(format!("{id}-custom.md"))
        };
        config
            .tool_capability_overrides
            .entry(id.into())
            .or_default()
            .custom_global_rule_target = Some(custom.to_string_lossy().to_string());
        let target = super::resolve_effective_global_rule_target(&registry, &config, id).unwrap();
        assert_eq!(Path::new(&target.raw_path), custom, "{id}");
        config.initialized = true;
        config.managed_tools = vec![id.into()];
        config.default_rules = vec![super::app_config::DefaultRule {
            id: "common_rule".into(),
            name: "Global".into(),
            content: "policy".into(),
            inject_to: vec![],
            managed_targets: Some(vec![id.into()]),
        }];
        let review = preview::inspect_with_config(
            &registry,
            id,
            &target.raw_path,
            Operation::Inject,
            "",
            config,
        )
        .unwrap_or_else(|reason| panic!("{id}: {reason}"));
        assert!(review.manual && review.blocked.is_none(), "{id}");
        let expected = review.expected_block.clone().unwrap();
        assert!(expected.starts_with(super::MARKER_START), "{id}");
        preview::apply_injection(review, id).unwrap();
        assert_eq!(fs::read_to_string(custom).unwrap(), expected, "{id}");
        assert_eq!(fs::read_to_string(file).unwrap(), "text", "{id}");
    }
}

fn injection_config(id: &str) -> super::app_config::AppConfig {
    let mut config = super::app_config::AppConfig::default();
    config.initialized = true;
    config.managed_tools = vec![id.into()];
    config.default_rules = vec![super::app_config::DefaultRule {
        id: "common_rule".into(),
        name: "Global".into(),
        content: "first".into(),
        inject_to: vec![],
        managed_targets: Some(vec![id.into()]),
    }];
    config
}

#[test]
fn markdown_directory_defaults_preserve_personal_rules_and_require_opt_in() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let other = put(home, ".kiro/steering/AGENTS.global.md", "keep");
    for (adapter, relative_file) in [
        (kiro::create(home), ".kiro/steering/AGENTS.md"),
        (trae::test_desktop(home, "trae"), ".trae/user_rules/AGENTS.md"),
        (trae::test_desktop(home, "trae-cn"), ".trae-cn/user_rules/AGENTS.md"),
    ] {
        let id = adapter.id().to_owned();
        let registry = ToolRegistry::for_config_test(adapter, true);
        let file = home.join(relative_file);
        let inspect = || {
            preview::inspect_with_config(
                &registry,
                &id,
                file.to_str().unwrap(),
                Operation::Inject,
                "",
                injection_config(&id),
            )
            .unwrap()
        };
        let missing = inspect();
        assert!(missing.missing && missing.warnings.is_empty() && !file.exists());
        let personal = "personal instructions";
        put(home, relative_file, personal);
        assert!(preview::apply_injection(missing, &id).is_err());
        let existing = inspect();
        assert_eq!(existing.warnings, ["agents_existing"]);
        preview::apply_injection(existing, &id).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with(personal));
        assert_eq!(text.matches(super::MARKER_START).count(), 1);
        assert!(inspect().warnings.is_empty());
        fs::remove_file(&file).unwrap();
        preview::apply_injection(inspect(), &id).unwrap();
        assert!(fs::read_to_string(&file).unwrap().starts_with(super::MARKER_START));
    }
    assert_eq!(fs::read_to_string(other).unwrap(), "keep");
}

#[test]
fn agents_targets_follow_disk_spelling_and_reject_unloaded_extensions() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let file = put(home, ".trae/user_rules/agents.md", "personal");
    let target = file.with_file_name("AGENTS.md");
    if !target.exists() {
        return; // Distinct names on a case-sensitive volume.
    }
    let tool = trae::test_desktop(home, "trae");
    assert_eq!(tool.read_rules().unwrap().len(), 1);
    assert!(tool.capabilities().iter().any(|c| c.id == "agents-rule" && Path::new(&c.source_path) == file));
    fs::rename(&file, file.with_file_name("AGENTS.MD")).unwrap();
    assert!(!tool.capabilities().iter().any(|c| c.id == "agents-rule"));
}

#[test]
fn old_grok_managed_file_requires_review_before_injecting_a_second_file() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let registry = ToolRegistry::for_config_test(cursor::create(home), true);
    let target = home.join(".cursor/rules/AGENTS.mdc");
    let inspect = || preview::inspect_with_config(
        &registry, "cursor", target.to_str().unwrap(), Operation::Inject, "",
        injection_config("cursor"),
    ).unwrap();
    let old = put(home, ".cursor/rules/modus.mdc", "personal");
    assert!(inspect().warnings.is_empty());
    let managed = format!("{}\nold\n{}", super::MARKER_START, super::MARKER_END);
    fs::write(&old, &managed).unwrap();
    assert_eq!(inspect().warnings, ["grok_legacy"]);
    assert!(!target.exists());
    assert_eq!(fs::read_to_string(old).unwrap(), managed);
}

#[test]
fn grok_injection_creates_one_mdc_and_keeps_the_header_outside_the_managed_block() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let file = home.join(".cursor/rules/AGENTS.mdc");
    let other = put(home, ".grok/rules/keep.md", "TUI");
    let registry = ToolRegistry::for_config_test(cursor::create(home), true);
    let mut config = injection_config("cursor");
    let inspect = |config| {
        preview::inspect_with_config(
            &registry,
            "cursor",
            file.to_str().unwrap(),
            Operation::Inject,
            "",
            config,
        )
        .unwrap()
    };
    let first = inspect(config.clone());
    assert!(first.missing && !first.manual && first.warnings.is_empty());
    assert!(!file.exists());
    let header = "---\nalwaysApply: true\n---\n\n";
    let expected = format!(
        "{header}<!-- MODUS:DEFAULT:START -->\n## Global\n\nfirst\n<!-- MODUS:DEFAULT:END -->"
    );
    assert_eq!(first.expected_block.as_deref(), Some(expected.as_str()));
    preview::apply_injection(first, "cursor").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);
    let state = super::get_managed_rules_state_for_config(&registry, &config);
    assert_eq!(
        state.targets[0].classification,
        super::ManagedRuleTargetClassification::InSync
    );

    config.default_rules[0].content = "second".into();
    preview::apply_injection(inspect(config.clone()), "cursor").unwrap();
    let updated = expected.replace("first", "second");
    assert_eq!(fs::read_to_string(&file).unwrap(), updated);
    assert_eq!(super::remove_block(&updated), header);
    assert_eq!(fs::read_to_string(other).unwrap(), "TUI");

    fs::write(&file, header).unwrap();
    let join = inspect(config.clone());
    assert!(join.warnings.is_empty());
    preview::apply_injection(join, "cursor").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), updated);

    fs::write(&file, " \r\n").unwrap();
    let blank = inspect(config.clone());
    assert!(blank.warnings.is_empty());
    preview::apply_injection(blank, "cursor").unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        format!("{updated} \r\n")
    );

    let custom = "---\nalwaysApply: false\n---\n\noriginal";
    fs::write(&file, custom).unwrap();
    let review = inspect(config.clone());
    assert_eq!(review.warnings, ["agents_existing"]);
    assert!(!serde_json::to_string(&review).unwrap().contains("original"));
    fs::write(&file, "external edit").unwrap();
    assert!(preview::apply_injection(review, "cursor").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "external edit");
    fs::write(&file, custom).unwrap();
    preview::apply_injection(inspect(config.clone()), "cursor").unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        updated.replace(header, &format!("{custom}\n\n"))
    );

    fs::write(&file, "").unwrap();
    super::inject_default_rules_for_tools_with_config(
        &registry,
        &config,
        "cursor".into(),
        vec!["cursor".into()],
        file.to_str(),
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), updated);
}

#[test]
fn grok_shared_target_uses_the_same_header_when_another_tool_injects() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let file = put(home, ".cursor/rules/AGENTS.mdc", "");
    let alternate = file.with_file_name("agents.mdc");
    // Exercise case aliases on macOS without treating distinct files as aliases elsewhere.
    let shared = if alternate.exists() {
        &alternate
    } else {
        &file
    };
    let registry = ToolRegistry::for_config_test(cursor::create(home), true);
    let mut config = injection_config("cursor");
    config.managed_tools.push("custom-shared".into());
    config.default_rules[0].managed_targets = Some(config.managed_tools.clone());
    config.custom_tools.push(
        serde_json::from_value(serde_json::json!({
            "id": "custom-shared", "name": "Shared", "global_rule_file": shared
        }))
        .unwrap(),
    );
    let inspect = || {
        preview::inspect_with_config(
            &registry,
            "custom-shared",
            shared.to_str().unwrap(),
            Operation::Inject,
            "",
            config.clone(),
        )
        .unwrap()
    };
    let first = inspect();
    assert_eq!(first.warnings, ["shared"]);
    assert_eq!(first.tools, ["custom-shared", "cursor"]);
    preview::apply_injection(first, "custom-shared").unwrap();
    assert!(fs::read_to_string(&file)
        .unwrap()
        .starts_with(cursor::MDC_HEADER));
    fs::write(&file, "other rules").unwrap();
    assert_eq!(inspect().warnings, ["agents_existing", "shared"]);
}

#[test]
fn opencode_checks_current_references_and_ignores_legacy_config() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    for (i, file) in ["config.json", "opencode.json", "opencode.jsonc"]
        .iter()
        .enumerate()
    {
        put(
            home,
            &format!(".config/opencode/{file}"),
            &format!(r#"{{"instructions":["~/test{i}.md"]}}"#),
        );
        put(home, &format!("test{i}.md"), "test");
    }
    let tool = opencode::create(home);
    let rules = tool.read_rules().unwrap();
    assert_eq!(rules.len(), 2);
    for i in [1, 2] {
        assert!(rules
            .iter()
            .any(|r| Path::new(&r.path) == home.join(format!("test{i}.md"))));
    }
    let registry = ToolRegistry::for_config_test(tool, true);
    let path = home.join("test1.md");
    let p = path.to_str().unwrap();
    let change = preview::inspect(&registry, "opencode", p, Operation::Save, "updated").unwrap();
    put(home, ".config/opencode/config.json", "{}");
    assert!(preview::verify(
        &registry,
        "opencode",
        p,
        Operation::Save,
        "updated",
        &change.revision
    )
    .is_ok());
    put(home, ".config/opencode/opencode.json", "{}");
    assert!(preview::verify(
        &registry,
        "opencode",
        p,
        Operation::Save,
        "updated",
        &change.revision
    )
    .is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "test");
}

#[test]
fn pi_creation_preview_does_not_write_and_checks_both_files() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let old = put(home, ".pi/agent/CLAUDE.md", "old");
    let new = home.join(".pi/agent/AGENTS.md");
    let path = new.to_str().unwrap();
    let registry = adapters(home);
    let change = preview::inspect(&registry, "pi-agent", path, Operation::Create, "").unwrap();
    assert!(change.warnings.is_empty());
    assert!(!new.exists());
    fs::write(&old, "other").unwrap();
    assert!(preview::verify(
        &registry,
        "pi-agent",
        path,
        Operation::Create,
        "",
        &change.revision
    )
    .is_err());
    assert!(!new.exists());
}

#[test]
fn external_and_same_content_replacements_invalidate_save_and_delete() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let file = put(home, ".claude/rules/main.md", "original");
    let registry = adapters(home);
    let path = file.to_str().unwrap();
    for op in [
        Operation::Save,
        Operation::Delete,
        Operation::Rename,
        Operation::Copy,
    ] {
        let change = preview::inspect(&registry, "claude-code", path, op, "new.md").unwrap();
        let other = put(home, "replacement", "original");
        fs::rename(other, &file).unwrap();
        assert!(preview::verify(
            &registry,
            "claude-code",
            path,
            op,
            "new.md",
            &change.revision
        )
        .is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "original");
    }
    fs::hard_link(&file, home.join("alias")).unwrap();
    assert!(preview::inspect(&registry, "claude-code", path, Operation::Save, "new").is_err());
}

#[test]
fn a_rule_edit_is_independent_of_client_switches_and_frontmatter() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let file = put(
        h,
        ".cursor/rules/a.mdc",
        "---\nalwaysApply: true\n---\ntext",
    );
    let path = file.to_str().unwrap();
    let registry = adapters(h);
    let body = "---\nalwaysApply: false\n---\ntext";
    let change = preview::inspect(&registry, "cursor", path, Operation::Save, body).unwrap();
    assert!(change.warnings.is_empty());
    put(h, ".grok/config.toml", "[compat.cursor]\nrules = false");
    assert!(preview::verify(
        &registry,
        "cursor",
        path,
        Operation::Save,
        body,
        &change.revision
    )
    .is_ok());
}

#[test]
fn qoder_ambiguous_default_allows_an_explicit_target_and_previews_only_file_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    for adapter in [qoder::create(h), qoder_cn::create(h)] {
        let id = adapter.id().to_owned();
        put(
            h,
            &format!(".{id}/settings.json"),
            r#"{"context":{"fileName":["QODER.md","TEAM.md"]}}"#,
        );
        let file = put(h, &format!(".{id}/AGENTS.md"), "original");
        let path = file.to_str().unwrap();
        let registry = ToolRegistry::for_config_test(adapter, true);
        let mut config = super::app_config::default_config();
        config.initialized = true;
        config.managed_tools = vec![id.clone()];
        config.default_rules = vec![super::app_config::DefaultRule {
            id: "common_rule".into(),
            name: "Global".into(),
            content: "policy".into(),
            inject_to: vec![],
            managed_targets: Some(vec![id.clone()]),
        }];
        let inspect = |config, op| {
            preview::inspect_with_config(&registry, &id, path, op, "", config).unwrap()
        };
        assert_eq!(
            inspect(config.clone(), Operation::Inject).blocked,
            Some("qoder_target")
        );
        config
            .tool_capability_overrides
            .entry(id.clone())
            .or_default()
            .custom_global_rule_target = Some(path.into());
        let manual = inspect(config.clone(), Operation::Inject);
        assert!(manual.manual && manual.warnings.is_empty() && manual.blocked.is_none());
        assert_eq!(fs::read_to_string(&file).unwrap(), "original");
        let block = manual.expected_block.unwrap();
        for (text, empty) in [(block.clone(), true), (format!("{block}\ncustom"), false)] {
            fs::write(&file, &text).unwrap();
            let removal = inspect(config.clone(), Operation::Remove);
            assert_eq!(removal.blocked, None);
            assert_eq!(removal.empties_file, empty);
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
        }
    }
}

#[test]
fn entry_commit_checks_the_whole_directory_and_never_overwrites_a_new_destination() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let file = put(h, ".claude/rules/team/x.md", "old");
    let empty = h.join(".claude/rules/team/empty");
    fs::create_dir(&empty).unwrap();
    let registry = adapters(h);
    let dir = file.parent().unwrap().to_str().unwrap();
    let prepare = |op| {
        preview::inspect(&registry, "claude-code", dir, op, "new")
            .unwrap()
            .entry
            .unwrap()
    };
    let plan = prepare(Operation::Delete);
    assert!(plan
        .listing
        .deletes
        .contains(&empty.to_string_lossy().to_string()));
    let added = put(h, ".claude/rules/team/empty/extra.md", "late");
    assert!(plan.apply("claude-code").is_err());
    assert!(added.exists() && file.exists());
    let plan = prepare(Operation::Rename);
    fs::write(&file, "replaced").unwrap();
    assert!(plan.apply("claude-code").is_err());
    let plan = prepare(Operation::Rename);
    fs::create_dir(h.join(".claude/rules/new")).unwrap();
    assert!(plan.apply("claude-code").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "replaced");
    let dest = prepare(Operation::Delete).apply("claude-code").unwrap();
    assert_eq!(
        fs::read_to_string(dest.join("empty/extra.md")).unwrap(),
        "late"
    );
    assert_eq!(fs::read_to_string(dest.join("x.md")).unwrap(), "replaced");
    assert!(!file.exists());
    fs::remove_dir_all(dest.parent().unwrap()).unwrap();
}

#[test]
fn special_files_cannot_be_selected_as_ordinary_injection_targets() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let registry = adapters(h);
    for (tool, name) in [
        ("pi-agent", ".pi/agent/APPEND_SYSTEM.md"),
        ("pi-agent", ".pi/agent/SYSTEM.md"),
        ("openclaw", ".openclaw/workspace/MEMORY.md"),
        ("codex", ".codex/../other.md"),
        ("codex", ".codex/*.md"),
    ] {
        let mut config = super::app_config::AppConfig::default();
        config
            .tool_capability_overrides
            .entry(tool.into())
            .or_default()
            .custom_global_rule_target = Some(h.join(name).to_string_lossy().to_string());
        assert!(super::resolve_effective_global_rule_target(&registry, &config, tool).is_none());
    }
}

#[cfg(unix)]
#[test]
fn linked_auxiliary_config_does_not_block_an_independent_rule_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let file = put(
        h,
        ".cursor/rules/one.mdc",
        "---\nalwaysApply: true\n---\ntext",
    );
    let settings = put(h, ".grok/external.toml", "[compat.cursor]\nrules=false");
    std::os::unix::fs::symlink(&settings, h.join(".grok/config.toml")).unwrap();
    let registry = adapters(h);
    let change = preview::inspect(
        &registry,
        "cursor",
        file.to_str().unwrap(),
        Operation::Save,
        "hello",
    )
    .unwrap();
    assert!(change.blocked.is_none());
    let opened = super::read_rule_content_domain(file.to_string_lossy().to_string()).unwrap();
    assert_eq!(opened.identity, Some(change.identity));
}

#[test]
fn an_unresolved_codex_override_does_not_select_the_base_file() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let primary = put(h, ".codex/AGENTS.md", "base");
    fs::create_dir(h.join(".codex/AGENTS.override.md")).unwrap();
    let registry = adapters(h);
    assert!(
        super::resolve_effective_global_rule_target(&registry, &Default::default(), "codex")
            .is_none()
    );
    assert_eq!(fs::read_to_string(primary).unwrap(), "base");
}

const AI_SESSION: &str = "Library/Application Support/CodeBuddyExtension/Data/Public/auth/workbuddy-desktop-ai.info";

#[test]
fn workbuddy_ai_requires_its_own_account_evidence_and_rechecks_before_writing() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let root = home.join(".workbuddy-ai");
    let soul = put(home, ".workbuddy-ai/user-a-b-personal/SOUL.md", "before");
    let domestic = put(home, ".workbuddy/user-a-b-personal/SOUL.md", "other");
    let cache = workbuddy_snapshot(home, None);
    let snapshot = fs::read_to_string(cache).unwrap();
    let ai_cache = ".workbuddy-ai/storage/skeleton/account-snapshot.json";
    put(home, ai_cache, &snapshot);
    put(home, ".workbuddy-ai/auth/workbuddy-desktop.info", "");
    assert_eq!(workbuddy::default_soul(&root, &root), None);
    put(home, AI_SESSION, "");
    put(home, ai_cache, &snapshot);
    assert_eq!(workbuddy::default_soul(&root, &root).as_deref(), Some(soul.as_path()));
    let registry = ToolRegistry::for_config_test(workbuddy_ai::create(home), true);
    let mut config = super::app_config::AppConfig::default();
    config.managed_tools = vec!["workbuddy-ai".to_owned()];
    config.default_rules = vec![super::app_config::DefaultRule {
        id: "common_rule".into(), name: "Global".into(), content: "hello".into(),
        inject_to: vec![], managed_targets: Some(config.managed_tools.clone()),
    }];
    let change = preview::inspect_with_config(
        &registry, "workbuddy-ai", soul.to_str().unwrap(), Operation::Inject, "", config,
    ).unwrap();
    put(home, &format!("{AI_SESSION}.logged-out"), "");
    assert_eq!(workbuddy::default_soul(&root, &root), None);
    assert!(preview::apply_injection(change, "workbuddy-ai").is_err());
    fs::remove_file(home.join(ai_cache)).unwrap();
    assert_eq!(workbuddy::default_soul(&root, &root), Some(root.join("SOUL.md")));
    assert_eq!(fs::read_to_string(soul).unwrap(), "before");
    assert_eq!(fs::read_to_string(domestic).unwrap(), "other");
}

fn workbuddy_snapshot_json(tenant: Option<&str>) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    serde_json::json!({
        "primary": {
            "uid": "a-b", "version": 1, "nickname": "Demo", "savedAt": now.as_millis(),
            "type": if tenant.is_some() { "ultimate" } else { "personal" },
            "enterpriseId": tenant,
        }
    })
    .to_string()
}

fn workbuddy_snapshot(home: &Path, tenant: Option<&str>) -> PathBuf {
    put(home, ".workbuddy/auth/workbuddy-desktop.info", "");
    put(
        home,
        ".workbuddy/storage/skeleton/account-snapshot.json",
        &workbuddy_snapshot_json(tenant),
    )
}

#[test]
fn workbuddy_switches_between_existing_accounts_and_rejects_old_preview() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let device = put(h, ".workbuddy/SOUL.md", "device");
    let personal = put(h, ".workbuddy/user-a-b-personal/SOUL.md", "personal");
    let team = put(h, ".workbuddy/user-a-b-org/SOUL.md", "org");
    let registry = ToolRegistry::for_config_test(workbuddy::create(h), true);
    let mut config = super::app_config::AppConfig::default();
    config.initialized = true;
    config.managed_tools = vec!["workbuddy".into()];
    config.default_rules = vec![super::app_config::DefaultRule {
        id: "common_rule".into(),
        name: "Global".into(),
        content: "hello".into(),
        inject_to: vec![],
        managed_targets: Some(config.managed_tools.clone()),
    }];
    let review = |path: &Path, cfg: &super::app_config::AppConfig| {
        preview::inspect_with_config(
            &registry,
            "workbuddy",
            path.to_str().unwrap(),
            Operation::Inject,
            "",
            cfg.clone(),
        )
    };
    assert!(review(&device, &config).is_err());
    workbuddy_snapshot(h, None);
    let old = review(&personal, &config).unwrap();
    assert!(old.warnings.is_empty() && old.blocked.is_none() && !old.manual);
    assert!(review(&device, &config).is_err());
    let cache = workbuddy_snapshot(h, Some("org"));
    assert!(review(&personal, &config).is_err());
    assert!(preview::apply_injection(old, "workbuddy").is_err());
    let new = review(&team, &config).unwrap();
    preview::apply_injection(new, "workbuddy").unwrap();
    assert!(fs::read_to_string(&team).unwrap().contains("hello"));
    assert_eq!(fs::read_to_string(&personal).unwrap(), "personal");
    assert_eq!(fs::read_to_string(&device).unwrap(), "device");

    fs::remove_file(cache).unwrap();
    assert!(review(&device, &config).is_err());
    put(h, ".workbuddy/auth/workbuddy-desktop.info.logged-out", "");
    assert!(review(&device, &config)
        .unwrap()
        .warnings
        .contains(&"device_only"));
    config
        .tool_capability_overrides
        .entry("workbuddy".into())
        .or_default()
        .custom_global_rule_target = Some(personal.display().to_string());
    let pinned = review(&personal, &config).unwrap();
    assert!(pinned.manual);
    workbuddy_snapshot(h, Some("org"));
    assert!(review(&personal, &config).unwrap().manual);
    preview::apply_injection(pinned, "workbuddy").unwrap();
    assert!(fs::read_to_string(&personal).unwrap().contains("hello"));
    assert_eq!(fs::read_to_string(&device).unwrap(), "device");
}

#[test]
fn workbuddy_session_refresh_keeps_the_snapshot_account_for_both_editions() {
    for (id, session) in [
        ("workbuddy", ".workbuddy/auth/workbuddy-desktop.info"),
        ("workbuddy-ai", AI_SESSION),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let root = home.join(format!(".{id}"));
        let personal = root.join("user-a-b-personal/SOUL.md");
        let team = root.join("user-a-b-org/SOUL.md");
        fs::create_dir_all(personal.parent().unwrap()).unwrap();
        let update_account = |tenant| {
            put(home, session, "");
            let cache = put(
                &root,
                "storage/skeleton/account-snapshot.json",
                &workbuddy_snapshot_json(tenant),
            );
            let modified = fs::metadata(&cache).unwrap().modified().unwrap();
            fs::File::options()
                .write(true)
                .open(home.join(session))
                .unwrap()
                .set_modified(modified + std::time::Duration::from_secs(18))
                .unwrap();
        };

        update_account(None);
        assert_eq!(workbuddy::default_soul(&root, &root).as_ref(), Some(&personal), "{id}");
        assert!(!personal.exists());
        let adapter = if id == "workbuddy-ai" {
            workbuddy_ai::create(home)
        } else {
            workbuddy::create(home)
        };
        let registry = ToolRegistry::for_config_test(adapter, true);
        let mut config = super::app_config::AppConfig::default();
        config.initialized = true;
        config.managed_tools = vec![id.into()];
        config.default_rules = vec![super::app_config::DefaultRule {
            id: "common_rule".into(),
            name: "Global".into(),
            content: "hello".into(),
            inject_to: vec![],
            managed_targets: Some(config.managed_tools.clone()),
        }];
        let review = |path: &Path| {
            preview::inspect_with_config(
                &registry,
                id,
                path.to_str().unwrap(),
                Operation::Inject,
                "",
                config.clone(),
            )
            .unwrap()
        };
        let old = review(&personal);
        fs::create_dir_all(team.parent().unwrap()).unwrap();
        fs::write(&team, "team").unwrap();
        update_account(Some("org"));
        assert_eq!(workbuddy::default_soul(&root, &root).as_ref(), Some(&team), "{id}");
        assert!(preview::apply_injection(old, id).is_err());
        assert!(!personal.exists());
        preview::apply_injection(review(&team), id).unwrap();
        assert!(fs::read_to_string(&team).unwrap().contains("hello"));
        fs::remove_file(home.join(session)).unwrap();
        assert_eq!(workbuddy::default_soul(&root, &root), None, "{id}");
    }
}

#[test]
fn workbuddy_rejects_unsafe_sessions_and_conflicting_logout_for_both_editions() {
    for (id, session) in [
        ("workbuddy", ".workbuddy/auth/workbuddy-desktop.info"),
        ("workbuddy-ai", AI_SESSION),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let root = home.join(format!(".{id}"));
        fs::create_dir_all(root.join("user-a-b-personal")).unwrap();
        let cache = put(
            &root,
            "storage/skeleton/account-snapshot.json",
            &workbuddy_snapshot_json(None),
        );
        let login = home.join(session);
        fs::create_dir_all(&login).unwrap();
        assert_eq!(workbuddy::default_soul(&root, &root), None, "{id}");
        fs::remove_dir(&login).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(&cache, &login).unwrap();
            assert_eq!(workbuddy::default_soul(&root, &root), None, "{id}");
            fs::remove_file(&login).unwrap();
            let auth = login.parent().unwrap();
            let moved = auth.with_extension("moved");
            fs::rename(auth, &moved).unwrap();
            symlink(&moved, auth).unwrap();
            put(home, session, "");
            assert_eq!(workbuddy::default_soul(&root, &root), None, "{id}");
            fs::remove_file(auth).unwrap();
            fs::rename(moved, auth).unwrap();
        }
        let logout = put(home, &format!("{session}.logged-out"), "");
        fs::remove_file(cache).unwrap();
        let time = fs::metadata(logout).unwrap().modified().unwrap();
        fs::File::create(login)
            .unwrap()
            .set_modified(time + std::time::Duration::from_secs(1))
            .unwrap();
        assert_eq!(workbuddy::default_soul(&root, &root), None, "{id}");
    }
}

#[test]
fn workbuddy_does_not_guess_from_stale_partial_or_unsafe_state() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let root = h.join(".workbuddy");
    put(h, ".workbuddy/SOUL.md", "device");
    let account = root.join("user-a-b-personal");
    let cache = workbuddy_snapshot(h, None);
    assert_eq!(workbuddy::default_soul(&root, &root), None);
    fs::create_dir(&account).unwrap();
    let soul = account.join("SOUL.md");
    assert_eq!(workbuddy::default_soul(&root, &root), Some(soul.clone()));
    let mut stale: serde_json::Value = serde_json::from_slice(&fs::read(&cache).unwrap()).unwrap();
    stale["primary"]["savedAt"] = 0.into();
    for invalid in ["{".to_owned(), " ".repeat(4097), stale.to_string()] {
        fs::write(&cache, invalid).unwrap();
        assert_eq!(workbuddy::default_soul(&root, &root), None);
    }
    for tenant in ["../../personal", "org-personal", "-org"] {
        if !tenant.contains('/') {
            fs::create_dir(root.join(format!("user-a-b-{tenant}"))).unwrap();
        }
        workbuddy_snapshot(h, Some(tenant));
        assert_eq!(workbuddy::default_soul(&root, &root), None);
    }
    fs::create_dir(root.join("user-a-b-org")).unwrap();
    workbuddy_snapshot(h, Some("org"));
    let mut mixed: serde_json::Value = serde_json::from_slice(&fs::read(&cache).unwrap()).unwrap();
    mixed["primary"]["type"] = "personal".into();
    fs::write(&cache, mixed.to_string()).unwrap();
    assert_eq!(workbuddy::default_soul(&root, &root), None);
    workbuddy_snapshot(h, None);
    let marker = put(h, ".workbuddy/auth/workbuddy-desktop.info.logged-out", "");
    assert_eq!(workbuddy::default_soul(&root, &root), None);
    fs::remove_file(&cache).unwrap();
    fs::remove_file(marker).unwrap();
    workbuddy_snapshot(h, None);
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(root.join("SOUL.md"), &soul).unwrap();
        assert_eq!(workbuddy::default_soul(&root, &root), None);
        fs::remove_file(soul).unwrap();
        fs::rename(&cache, h.join("linked")).unwrap();
        symlink(h.join("linked"), cache).unwrap();
        assert_eq!(workbuddy::default_soul(&root, &root), None);
    }
}

#[test]
fn activating_an_account_with_only_soul_expires_the_device_save_preview() {
    for id in ["workbuddy", "workbuddy-ai"] {
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        let device = put(h, &format!(".{id}/SOUL.md"), "device");
        let registry = adapters(h);
        let path = device.to_str().unwrap();
        let change = preview::inspect(&registry, id, path, Operation::Save, "draft").unwrap();
        let account = put(h, &format!(".{id}/user-a-b-personal/SOUL.md"), "account");
        let cache = workbuddy_snapshot(h, None);
        if id == "workbuddy-ai" {
            put(h, AI_SESSION, "");
            put(h, ".workbuddy-ai/storage/skeleton/account-snapshot.json", &fs::read_to_string(cache).unwrap());
        }
        assert_eq!({ let root = device.parent().unwrap(); workbuddy::default_soul(root, root) }, Some(account));
        assert!(preview::verify(&registry, id, path, Operation::Save, "draft", &change.revision).is_err(), "{id}");
        assert_eq!(fs::read_to_string(device).unwrap(), "device");
    }
}

#[test]
fn changing_workbuddy_account_candidates_expires_the_device_preview() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let device = put(h, ".workbuddy/SOUL.md", "device");
    let registry = adapters(h);
    let path = device.to_str().unwrap();
    let change = preview::inspect(&registry, "workbuddy", path, Operation::Save, "draft").unwrap();
    put(h, ".workbuddy/user-other-team/SOUL.md", "account");
    assert!(preview::verify(
        &registry,
        "workbuddy",
        path,
        Operation::Save,
        "draft",
        &change.revision
    )
    .is_err());
    assert_eq!(fs::read_to_string(device).unwrap(), "device");
}

#[test]
fn parent_directory_actions_include_inactive_owners_of_nested_files() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path();
    let file = put(h, ".claude/rules/team/policy.md", "kept");
    let registry = adapters(h);
    let mut config = super::app_config::AppConfig::default();
    config.initialized = true;
    config.managed_tools = vec!["claude-code".into()];
    config.default_rules = vec![super::app_config::DefaultRule {
        id: "common_rule".into(),
        name: "Global".into(),
        content: "policy".into(),
        inject_to: vec![],
        managed_targets: Some(vec!["claude-code".into(), "codex".into()]),
    }];
    for id in ["codex", "claude-code"] {
        config
            .tool_capability_overrides
            .entry(id.into())
            .or_default()
            .custom_global_rule_target = Some(file.to_string_lossy().to_string());
    }
    for op in [Operation::Rename, Operation::Delete] {
        let preview = preview::inspect_with_config(
            &registry,
            "claude-code",
            file.parent().unwrap().to_str().unwrap(),
            op,
            "renamed",
            config.clone(),
        )
        .unwrap();
        assert!(preview.warnings.contains(&"shared") && preview.warnings.contains(&"managed_path"));
        assert_eq!(preview.managed_paths, vec![file.clone()]);
        assert_eq!(preview.tools, ["claude-code", "codex"]);
    }
    assert_eq!(fs::read_to_string(file).unwrap(), "kept");
}

#[test]
fn updating_the_global_rule_only_flags_blocks_edited_outside_modus() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let registry =
        ToolRegistry::for_config_test(Box::new(claude_code::ClaudeCodeAdapter::new(home.into())), true);
    let file = put(home, ".claude/CLAUDE.md", "personal\n");
    let mut config = injection_config("claude-code");
    let inspect = |config: &super::app_config::AppConfig| {
        let path = file.to_str().unwrap();
        preview::inspect_with_config(&registry, "claude-code", path, Operation::Inject, "", config.clone())
            .unwrap()
    };
    let save = |config: &mut super::app_config::AppConfig, content: &str| {
        let mut rule = config.default_rules[0].clone();
        rule.content = content.into();
        super::store_rule(config, rule);
    };
    preview::apply_injection(inspect(&config), "claude-code").unwrap();

    // Skipping a version must not make the older synced block look foreign.
    save(&mut config, "second version");
    assert!(inspect(&config).warnings.is_empty());
    save(&mut config, "third version");
    let update = inspect(&config);
    assert!(update.warnings.is_empty() && update.current_block.is_some());

    let synced = fs::read_to_string(&file).unwrap();
    let edited = synced.replace(super::MARKER_END, "added by hand\n<!-- MODUS:DEFAULT:END -->");
    fs::write(&file, edited).unwrap();
    assert!(preview::apply_injection(update, "claude-code").is_err());
    assert_eq!(inspect(&config).warnings, ["drift"]);

    // Edits outside the managed section are kept and need no extra confirmation.
    fs::write(&file, format!("{synced}\nmore personal text\n")).unwrap();
    let update = inspect(&config);
    assert!(update.warnings.is_empty());
    preview::apply_injection(update, "claude-code").unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("personal\n") && text.contains("third version"));
    assert!(text.ends_with("more personal text\n"));

    // Neither identical content nor a rule that breaks the markers is remembered.
    let known = config.replaced_rule_hashes.len();
    save(&mut config, "third version");
    assert_eq!(config.replaced_rule_hashes.len(), known);
    save(&mut config, &format!("prefix\n{}\nsuffix", super::MARKER_END));
    save(&mut config, "fourth version");
    assert_eq!(config.replaced_rule_hashes.len(), known + 1);
}

#[test]
fn a_preview_does_not_rescan_protected_folders_for_every_tool() {
    use crate::platform::tool_catalog::availability::{with_test_policy, SOURCE_SCANS};
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let registry = adapters(home);
    let file = put(home, ".claude/CLAUDE.md", "personal\n");
    let mut config = injection_config("claude-code");
    config.managed_tools = registry.tool_ids();
    config.default_rules[0].managed_targets = Some(registry.tool_ids());
    with_test_policy(r#"{"disabled_builtin_tools":["windsurf"]}"#, || {
        SOURCE_SCANS.with(|scans| scans.set(0));
        let path = file.to_str().unwrap();
        preview::inspect_with_config(&registry, "claude-code", path, Operation::Inject, "", config)
            .unwrap();
        let scans = SOURCE_SCANS.with(|scans| scans.get());
        // Opening the injection dialog previews every tool, so one scan per tool adds up fast.
        assert!(scans > 0 && scans < registry.tool_ids().len(), "{scans} scans");
    });
}
