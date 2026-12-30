// Purpose: Keep Rules command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/** @param {string} toolId @param {string} path @param {string} operation @param {string} [content] */
export function previewRuleChange(toolId, path, operation, content = "") {
  return invoke("preview_rule_change", { toolId, path, operation, content });
}

/**
 * @param {string} toolId
 * @param {string} path
 * @param {string} content
 * @param {string} expectedContent
 * @param {string} revision
 */
export async function writeRule(toolId, path, content, expectedContent, revision) {
  return invoke("write_rule", { toolId, path, content, expectedContent, revision });
}

/**
 * @param {string} toolId
 * @param {string} path
 * @param {string} content
 * @param {string} revision
 */
export async function createRuleFile(toolId, path, content, revision) {
  return invoke("create_rule_file", { toolId, path, content, revision });
}

/**
 * @param {string} toolId
 * @param {string} path
 */
export async function createRuleDirectory(toolId, path) {
  return invoke("create_rule_directory", { toolId, path });
}

/**
 * @param {string} toolId
 * @param {string} path
 * @param {boolean} dryRun
 * @param {string} [revision]
 */
export async function deleteRuleEntry(toolId, path, dryRun = true, revision) {
  return invoke("delete_rule_entry", { toolId, path, dryRun, revision });
}

/**
 * @param {string} toolId
 * @param {string} path
 * @param {string} newName
 * @param {string} revision
 */
export async function renameRuleEntry(toolId, path, newName, revision) {
  return invoke("rename_rule_entry", { toolId, path, newName, revision });
}

/**
 * @param {string} path
 */
export async function readRuleContent(path) {
  return invoke("read_rule_content", { path });
}

/**
 * @param {string} sourceToolId
 * @param {string} targetToolId
 * @param {string} targetPath
 * @param {string} content
 * @param {boolean} append
 * @param {string} revision
 */
export async function copyRule(sourceToolId, targetToolId, targetPath, content, append, revision) {
  return invoke("copy_rule", { sourceToolId, targetToolId, targetPath, content, append, revision });
}

/**
 * @param {string} leftContent
 * @param {string} leftLabel
 * @param {string} rightContent
 * @param {string} rightLabel
 */
export async function diffRules(leftContent, leftLabel, rightContent, rightLabel) {
  return invoke("diff_rules", { leftContent, leftLabel, rightContent, rightLabel });
}

export async function listDefaultRules() {
  return invoke("list_default_rules");
}

export async function getDefaultRuleInjectionBaselines() {
  return invoke("get_default_rule_injection_baselines");
}

/**
 * @param {object} baselines
 */
export async function setDefaultRuleInjectionBaselines(baselines) {
  return invoke("set_default_rule_injection_baselines", { baselines });
}

/**
 * @param {object} rule
 * @param {string} [expectedContent] The text the change was made from. Fails when it is another one by now.
 */
export async function saveDefaultRule(rule, expectedContent) {
  return invoke("save_default_rule", { rule, expectedContent });
}

/**
 * @param {string} ruleId
 */
export async function deleteDefaultRule(ruleId) {
  return invoke("delete_default_rule", { ruleId });
}

/**
 * @param {string} toolId
 * @param {string} expectedPath
 * @param {string} revision
 */
export async function injectDefaultRules(toolId, expectedPath, revision) {
  return invoke("inject_default_rules", { toolId, expectedPath, revision });
}

export async function getManagedRulesState() {
  return invoke("get_managed_rules_state");
}

/**
 * @param {string} ruleId
 * @param {string[]} toolIds
 */
export async function adoptRuleManagementTargets(ruleId, toolIds) {
  return invoke("adopt_rule_management_targets", { ruleId, toolIds });
}

/**
 * @param {string[]} toolIds
 */
export async function syncManagedRuleTargets(toolIds) {
  return invoke("sync_managed_rule_targets", { toolIds });
}

/**
 * @param {string} ruleId
 * @param {string[]} toolIds
 * @param {{ removeManagedBlock?: boolean, dryRun?: boolean, revision?: string, expectedPath?: string }} [options]
 */
export async function leaveRuleManagementTargets(ruleId, toolIds, options = {}) {
  return invoke("leave_rule_management_targets", {
    ruleId,
    toolIds,
    removeManagedBlock: Boolean(options.removeManagedBlock),
    dryRun: Boolean(options.dryRun),
    revision: options.revision,
    expectedPath: options.expectedPath,
  });
}
