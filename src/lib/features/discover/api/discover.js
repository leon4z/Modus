// Purpose: Keep the commands for finding and adding skills in one frontend domain API.
import { invoke } from "$lib/shared/api/invoke.js";

/** @param {string} query */
export async function searchSkills(query) {
  return invoke("discover_search", { query });
}

/** @param {string} address @param {number} request Higher than in every earlier call. */
export async function openRepository(address, request) {
  return invoke("discover_open", { address, request });
}

/** Stops the downloads of all earlier requests. @param {number} request */
export async function cancelOpening(request) {
  return invoke("discover_cancel", { request });
}

/** @param {number} id @param {string} folder @param {{ places?: boolean }} [options] `places` also finds where it can go, which takes longer. */
export async function inspectSkill(id, folder, { places = false } = {}) {
  return invoke("discover_skill", { id, folder, places });
}

/** @param {number} id @param {string} folder @param {string} file */
export async function readRemoteFile(id, folder, file) {
  return invoke("discover_read", { id, folder, file });
}

/** @param {number} id @param {string} folder @param {{ id: string, root: string }[]} targets */
export async function addSkill(id, folder, targets) {
  return invoke("discover_add", { id, folder, targets });
}

/**
 * Checks a repository opened from the copy on this Mac.
 * @param {string} address @param {number} request
 * @returns {Promise<boolean>} whether a newer copy is ready to open
 */
export async function refreshRepository(address, request) {
  return invoke("discover_refresh", { address, request });
}

/** GitHub's directory of MCP servers. @param {string} query */
export async function searchServers(query) {
  return invoke("discover_servers", { query });
}

/** @param {string} agent */
export async function listPlugins(agent) {
  return invoke("discover_plugins", { agent });
}

/** Agents on this Mac that can have the plugin, the given one first. @param {string} agent @param {string} id */
export async function getPluginTargets(agent, id) {
  return invoke("discover_plugin_targets", { agent, id });
}

/** What a plugin adds to the agent. @param {string} agent @param {string} id */
export async function inspectPlugin(agent, id) {
  return invoke("discover_plugin_parts", { agent, id });
}

/** A file of the plugin that was inspected last. @param {string} agent @param {string} id @param {string} file */
export async function readPluginFile(agent, id, file) {
  return invoke("discover_plugin_read", { agent, id, file });
}

/** The command Modus runs for this. @param {string} agent @param {string} id @param {boolean} add */
export async function getPluginCommand(agent, id, add) {
  return invoke("discover_plugin_command", { agent, id, add });
}

/** Installs or uninstalls a plugin. Another command than `line` does not run. @param {string} agent @param {string} id @param {boolean} add @param {string} line */
export async function changePlugin(agent, id, add, line) {
  return invoke("discover_plugin_change", { agent, id, add, line });
}

/** The command that installs the agent's command line, or null without Homebrew. @param {string} agent */
export async function getCliCommand(agent) {
  return invoke("discover_cli_command", { agent });
}

/** Another command than `line` does not run. @param {string} agent @param {string} line */
export async function installCli(agent, line) {
  return invoke("discover_cli_install", { agent, line });
}
