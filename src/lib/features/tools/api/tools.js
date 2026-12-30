// Purpose: Keep tool discovery and tool-management command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

export async function listTools() {
  return invoke("list_tools");
}

/**
 * @param {string} toolId
 */
export async function refreshTool(toolId) {
  return invoke("refresh_tool", { toolId });
}

export async function getInjectionTargets() {
  return invoke("get_injection_targets");
}

/**
 * @param {string} toolId
 * @param {string} path
 */
export async function setInjectionTarget(toolId, path) {
  return invoke("set_injection_target", { toolId, path });
}

/**
 * @param {string} toolId
 * @param {string} defaultFolder
 * @param {string} folder Empty for the built-in location.
 * @returns {Promise<{ rules: number, skills: number, servers: number, configs: number }>}
 */
export async function setToolFolder(toolId, defaultFolder, folder) {
  return invoke("set_tool_folder", { toolId, defaultFolder, folder });
}

/**
 * @param {string} folder
 * @returns {Promise<Record<string, string>>}
 */
export async function findFolderSources(folder) {
  return invoke("find_folder_sources", { folder });
}

export async function getCustomTools() {
  return invoke("get_custom_tools");
}

/**
 * @param {object} tool
 */
export async function addCustomTool(tool) {
  return invoke("add_custom_tool", { tool });
}

/**
 * @param {string} toolId
 */
export async function removeCustomTool(toolId) {
  return invoke("remove_custom_tool", { toolId });
}

export async function getManagedTools() {
  return invoke("get_managed_tools");
}

export async function getHandledNewToolIds() {
  return invoke("get_handled_new_tool_ids");
}

/**
 * @param {string[]} toolIds
 */
export async function setHandledNewToolIds(toolIds) {
  return invoke("set_handled_new_tool_ids", { toolIds });
}

/**
 * @param {string[]} toolIds
 * @param {string[]} [before] The list the choice was made from. Only the difference is saved.
 */
export async function setManagedTools(toolIds, before) {
  return invoke("set_managed_tools", { toolIds, before });
}
