//! Members of an agent that get the global rule besides the agent itself. Each one is chosen by the
//! user, and only its own rule file is ever written.
use super::preview::{self, token, Operation, Preview};
use super::*;
use crate::adapters::{AgentMember, ToolRegistry};
use crate::platform::{
    config_writeback::{Snapshot, STALE_EDIT},
    tool_adapters::members::split_member,
    tool_catalog::availability,
};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;

const GLOBAL: &str = "common_rule";

pub(super) fn is_address(id: &str) -> bool {
    split_member(id).1.is_some()
}

pub(super) struct Reader {
    pub member: AgentMember,
    pub chosen: bool,
    /// The user sent the global rule of the agent to this very file, so it is written already.
    pub with_agent: bool,
}

/// Every member that has a rule file besides the usual one of its agent.
pub(super) fn readers(registry: &ToolRegistry, config: &app_config::AppConfig, active: &[String]) -> Vec<Reader> {
    let rule = config.default_rules.iter().find(|rule| rule.id == GLOBAL);
    let members = registry.members().into_iter().filter(|member| !member.is_agent && active.contains(&member.agent));
    members
        .filter_map(|member| {
            let usual = effective_targets::certified_default_global_rule_target(registry, &member.agent);
            if usual.is_some_and(|path| preview::same_path(Path::new(&path), &member.rule_file)) {
                return None;
            }
            let chosen = config.member_rule_targets.get(&member.agent).is_some_and(|ids| {
                ids.iter().any(|id| split_member(&member.address).1 == Some(id))
            });
            let with_agent = rule.is_some_and(|rule| rule_applies_to_tool(rule, &member.agent, active))
                && resolve_effective_global_rule_target(registry, config, &member.agent)
                    .is_some_and(|target| preview::same_path(Path::new(&target.expanded_key()), &member.rule_file));
            Some(Reader { member, chosen, with_agent })
        })
        .collect()
}

fn reader(registry: &ToolRegistry, config: &app_config::AppConfig, active: &[String], address: &str) -> Result<Reader, String> {
    let found = registry.of(address)?;
    let member = found.member().ok_or("rule_member_is_default")?;
    if !active.contains(&member.agent) {
        return Err(format!("Tool is not enabled for management: {}", member.agent));
    }
    let found = readers(registry, config, active).into_iter().find(|reader| reader.member.address == member.address);
    found.ok_or_else(|| "rule_member_is_default".into())
}

/// Why the rule file of a member cannot be written, if so.
fn obstacle(member: &AgentMember) -> Option<&'static str> {
    if availability::require_path(&member.rule_file, false).is_err() {
        return Some("rule_unsafe_path");
    }
    match preview::identity(&member.rule_file).as_deref() {
        Err(_) => Some("rule_unsafe_path"),
        // The folder of an OpenClaw agent can be any project, so Modus puts no new file there.
        Ok("missing") if !member.own_settings => Some("rule_member_file_missing"),
        _ => None,
    }
}

/// What the Rules page lists below the agents, and the targets of those that were chosen.
pub(super) fn states(
    registry: &ToolRegistry,
    config: &app_config::AppConfig,
    active: &[String],
    names: &HashMap<String, String>,
) -> (Vec<MemberRuleState>, Vec<ManagedRuleTargetState>) {
    let rule = config.default_rules.iter().find(|rule| rule.id == GLOBAL);
    let (mut members, mut targets) = (Vec::new(), Vec::new());
    for reader in readers(registry, config, active) {
        let member = &reader.member;
        let text = std::fs::read_to_string(&member.rule_file);
        let current = text.as_deref().map_or(ManagedBlockParse::Missing, extract_managed_block);
        let obstacle = obstacle(member);
        members.push(MemberRuleState {
            tool_id: member.address.clone(),
            agent: member.agent.clone(),
            name: member.name.clone(),
            target_path: member.rule_file.to_string_lossy().into_owned(),
            chosen: reader.chosen,
            with_agent: reader.with_agent,
            obstacle,
            has_managed_block: !matches!(current, ManagedBlockParse::Missing),
        });
        if let Some(rule) = rule.filter(|_| reader.chosen && !reader.with_agent) {
            let agent = names.get(&member.agent).unwrap_or(&member.agent);
            let missing = text.as_ref().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
            targets.push(target(config, rule, member, format!("{agent} · {}", member.name), current, obstacle, missing, text.is_err()));
        }
    }
    (members, targets)
}

#[allow(clippy::too_many_arguments)]
fn target(
    config: &app_config::AppConfig,
    rule: &app_config::DefaultRule,
    member: &AgentMember,
    tool_name: String,
    current: ManagedBlockParse,
    obstacle: Option<&'static str>,
    missing: bool,
    unread: bool,
) -> ManagedRuleTargetState {
    use ManagedRuleTargetReason::*;
    let expected_block = injection::global_rule_block(config);
    let current_block = match &current {
        ManagedBlockParse::Present(block) => Some(block.clone()),
        _ => None,
    };
    let replaced = current_block.as_ref().is_some_and(|block| injection::is_replaced_rule(config, block));
    let (mut classification, mut reason, has_managed_block, mut message) =
        management::classify_target(expected_block.clone(), current, replaced, &management::WRITABLE);
    if let Some(problem) = obstacle.or((unread && !missing).then_some("unreadable")) {
        classification = ManagedRuleTargetClassification::Unresolved;
        reason = if missing { FileMissing } else { UnreadableTarget };
        message = Some(problem.into());
    } else if missing && classification == ManagedRuleTargetClassification::RequiresSync {
        reason = FileMissing;
    }
    ManagedRuleTargetState {
        tool_id: member.address.clone(),
        tool_name,
        target_path: Some(member.rule_file.to_string_lossy().into_owned()),
        rule_set_ids: vec![rule.id.clone()],
        rule_set_names: vec![rule.name.clone()],
        classification,
        reason,
        can_read: !unread || missing,
        can_write: obstacle.is_none(),
        source_pending: replaced,
        has_managed_block,
        expected_block,
        current_block,
        message,
        issue: None,
    }
}

/// The same checks an agent gets before its file is written, for the file of one member.
pub(super) fn inspect(
    registry: &ToolRegistry,
    config: &app_config::AppConfig,
    address: &str,
    path: &Path,
    op: Operation,
) -> Result<Preview, String> {
    let active = all_rule_tool_ids(registry, config);
    let reader = reader(registry, config, &active, address)?;
    let member = &reader.member;
    if member.rule_file != path {
        return Err(STALE_EDIT.into());
    }
    availability::require_path(path, false)?;
    let identity = preview::identity(path)?;
    let missing = identity == "missing";
    let snapshot = if missing { None } else { Some(Snapshot::open_direct(path)?) };
    let prior = snapshot.as_ref().map_or("", |snapshot| snapshot.content.as_str());

    let mut tools = vec![member.address.clone()];
    let mut blocked = None;
    for (owner, _) in preview::owners(registry, config, &active, path) {
        if !tools.contains(&owner) {
            tools.push(owner);
        }
    }
    let mut warnings = Vec::new();
    if tools.len() > 1 {
        warnings.push("shared");
        if op == Operation::Remove {
            blocked = Some("shared_block");
        }
    }
    if op == Operation::Inject && (!reader.chosen || reader.with_agent) {
        blocked = Some("no_relation");
    }
    if obstacle(member).is_some() {
        blocked = Some("unresolved_target");
    }
    let expected = injection::global_rule_block(config);
    let mut current_block = None;
    match extract_managed_block(prior) {
        ManagedBlockParse::Malformed(_) => blocked = Some("malformed"),
        ManagedBlockParse::Present(old) => {
            let known = expected.as_ref().is_some_and(|new| managed_blocks_equivalent(&old, new)) || injection::is_replaced_rule(config, &old);
            if !known && op == Operation::Remove {
                blocked = Some("changed_block");
            } else if !known {
                warnings.push("drift");
            }
            current_block = Some(old);
        }
        ManagedBlockParse::Missing if op == Operation::Remove => blocked = Some("no_relation"),
        // The instructions of an OpenClaw agent may be those of a whole project.
        ManagedBlockParse::Missing if !member.own_settings && !prior.trim().is_empty() => warnings.push("agents_existing"),
        ManagedBlockParse::Missing => {}
    }
    let mut injection_content = None;
    if op == Operation::Inject {
        match &expected {
            Some(block) => {
                let body = inject_block(prior, block);
                if !matches!(extract_managed_block(&body), ManagedBlockParse::Present(_)) {
                    blocked = Some("malformed");
                }
                injection_content = Some(body);
            }
            None => blocked = Some("no_relation"),
        }
    }
    let empties_file = op == Operation::Remove && remove_block(prior).trim().is_empty();
    let mut hash = Sha256::new();
    token(&mut hash, &member.address);
    if missing {
        token(&mut hash, preview::identity(&member.root)?);
    }
    token(&mut hash, prior);
    token(&mut hash, injection_content.as_deref().unwrap_or_default());
    token(&mut hash, serde_json::to_vec(&op).unwrap());
    Ok(Preview {
        snapshot,
        injection_content,
        identity,
        path: path.into(),
        tools,
        empties_file,
        warnings,
        blocked,
        missing,
        current_block,
        expected_block: expected.filter(|_| op == Operation::Inject),
        ..Preview::default()
    }
    .sealed(hash))
}

pub(super) fn check_can_join(
    registry: &ToolRegistry,
    config: &app_config::AppConfig,
    active: &[String],
    address: &str,
) -> Result<(), String> {
    let reader = reader(registry, config, active, address)?;
    if reader.with_agent {
        return Err("rule_member_with_agent".into());
    }
    obstacle(&reader.member).map_or(Ok(()), |problem| Err(problem.into()))
}

/// `checked` is the preview the user agreed to, and the text goes only with one. A member that is
/// gone can still be taken off the list.
pub(super) fn take_out(address: &str, checked: Option<Preview>) -> Result<(), String> {
    let checked = checked.ok_or("preview_required")?;
    if checked.blocked.is_some() || checked.tools.first().map(String::as_str) != Some(address) {
        return Err(STALE_EDIT.into());
    }
    let snapshot = checked.snapshot.ok_or(STALE_EDIT)?;
    preview::replace(&checked.path, split_member(address).0, Some(&snapshot), &remove_block(&snapshot.content))
}

pub(super) fn choose(addresses: &[String], add: bool) -> Result<app_config::AppConfig, String> {
    app_config::update_config(|config| {
        for (agent, member) in addresses.iter().map(|address| split_member(address)) {
            let Some(member) = member else { continue };
            let agent = canonical_tool_id(agent, &[]);
            let chosen = config.member_rule_targets.entry(agent).or_default();
            chosen.retain(|known| known != member);
            if add {
                chosen.push(member.into());
                chosen.sort();
            }
        }
        config.member_rule_targets.retain(|_, chosen| !chosen.is_empty());
        Ok(())
    })
}
