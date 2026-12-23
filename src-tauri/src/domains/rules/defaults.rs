// Purpose: Own default rule and injection baseline persistence for the Rules domain.

use super::*;
use crate::platform::tool_catalog::availability;

pub(crate) fn list_default_rules_domain() -> Vec<app_config::DefaultRule> {
    let config = app_config::load_config();
    config
        .default_rules
        .into_iter()
        .filter(|rule| rule.id == "common_rule")
        .collect()
}

pub(crate) fn get_default_rule_injection_baselines_domain(
) -> app_config::DefaultRuleInjectionBaselines {
    let config = app_config::load_config();
    config.default_rule_injection_baselines
}

pub(crate) fn set_default_rule_injection_baselines_domain(
    mut baselines: app_config::DefaultRuleInjectionBaselines,
) -> Result<(), String> {
    app_config::update_config(|config| {
        for (rule, targets) in &config.default_rule_injection_baselines.custom_rule_pending_targets {
            let next = baselines.custom_rule_pending_targets.remove(rule).unwrap_or_default();
            let retained = availability::retain_selections(targets, next);
            if !retained.is_empty() {
                baselines.custom_rule_pending_targets.insert(rule.clone(), retained);
            }
        }
        config.default_rule_injection_baselines = baselines;
        Ok(())
    })
    .map(|_| ())
}

pub(crate) fn save_default_rule_domain(rule: app_config::DefaultRule) -> Result<(), String> {
    if rule.id != "common_rule" {
        return Err("Custom Rules are not available".to_string());
    }
    app_config::update_config(|config| {
        store_rule(config, rule);
        Ok(())
    })
    .map(|_| ())
}

pub(super) fn store_rule(config: &mut app_config::AppConfig, rule: app_config::DefaultRule) {
    if config
        .default_rules
        .iter()
        .any(|old| old.id == rule.id && (old.name != rule.name || old.content != rule.content))
    {
        injection::remember_replaced_rule(config);
    }
    if let Some(existing) = config.default_rules.iter_mut().find(|r| r.id == rule.id) {
        let mut next = rule;
        if next.inject_to.is_empty()
            && existing.inject_to.iter().any(|id| !availability::is_available(id))
        {
            next.inject_to = existing.inject_to.clone();
        } else {
            next.inject_to = availability::retain_selections(&existing.inject_to, next.inject_to);
        }
        next.managed_targets = next.managed_targets.map(|targets| availability::retain_selections(
            existing.managed_targets.as_deref().unwrap_or_default(), targets
        )).or_else(|| existing.managed_targets.clone());
        *existing = next;
    } else {
        config.default_rules.push(rule);
    }
}

pub(crate) fn delete_default_rule_domain(rule_id: String) -> Result<(), String> {
    if rule_id != "common_rule" {
        return Err("Custom Rules are not available".to_string());
    }
    app_config::update_config(|config| {
        injection::remember_replaced_rule(config);
        config.default_rules.retain(|r| r.id != rule_id);
        Ok(())
    })
    .map(|_| ())
}
