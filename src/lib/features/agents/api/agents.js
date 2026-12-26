// Purpose: Keep the read-only agent view's command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/** @returns {Promise<string[]>} */
export async function listAgentProjects() {
  return invoke("list_agent_projects");
}

/** @param {string} toolId @param {string | null} project */
export async function getAgentContext(toolId, project) {
  return invoke("get_agent_context", { toolId, project });
}

/** Reads the file again. The page itself never holds commands or keys. @param {string} toolId @param {string | null} project @param {any} item @returns {Promise<string>} */
export async function readAgentServer(toolId, project, item) {
  return invoke("read_agent_server", { toolId, project, path: item.path, name: item.name, origin: item.origin, plugin: item.plugin ?? null });
}
