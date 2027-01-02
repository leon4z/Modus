// Purpose: Keep Skills inventory, file operations, and notes command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/**
 * @param {string} toolId
 */
export async function listSkills(toolId) {
  return invoke("list_skills", { toolId });
}

export async function listAllSkills() {
  return invoke("list_all_skills");
}

/**
 * @param {string} skillPath
 */
export async function readSkillContent(skillPath) {
  return invoke("read_skill_content", { skillPath });
}

/**
 * @param {string} skillPath
 */
export async function listSkillFiles(skillPath) {
  return invoke("list_skill_files", { skillPath });
}

/**
 * @param {string} skillPath
 * @param {string} relativePath
 */
export async function readSkillFile(skillPath, relativePath) {
  return invoke("read_skill_file", { skillPath, relativePath });
}

/**
 * @param {string} skillPath
 * @param {string} relativePath
 * @param {string} content
 * @param {string} expectedContent Content shown when editing started
 */
export async function writeSkillFile(skillPath, relativePath, content, expectedContent) {
  return invoke("write_skill_file", { skillPath, relativePath, content, expectedContent });
}

/**
 * @param {string} markdown
 * @param {string} targetLanguage
 * @param {string} expectedMode
 * @param {{strategy: string, services: string[]}} [expectedOnline]
 */
export async function translateMarkdown(markdown, targetLanguage, expectedMode, expectedOnline) {
  return invoke("translate_markdown", { markdown, targetLanguage, expectedMode, expectedOnline });
}

export async function listGenericSkills() {
  return invoke("list_generic_skills");
}

export async function listSkillsOverview() {
  return invoke("list_skills_overview");
}

export async function scanSkillInventory() {
  return invoke("scan_skill_inventory");
}

/**
 * @param {string} skillName
 */
export async function scanSkillInventoryEntry(skillName) {
  return invoke("scan_skill_inventory_entry", { skillName });
}

/**
 * @param {string} skillName
 */
export async function getSkillNote(skillName) {
  return invoke("get_skill_note", { skillName });
}

/**
 * @param {string} skillName
 * @param {string} note
 */
export async function setSkillNote(skillName, note) {
  return invoke("set_skill_note", { skillName, note });
}

export async function getAllSkillNotes() {
  return invoke("get_all_skill_notes");
}

/**
 * @param {string} skillName
 * @param {string} toolId
 * @param {string} mode - Shared-directory install uses "symlink".
 * @param {string|null} sourcePath - absolute path to the source skill directory
 */
export async function previewInstall(skillName, toolId, mode, sourcePath = null) {
  return invoke("install_skill_v2", { skillName, toolId, mode, sourcePath, dryRun: true });
}

/**
 * @param {string} skillName
 * @param {string} toolId
 * @param {string} mode - Shared-directory install uses "symlink".
 * @param {string|null} sourcePath - absolute path to the source skill directory
 * @param {string} [target] - where the preview said it goes. Nothing is done if that is not true any more.
 */
export async function executeInstall(skillName, toolId, mode, sourcePath = null, target = undefined) {
  return invoke("install_skill_v2", { skillName, toolId, mode, sourcePath, target, dryRun: false });
}

/**
 * @param {string} skillName
 * @param {string} toolId - target tool
 * @param {string} sourcePath - absolute path to the source skill directory
 */
export async function previewCopySkillToTool(skillName, toolId, sourcePath) {
  return invoke("copy_skill_to_tool", { skillName, toolId, sourcePath, dryRun: true });
}

/**
 * @param {string} skillName
 * @param {string} toolId
 * @param {string} sourcePath
 * @param {string} [target] - where the preview said it goes
 */
export async function executeCopySkillToTool(skillName, toolId, sourcePath, target = undefined) {
  return invoke("copy_skill_to_tool", { skillName, toolId, sourcePath, target, dryRun: false });
}

/**
 * @param {string} skillName
 * @param {string} sourcePath
 * @param {string} newSkillName
 */
export async function previewRenameSkillSource(skillName, sourcePath, newSkillName) {
  return invoke("rename_skill_source", { skillName, sourcePath, newSkillName, dryRun: true });
}

/**
 * @param {string} skillName
 * @param {string} sourcePath
 * @param {string} newSkillName
 */
export async function executeRenameSkillSource(skillName, sourcePath, newSkillName) {
  return invoke("rename_skill_source", { skillName, sourcePath, newSkillName, dryRun: false });
}

/**
 * @param {string} skillName
 * @param {string} toolId
 * @param {string | null} [sourcePath=null]
 */
export async function previewUninstall(skillName, toolId, sourcePath = null) {
  return invoke("uninstall_skill_v2", { skillName, toolId, sourcePath, dryRun: true });
}

/**
 * @param {string} skillName
 * @param {string} toolId
 * @param {string | null} [sourcePath=null]
 */
export async function executeUninstall(skillName, toolId, sourcePath = null) {
  return invoke("uninstall_skill_v2", { skillName, toolId, sourcePath, dryRun: false });
}

/**
 * @param {string} skillName
 * @param {string} toolId
 * @param {string | null} [sourcePath=null]
 */
export async function previewDeleteFromTool(skillName, toolId, sourcePath = null) {
  return invoke("delete_skill_from_tool_v2", { skillName, toolId, sourcePath, dryRun: true });
}

/**
 * @param {string} skillName
 * @param {string} toolId
 * @param {string | null} [sourcePath=null]
 */
export async function executeDeleteFromTool(skillName, toolId, sourcePath = null) {
  return invoke("delete_skill_from_tool_v2", { skillName, toolId, sourcePath, dryRun: false });
}

/**
 * @param {string} skillName
 * @param {string} keepSourcePath
 * @param {string[]} deleteSourcePaths
 */
export async function previewCleanupDuplicateSkillSources(skillName, keepSourcePath, deleteSourcePaths) {
  return invoke("cleanup_duplicate_skill_sources", { skillName, keepSourcePath, deleteSourcePaths, dryRun: true });
}

/**
 * @param {string} skillName
 * @param {string} keepSourcePath
 * @param {string[]} deleteSourcePaths
 */
export async function executeCleanupDuplicateSkillSources(skillName, keepSourcePath, deleteSourcePaths) {
  return invoke("cleanup_duplicate_skill_sources", { skillName, keepSourcePath, deleteSourcePaths, dryRun: false });
}

export function skillDestinations() {
  return invoke("skill_destinations");
}

/** @param {string} id @param {string} root @param {string} name @param {string} content */
export function createLocalSkill(id, root, name, content) {
  return invoke("create_local_skill", { id, root, name, content });
}

/** @param {string} source @param {string} relative @param {boolean} folder */
export function createSkillEntry(source, relative, folder) {
  return invoke("create_skill_entry", { source, relative, folder });
}

/** @param {string} name @param {string} path @param {boolean} remove @param {string | null} [expected] */
export function changeSharedSource(name, path, remove, expected = null) {
  return invoke("change_shared_source", { name, path, remove, expected });
}

/** @param {string} left @param {string} right @returns {Promise<string>} */
export function diffSkillText(left, right) {
  return invoke("diff_skill_text", {left, right});
}

/** @param {string} source @param {string} relative @param {{trash: {folder: boolean}} | {rename: string}} action */
export function changeSkillEntry(source, relative, action) {
  return invoke("change_skill_entry", {source, relative, action});
}
