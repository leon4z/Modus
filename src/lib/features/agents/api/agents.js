// Purpose: Keep the Agents page's command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/** @returns {Promise<string[]>} */
export async function listAgentProjects() {
  return invoke("list_agent_projects");
}

/** @param {string} toolId @param {string | null} project */
export async function getAgentContext(toolId, project) {
  return invoke("get_agent_context", { toolId, project });
}

/** Only what the page lists can be read or saved. @param {string} kind @param {any} item */
function itemRef(kind, item) {
  return { kind, path: item.path, name: item.name, origin: item.origin, plugin: item.plugin ?? null };
}

/**
 * A rule or MCP server from a project, a plugin or the agent. Without a revision it is only for reading.
 * @param {string} toolId @param {string | null} project @param {string} kind @param {any} item
 * @returns {Promise<{ content: string, revision: string | null }>}
 */
export async function readAgentItem(toolId, project, kind, item) {
  return invoke("read_agent_item", { toolId, project, item: itemRef(kind, item) });
}

/**
 * @param {string} toolId @param {string} project @param {string} kind @param {any} item @param {string} content @param {string} revision
 * @returns {Promise<{ content: string, revision: string | null }>}
 */
export async function saveAgentItem(toolId, project, kind, item, content, revision) {
  return invoke("save_agent_item", { toolId, project, item: itemRef(kind, item), content, revision });
}

/** Only for a plugin the user put there by hand. @param {string} toolId @param {string} path @returns {Promise<void>} */
export async function trashAgentPlugin(toolId, path) {
  return invoke("trash_agent_plugin", { toolId, path });
}

/** Fails when the entry has changed since it was listed. @param {string} toolId @param {string | null} project @param {any} hook @returns {Promise<string>} */
export async function readAgentHook(toolId, project, hook) {
  return invoke("read_agent_hook", { toolId, project, id: hook.id });
}

/** Resolves to the backup of the file, or to nothing when a folder went to the Trash. @param {string} toolId @param {string | null} project @param {any} hook @returns {Promise<string | null>} */
export async function removeAgentHook(toolId, project, hook) {
  return invoke("remove_agent_hook", { toolId, project, id: hook.id });
}
