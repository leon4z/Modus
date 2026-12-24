// Purpose: Keep the read-only agent view's command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/** @returns {Promise<import("../domain/agentContext.js").RecordedProject[]>} */
export async function listAgentProjects() {
  return invoke("list_agent_projects");
}

/** @param {string} toolId @param {string | null} project */
export async function getAgentContext(toolId, project) {
  return invoke("get_agent_context", { toolId, project });
}
