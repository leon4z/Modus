// Purpose: Keep MCP command wrappers in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/**
 * @param {string} toolId
 */
export async function listMcpServers(toolId) {
  return invoke("list_mcp_servers", { toolId });
}

/**
 * @param {string} toolId
 */
export async function getMcpDiagnostics(toolId) {
  return invoke("get_mcp_diagnostics", { toolId });
}

/**
 * @param {string} toolId
 */
export async function listMcpConfigSources(toolId) {
  return invoke("list_mcp_config_sources", { toolId });
}

/**
 * @param {string} toolId
 * @param {string} sourceId
 * @param {string} serverName
 */
export async function readMcpServerConfigFragment(toolId, sourceId, serverName) {
  return invoke("read_mcp_server_config_fragment", { toolId, sourceId, serverName });
}

/**
 * @param {string} toolId
 * @param {string} sourceId
 * @param {string} serverName
 * @param {string} content
 * @param {string} [expectedRevision]
 */
export async function saveMcpServerConfigFragment(toolId, sourceId, serverName, content, expectedRevision) {
  return invoke("save_mcp_server_config_fragment", {
    toolId, sourceId, serverName, content,
    ...(expectedRevision ? { expectedRevision } : {}),
  });
}

/** Where a new server can go. Nothing is written. @param {any} server */
export async function listMcpAddPlaces(server) {
  return invoke("mcp_add_places", { server });
}

/** @param {any} server @param {{ tool_id: string, source_id: string }[]} targets */
export async function previewMcpServer(server, targets) {
  return invoke("mcp_add_preview", { server, targets });
}

/** @param {any} server @param {{ tool_id: string, source_id: string }[]} targets */
export async function addMcpServer(server, targets) {
  return invoke("mcp_add", { server, targets });
}

/** @param {string} name @returns {Promise<boolean>} */
export async function isMcpProgramFound(name) {
  return invoke("mcp_program_found", { name });
}

/** Removes one entry and returns the backup of the file. @param {string} toolId @param {string} sourceId @param {string} serverName @param {string} expectedRevision */
export async function removeMcpServer(toolId, sourceId, serverName, expectedRevision) {
  return invoke("mcp_remove", { toolId, sourceId, serverName, expectedRevision });
}
