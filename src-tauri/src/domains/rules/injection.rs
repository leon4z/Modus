// Purpose: Own rule injection targets and marker-delimited default-rule injection execution.

use super::*;
use std::collections::{HashMap, HashSet};

pub(crate) const MARKER_START: &str = "<!-- MODUS:DEFAULT:START -->";
pub(crate) const MARKER_END: &str = "<!-- MODUS:DEFAULT:END -->";
pub(crate) const LEGACY_MARKER_START: &str = "<!-- ACC:DEFAULT:START -->";
pub(crate) const LEGACY_MARKER_END: &str = "<!-- ACC:DEFAULT:END -->";

pub(crate) fn managed_marker_pairs() -> [(usize, &'static str, &'static str); 2] {
    [
        (0, MARKER_START, MARKER_END),
        (1, LEGACY_MARKER_START, LEGACY_MARKER_END),
    ]
}

fn find_managed_marker_pair(existing: &str) -> Option<(&'static str, &'static str)> {
    managed_marker_pairs()
        .into_iter()
        .filter(|(_, start, end)| existing.contains(start) || existing.contains(end))
        .min_by_key(|(index, start, _)| existing.find(start).unwrap_or(usize::MAX - index))
        .map(|(_, start, end)| (start, end))
}

fn unique_sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.retain(|id| !id.trim().is_empty());
    ids.sort();
    ids.dedup();
    ids
}

pub(crate) fn community_default_rules(
    rules: &[app_config::DefaultRule],
) -> Vec<app_config::DefaultRule> {
    rules
        .iter()
        .filter(|rule| rule.id == "common_rule")
        .cloned()
        .collect()
}

pub(crate) fn canonical_tool_id(tool_id: &str, _all_tool_ids: &[String]) -> String {
    crate::platform::tool_catalog::normalization::canonical_tool_id(tool_id)
}

pub(crate) fn managed_rule_tool_ids(
    rule: &app_config::DefaultRule,
    all_tool_ids: &[String],
) -> Vec<String> {
    let active: HashSet<&str> = all_tool_ids.iter().map(String::as_str).collect();
    if let Some(targets) = &rule.managed_targets {
        return unique_sorted(
            targets
                .iter()
                .map(|id| canonical_tool_id(id, all_tool_ids))
                .filter(|id| active.contains(id.as_str()))
                .collect(),
        );
    }
    if rule.inject_to.is_empty() {
        return unique_sorted(all_tool_ids.to_vec());
    }
    unique_sorted(
        rule.inject_to
            .iter()
            .map(|id| canonical_tool_id(id, all_tool_ids))
            .filter(|id| active.contains(id.as_str()))
            .collect(),
    )
}

pub(crate) fn rule_applies_to_tool(
    rule: &app_config::DefaultRule,
    tool_id: &str,
    all_tool_ids: &[String],
) -> bool {
    managed_rule_tool_ids(rule, all_tool_ids)
        .iter()
        .any(|id| id == tool_id)
}

pub(crate) fn build_managed_rules_block(
    rules: &[app_config::DefaultRule],
    tool_id: &str,
    all_tool_ids: &[String],
) -> Option<String> {
    build_managed_rules_block_for_tools(rules, &[tool_id.to_string()], all_tool_ids)
}

pub(crate) fn build_managed_rules_block_for_tools(
    rules: &[app_config::DefaultRule],
    tool_ids: &[String],
    all_tool_ids: &[String],
) -> Option<String> {
    let rules_content: Vec<String> = rules
        .iter()
        .filter(|r| {
            tool_ids
                .iter()
                .any(|tool_id| rule_applies_to_tool(r, tool_id, all_tool_ids))
        })
        .filter(|r| !r.content.trim().is_empty())
        .map(rule_section)
        .collect();

    if rules_content.is_empty() {
        return None;
    }

    Some(render_managed_block(&rules_content))
}

fn rule_section(rule: &app_config::DefaultRule) -> String {
    format!("## {}\n\n{}", rule.name, rule.content)
}

fn render_managed_block(sections: &[String]) -> String {
    format!(
        "{}\n{}\n{}",
        MARKER_START,
        sections.join("\n\n---\n\n"),
        MARKER_END
    )
}

/// The section with the global rule, whoever it goes to.
pub(super) fn global_rule_block(config: &app_config::AppConfig) -> Option<String> {
    let rules = community_default_rules(&config.default_rules);
    let rule = rules.first().filter(|rule| !rule.content.trim().is_empty())?;
    Some(render_managed_block(&[rule_section(rule)]))
}

/// Insert or replace a marker-delimited block in existing content.
/// Pure function - no file I/O.
pub fn inject_block(existing: &str, block: &str) -> String {
    if let Some((marker_start, marker_end)) = find_managed_marker_pair(existing) {
        if existing.contains(marker_start) && existing.contains(marker_end) {
            let start_idx = existing.find(marker_start).unwrap();
            let end_idx = existing.find(marker_end).unwrap() + marker_end.len();
            return format!(
                "{}{}{}",
                &existing[..start_idx],
                block,
                &existing[end_idx..]
            );
        }
    }
    if existing.is_empty() {
        block.to_string()
    } else {
        format!(
            "{}{}{}",
            existing,
            if existing.ends_with("\n\n") {
                ""
            } else if existing.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            },
            block
        )
    }
}

// Return the addition shown in the preview and the complete file to commit.
pub(super) fn prepare_injection(
    registry: &crate::adapters::ToolRegistry,
    tools: &[String],
    path: &std::path::Path,
    existing: &str,
    block: String,
) -> (String, String) {
    use crate::adapters::cursor::{DEFAULT_RULE, MDC_HEADER};
    if existing.trim().is_empty()
        && tools.iter().any(|id| id == "cursor")
        && registry.get_adapter("cursor").is_some_and(|adapter| {
            preview::same_path(path, &adapter.config_dir().join(DEFAULT_RULE))
        })
    {
        // Front matter must start on line one. Preserve blank lines after the new block.
        let addition = format!("{MDC_HEADER}{block}");
        let content = format!("{addition}{existing}");
        return (addition, content);
    }
    let content = inject_block(existing, &block);
    (block, content)
}

fn managed_block_body(block: &str) -> Option<&str> {
    for (_, marker_start, marker_end) in managed_marker_pairs() {
        if let (Some(start_idx), Some(end_idx)) = (block.find(marker_start), block.find(marker_end))
        {
            let body_start = start_idx + marker_start.len();
            if end_idx >= body_start {
                return Some(&block[body_start..end_idx]);
            }
        }
    }
    None
}

/// Return true when two managed blocks have identical body content, ignoring marker generations.
pub(crate) fn managed_blocks_equivalent(left: &str, right: &str) -> bool {
    managed_block_body(left) == managed_block_body(right)
}

fn managed_block_hash(block: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    managed_block_body(block).map(|body| format!("{:x}", Sha256::digest(body)))
}

const REPLACED_RULE_LIMIT: usize = 200;

/// Remember the global rule about to be replaced, so files still holding it are not mistaken for
/// files someone edited outside Modus.
pub(super) fn remember_replaced_rule(config: &mut app_config::AppConfig) {
    // A rule that contains a marker itself cannot be read back as one block.
    let hash = global_rule_block(config)
        .filter(|block| matches!(extract_managed_block(block), ManagedBlockParse::Present(_)))
        .and_then(|block| managed_block_hash(&block));
    if let Some(hash) = hash {
        let known = &mut config.replaced_rule_hashes;
        known.retain(|item| *item != hash);
        known.push(hash);
        known.drain(..known.len().saturating_sub(REPLACED_RULE_LIMIT));
    }
}

/// True when the block is an earlier global rule from Modus with no outside edits.
pub(super) fn is_replaced_rule(config: &app_config::AppConfig, block: &str) -> bool {
    managed_block_hash(block).is_some_and(|hash| config.replaced_rule_hashes.contains(&hash))
}

pub(crate) fn normalize_managed_marker_generation(content: &str) -> String {
    content
        .replace(LEGACY_MARKER_START, MARKER_START)
        .replace(LEGACY_MARKER_END, MARKER_END)
}

fn remove_marker_pair(existing: &str, marker_start: &str, marker_end: &str) -> Option<String> {
    if existing.contains(marker_start) && existing.contains(marker_end) {
        let start_idx = existing.find(marker_start).unwrap();
        let end_idx = existing.find(marker_end).unwrap() + marker_end.len();
        let before = &existing[..start_idx];
        let after = &existing[end_idx..];
        Some(format!("{}{}", before, after))
    } else {
        None
    }
}

/// Remove a marker-delimited block from existing content.
/// Pure function - no file I/O.
pub fn remove_block(existing: &str) -> String {
    if let Some((marker_start, marker_end)) = find_managed_marker_pair(existing) {
        if let Some(content) = remove_marker_pair(existing, marker_start, marker_end) {
            return content;
        }
    }
    existing.to_string()
}

pub(crate) fn inject_default_rules_domain(
    registry: &crate::adapters::ToolRegistry,
    tool_id: String,
    expected_path: Option<&str>,
) -> Result<String, String> {
    inject_default_rules_for_tools_domain(registry, tool_id.clone(), vec![tool_id], expected_path)
}

pub(crate) fn inject_default_rules_for_tools_domain(
    registry: &crate::adapters::ToolRegistry,
    target_tool_id: String,
    covered_tool_ids: Vec<String>,
    expected_path: Option<&str>,
) -> Result<String, String> {
    let config = app_config::load_config();
    inject_default_rules_for_tools_with_config(
        registry,
        &config,
        target_tool_id,
        covered_tool_ids,
        expected_path,
    )
}

pub(crate) fn inject_default_rules_for_tools_with_config(
    registry: &crate::adapters::ToolRegistry,
    config: &app_config::AppConfig,
    target_tool_id: String,
    covered_tool_ids: Vec<String>,
    expected_path: Option<&str>,
) -> Result<String, String> {
    let all_tool_ids = all_rule_tool_ids(registry, &config);
    let canonical_target_tool_id = canonical_tool_id(&target_tool_id, &all_tool_ids);
    if !all_tool_ids.contains(&canonical_target_tool_id) {
        return Err(format!(
            "Tool is not enabled for management: {}",
            target_tool_id
        ));
    }
    let target = resolve_effective_global_rule_target(registry, config, &canonical_target_tool_id)
        .ok_or("No injection target configured for this tool")?;

    // An override may have appeared or disappeared since the user reviewed the path.
    if expected_path.is_some_and(|path| shellexpand::tilde(path) != target.expanded_key()) {
        return Err("Rule target changed. Refresh the injection preview.".into());
    }
    let expanded = shellexpand::tilde(&target.raw_path).to_string();
    let target_path = std::path::Path::new(&expanded);
    let base_capabilities = registry
        .get_adapter(&target.tool_id)
        .map(|adapter| adapter.capabilities())
        .or_else(|| {
            registry
                .detect_all_for_config(config)
                .into_iter()
                .find(|tool| tool.id == target.tool_id && tool.detected)
                .map(|tool| tool.capabilities)
        })
        .ok_or_else(|| format!("Unknown tool: {}", target.tool_id))?;
    let capabilities = effective_capabilities_for_global_rule_target(
        &target.tool_id,
        &base_capabilities,
        config,
        &target,
    );
    if global_rule_target_capabilities_for_target(&target.tool_id, &capabilities, target_path)
        .is_empty()
    {
        return Err("No eligible global rule target configured for this tool".to_string());
    }

    let active_tool_ids: HashSet<&str> = all_tool_ids.iter().map(String::as_str).collect();
    let covered_tool_ids = unique_sorted(
        covered_tool_ids
            .into_iter()
            .map(|tool_id| canonical_tool_id(&tool_id, &all_tool_ids))
            .filter(|tool_id| active_tool_ids.contains(tool_id.as_str()))
            .collect(),
    );
    if covered_tool_ids.is_empty() {
        return Err("No enabled tools selected for rule injection".to_string());
    }
    let rules = community_default_rules(&config.default_rules);
    let block = if covered_tool_ids.len() == 1 {
        build_managed_rules_block(&rules, &covered_tool_ids[0], &all_tool_ids)
    } else {
        build_managed_rules_block_for_tools(&rules, &covered_tool_ids, &all_tool_ids)
    };

    if block.is_none() {
        return Ok("No default rules to inject".to_string());
    }
    let block = block.unwrap();

    preview::identity(target_path)?;
    let snapshot = if target_path.exists() {
        Some(crate::platform::config_writeback::Snapshot::open_direct(
            target_path,
        )?)
    } else {
        None
    };
    let existing = snapshot
        .as_ref()
        .map(|s| s.content.as_str())
        .unwrap_or_default();
    if let ManagedBlockParse::Malformed(message) = extract_managed_block(existing) {
        return Err(format!("Managed rule markers are malformed: {}", message));
    }

    let (_, new_content) =
        prepare_injection(registry, &covered_tool_ids, target_path, existing, block);
    for owner in covered_tool_ids.iter().filter(|id| {
        crate::platform::tool_catalog::registry::is_workbuddy(id)
            && effective_targets::normalized_override_target(config, id).is_none()
    }) {
        let adapter = registry
            .get_adapter(owner)
            .ok_or("Missing WorkBuddy adapter")?;
        crate::adapters::workbuddy::check_default(&adapter.default_config_dir(), &adapter.config_dir(), target_path)?;
    }

    preview::replace(
        target_path,
        &target.tool_id,
        snapshot.as_ref(),
        &new_content,
    )?;
    Ok(format!("Injected managed rules to {}", target.raw_path))
}

pub(crate) fn get_injection_targets_domain() -> HashMap<String, String> {
    let config = app_config::load_config();
    let registry = crate::adapters::ToolRegistry::new();
    resolved_effective_global_rule_targets(&registry, &config)
        .into_iter()
        .map(|(k, v)| (k.replace('_', "-"), v))
        .collect()
}

pub(crate) fn set_injection_target_domain(tool_id: String, path: String) -> Result<(), String> {
    crate::platform::tool_catalog::availability::require_tool(&tool_id)?;
    app_config::update_config(|config| {
        let canonical = canonical_tool_id(&tool_id, &[]);
        let target = path.trim();
        let mut custom = config.custom_tools.iter_mut();
        if let Some(tool) = custom.find(|tool| canonical_tool_id(&tool.id, &[]) == canonical) {
            // An agent the user added keeps every location in its own record.
            tool.global_rule_file = target.to_string();
            tool.rule_file = target.to_string();
            config.tool_capability_overrides.remove(&canonical);
        } else if target.is_empty() {
            if let Some(overrides) = config.tool_capability_overrides.get_mut(&canonical) {
                overrides.custom_global_rule_target = None;
            }
            config
                .tool_capability_overrides
                .retain(|_, overrides| !overrides.is_empty());
        } else {
            let overrides = config
                .tool_capability_overrides
                .entry(canonical)
                .or_default();
            overrides.custom_global_rule_target = Some(target.to_string());
        }
        Ok(())
    })
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{dev_tool::DevToolAdapter, ToolRegistry};

    #[test]
    fn codex_uses_only_the_current_nonempty_global_override() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".codex");
        std::fs::create_dir(&dir).unwrap();
        let base = dir.join("AGENTS.md");
        let priority = dir.join("AGENTS.override.md");
        std::fs::write(&base, "BASE_MARK_310").unwrap();
        let registry = ToolRegistry::for_config_test(
            Box::new(crate::adapters::codex::CodexAdapter::new(tmp.path().into())),
            true,
        );
        let mut config = app_config::AppConfig::default();
        config.default_rules = vec![app_config::DefaultRule {
            id: "common_rule".into(),
            name: "Global Rules".into(),
            content: "MANAGED_MARK_723".into(),
            inject_to: vec![],
            managed_targets: Some(vec!["codex".into()]),
        }];
        let target = || {
            resolve_effective_global_rule_target(&registry, &config, "codex")
                .unwrap()
                .raw_path
        };
        assert_eq!(target(), base.to_string_lossy());
        std::fs::write(&priority, " \n\t").unwrap();
        assert_eq!(target(), base.to_string_lossy());
        std::fs::write(&priority, "OTHER_MARK_420").unwrap();
        assert_eq!(target(), priority.to_string_lossy());
        let inject = |path: &std::path::Path| {
            inject_default_rules_for_tools_with_config(
                &registry,
                &config,
                "codex".into(),
                vec!["codex".into()],
                path.to_str(),
            )
        };
        assert!(inject(&base).is_err());
        assert_eq!(
            std::fs::read_to_string(&priority).unwrap(),
            "OTHER_MARK_420"
        );
        inject(&priority).unwrap();
        assert_eq!(std::fs::read_to_string(&base).unwrap(), "BASE_MARK_310");
        let saved = std::fs::read_to_string(&priority).unwrap();
        assert!(saved.contains("OTHER_MARK_420") && saved.contains("MANAGED_MARK_723"));
        std::fs::remove_file(&priority).unwrap();
        assert!(inject(&priority).is_err());
        assert_eq!(std::fs::read_to_string(&base).unwrap(), "BASE_MARK_310");
        assert_eq!(target(), base.to_string_lossy());
    }

    #[test]
    fn inject_block_into_empty() {
        let result = inject_block("", "BLOCK");
        assert_eq!(result, "BLOCK");
    }

    #[test]
    fn inject_block_appends_to_existing() {
        let result = inject_block("existing content", "BLOCK");
        assert_eq!(result, "existing content\n\nBLOCK");
    }

    #[test]
    fn inject_block_replaces_marker() {
        let existing = format!("before\n{}\nold rules\n{}\nafter", MARKER_START, MARKER_END);
        let result = inject_block(&existing, "NEW");
        assert_eq!(result, "before\nNEW\nafter");
    }

    #[test]
    fn inject_block_replaces_legacy_marker_with_current_marker_block() {
        let existing = format!(
            "before\n{}\nold rules\n{}\nafter",
            LEGACY_MARKER_START, LEGACY_MARKER_END
        );
        let block = format!("{}\nnew rules\n{}", MARKER_START, MARKER_END);
        let result = inject_block(&existing, &block);

        assert_eq!(result, format!("before\n{}\nafter", block));
        assert!(!result.contains(LEGACY_MARKER_START));
        assert!(!result.contains(LEGACY_MARKER_END));
    }

    #[test]
    fn inject_block_preserves_trailing_whitespace() {
        let result = inject_block("content   \n\n\n", "BLOCK");
        assert_eq!(result, "content   \n\n\nBLOCK");
    }

    #[test]
    fn managed_blocks_equivalent_ignores_marker_generation() {
        let current = format!(
            "{}\nmanaged rules\n{}",
            LEGACY_MARKER_START, LEGACY_MARKER_END
        );
        let expected = format!("{}\nmanaged rules\n{}", MARKER_START, MARKER_END);

        assert!(managed_blocks_equivalent(&current, &expected));
    }

    #[test]
    fn managed_blocks_equivalent_rejects_body_drift() {
        let current = format!("{}\nold rules\n{}", LEGACY_MARKER_START, LEGACY_MARKER_END);
        let expected = format!("{}\nnew rules\n{}", MARKER_START, MARKER_END);

        assert!(!managed_blocks_equivalent(&current, &expected));
    }

    #[test]
    fn remove_block_no_marker() {
        let result = remove_block("no markers here");
        assert_eq!(result, "no markers here");
    }

    #[test]
    fn remove_block_only_marker() {
        let existing = format!("{}\nrules\n{}", MARKER_START, MARKER_END);
        let result = remove_block(&existing);
        assert_eq!(result, "");
    }

    #[test]
    fn remove_block_only_legacy_marker() {
        let existing = format!("{}\nrules\n{}", LEGACY_MARKER_START, LEGACY_MARKER_END);
        let result = remove_block(&existing);
        assert_eq!(result, "");
    }

    #[test]
    fn remove_block_with_before() {
        let existing = format!("before\n{}\nrules\n{}", MARKER_START, MARKER_END);
        let result = remove_block(&existing);
        assert_eq!(result, "before\n");
    }

    #[test]
    fn remove_block_with_after() {
        let existing = format!("{}\nrules\n{}\nafter", MARKER_START, MARKER_END);
        let result = remove_block(&existing);
        assert_eq!(result, "\nafter");
    }

    #[test]
    fn inject_default_rules_creates_missing_user_override_target_file() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = tmp.path().join("tool-a");
        let target_path = base_dir.join("RULES.md");
        std::fs::create_dir_all(&base_dir).unwrap();
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(DevToolAdapter::new(
            "tool-a", "Tool A", "T", base_dir, false,
        ))]);
        let mut config = app_config::AppConfig::default();
        config.tool_capability_overrides.insert(
            "tool-a".to_string(),
            app_config::ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: Some(target_path.to_string_lossy().to_string()),
                shared_skill_direct_read: None,
                ..Default::default()
            },
        );
        config.default_rules = vec![app_config::DefaultRule {
            id: "common_rule".to_string(),
            name: "Global Rules".to_string(),
            content: "managed instruction".to_string(),
            inject_to: vec![],
            managed_targets: Some(vec!["tool-a".to_string()]),
        }];

        let result = inject_default_rules_for_tools_with_config(
            &registry,
            &config,
            "tool-a".to_string(),
            vec!["tool-a".to_string()],
            None,
        )
        .unwrap();

        assert!(result.contains("Injected managed rules"));
        let content = std::fs::read_to_string(&target_path).unwrap();
        assert!(content.contains(MARKER_START));
        assert!(content.contains("## Global Rules"));
        assert!(content.contains("managed instruction"));
        assert!(content.contains(MARKER_END));
    }

    #[test]
    fn inject_default_rules_creates_missing_certified_default_target_file() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = tmp.path().join("tool-a");
        std::fs::create_dir_all(&base_dir).unwrap();
        let target_path = base_dir.join("RULES.md");
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(DevToolAdapter::new(
            "tool-a", "Tool A", "T", base_dir, false,
        ))]);
        let mut config = app_config::AppConfig::default();
        config.injection_targets.clear();
        config.default_rules = vec![app_config::DefaultRule {
            id: "common_rule".to_string(),
            name: "Global Rules".to_string(),
            content: "managed instruction".to_string(),
            inject_to: vec![],
            managed_targets: Some(vec!["tool-a".to_string()]),
        }];

        let result = inject_default_rules_for_tools_with_config(
            &registry,
            &config,
            "tool-a".to_string(),
            vec!["tool-a".to_string()],
            None,
        )
        .unwrap();

        assert!(result.contains("Injected managed rules"));
        let content = std::fs::read_to_string(&target_path).unwrap();
        assert!(content.contains(MARKER_START));
        assert!(content.contains("managed instruction"));
        assert!(content.contains(MARKER_END));
    }

    #[test]
    fn inject_default_rules_rejects_malformed_existing_managed_markers() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = tmp.path().join("tool-a");
        let target_path = base_dir.join("RULES.md");
        std::fs::create_dir_all(&base_dir).unwrap();
        let malformed = format!("before\n{}\nmissing end\nafter", LEGACY_MARKER_START);
        std::fs::write(&target_path, &malformed).unwrap();
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(DevToolAdapter::new(
            "tool-a", "Tool A", "T", base_dir, false,
        ))]);
        let mut config = app_config::AppConfig::default();
        config.tool_capability_overrides.insert(
            "tool-a".to_string(),
            app_config::ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: Some(target_path.to_string_lossy().to_string()),
                shared_skill_direct_read: None,
                ..Default::default()
            },
        );
        config.default_rules = vec![app_config::DefaultRule {
            id: "common_rule".to_string(),
            name: "Global Rules".to_string(),
            content: "managed instruction".to_string(),
            inject_to: vec![],
            managed_targets: Some(vec!["tool-a".to_string()]),
        }];

        let result = inject_default_rules_for_tools_with_config(
            &registry,
            &config,
            "tool-a".to_string(),
            vec!["tool-a".to_string()],
            None,
        );

        assert!(result.unwrap_err().contains("malformed"));
        assert_eq!(std::fs::read_to_string(&target_path).unwrap(), malformed);
    }

    #[test]
    fn inject_default_rules_without_active_rule_keeps_existing_managed_block() {
        let tmp = tempfile::tempdir().unwrap();
        let base_dir = tmp.path().join("tool-a");
        let target_path = base_dir.join("RULES.md");
        std::fs::create_dir_all(&base_dir).unwrap();
        let existing = format!("before\n{}\nold\n{}\nafter", MARKER_START, MARKER_END);
        std::fs::write(&target_path, &existing).unwrap();
        let registry = ToolRegistry::from_adapters_for_tests(vec![Box::new(DevToolAdapter::new(
            "tool-a", "Tool A", "T", base_dir, false,
        ))]);
        let mut config = app_config::AppConfig::default();
        config.initialized = true;
        config.managed_tools = vec!["tool-a".to_string()];
        config.tool_capability_overrides.insert(
            "tool-a".to_string(),
            app_config::ToolCapabilityOverrides {
                custom_rule_source_type: None,
                custom_rule_source_path: None,
                custom_global_rule_target: Some(target_path.to_string_lossy().to_string()),
                shared_skill_direct_read: None,
                ..Default::default()
            },
        );
        config.default_rules = vec![app_config::DefaultRule {
            id: "custom_rule".to_string(),
            name: "Custom Rule".to_string(),
            content: "disabled target only".to_string(),
            inject_to: vec![],
            managed_targets: Some(vec!["tool-b".to_string()]),
        }];

        let result = inject_default_rules_for_tools_with_config(
            &registry,
            &config,
            "tool-a".to_string(),
            vec!["tool-a".to_string()],
            None,
        )
        .unwrap();

        assert_eq!(result, "No default rules to inject");
        assert_eq!(std::fs::read_to_string(&target_path).unwrap(), existing);
    }

    #[test]
    fn remove_block_with_before_and_after() {
        let existing = format!("before\n{}\nrules\n{}\nafter", MARKER_START, MARKER_END);
        let result = remove_block(&existing);
        assert_eq!(result, "before\n\nafter");
    }
}
