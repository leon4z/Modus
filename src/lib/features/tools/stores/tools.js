import { writable, derived, get } from "svelte/store";
import { listTools } from "$lib/features/tools/api/tools.js";
import { t } from "$lib/shared/i18n/index.js";

/**
 * @typedef {{id: string, detected: boolean, [key: string]: any}} Tool
 */

/** @type {import('svelte/store').Writable<Tool[]>} */
export const tools = writable([]);
/** @type {import('svelte/store').Writable<string | null>} */
export const activeToolId = writable(null);
export const activeView = writable("dashboard");
/** @type {import('svelte/store').Writable<string | null>} */
export const pendingSubTab = writable(null); // set to "tool" when navigating from dashboard with toolId
/** @type {import('svelte/store').Writable<"global" | "tool">} */
export const activeRulesTab = writable("global");
/** @type {import('svelte/store').Writable<string[]>} */
export const managedToolIds = writable([]); // tool IDs user chose to manage
export const appInitialized = writable(false);
export const theme = writable("system"); // "light", "dark", "system"

/** @param {Tool} tool */
function toolDisplayName(tool) {
  return String(tool?.name || tool?.tool_name || tool?.id || "");
}

/**
 * Sort tools by the user-visible name with a stable id tie-breaker.
 * @param {Tool} a
 * @param {Tool} b
 */
export function compareToolsByDisplayName(a, b) {
  return toolDisplayName(a).localeCompare(toolDisplayName(b), undefined, { sensitivity: "base" })
    || String(a?.id || a?.tool_id || "").localeCompare(String(b?.id || b?.tool_id || ""));
}

/** @param {Tool[]} list */
export function sortToolsByDisplayName(list) {
  return [...(list || [])].sort(compareToolsByDisplayName);
}

export const activeTool = derived(
  [tools, activeToolId],
  ([$tools, $activeToolId]) => {
    const sorted = sortToolsByDisplayName($tools);
    if (!$activeToolId) return sorted.find((/** @type {Tool} */ t) => t.detected) || null;
    return $tools.find((/** @type {Tool} */ t) => t.id === $activeToolId) || null;
  }
);

// All detected tools (installed on disk)
export const detectedTools = derived(tools, ($tools) =>
  sortToolsByDisplayName($tools.filter((/** @type {Tool} */ t) => t.detected))
);

// Only managed & detected tools — used in rules/skills/config tabs
export const managedTools = derived(
  [detectedTools, managedToolIds],
  ([$detected, $managed]) => {
    const managed = new Set($managed.map(String));
    return sortToolsByDisplayName($detected.filter((/** @type {Tool} */ t) => managed.has(t.id)));
  }
);

/**
 * Agents, each followed by its members as if they were agents of their own. Where there are members,
 * the row of the agent says what it stands for: its default member, or what all of them share.
 * `agentId` is the agent a row belongs to and `member` what it is called inside that agent.
 * @param {Tool[]} list @param {(key: string) => string} translate
 * @returns {(Tool & { agentId: string, member: string, onlySkills?: string[] })[]}
 */
export function withMembers(list, translate) {
  return list.flatMap((agent) => {
    if (!agent.members?.length) return [{ ...agent, agentId: agent.id, member: "" }];
    const isMember = agent.members.some((/** @type {any} */ member) => member.is_agent);
    const own = translate(isMember ? "tools.member.default" : "tools.member.all");
    return [
      { ...agent, agentId: agent.id, member: own, name: `${agent.name} · ${own}` },
      ...agent.members.filter((/** @type {any} */ member) => member.tool)
        .map((/** @type {any} */ member) => ({ ...member.tool, agentId: agent.id, member: member.name, linked: member.linked, onlySkills: member.only_skills })),
    ];
  });
}

/** Every place that can have Skills of its own. */
export const detectedPlaces = derived([detectedTools, t], ([$detected, $t]) => withMembers($detected, $t));
export const managedPlaces = derived([managedTools, t], ([$managed, $t]) => withMembers($managed, $t));

/**
 * Every place with MCP servers and plugins of its own. Members that have them in common are left to their agent.
 * @param {Tool[]} list @param {(key: string) => string} translate
 */
export function withOwnSettings(list, translate) {
  return list.flatMap((agent) => {
    const own = (agent.members || []).some((/** @type {any} */ member) => member.own_settings);
    return withMembers([own ? agent : { ...agent, members: [] }], translate);
  });
}

export const detectedSettingsPlaces = derived([detectedTools, t], ([$detected, $t]) => withOwnSettings($detected, $t));
export const managedSettingsPlaces = derived([managedTools, t], ([$managed, $t]) => withOwnSettings($managed, $t));

/** The agent an address such as `hermes-agent:coder` belongs to. An agent id stays as it is. @param {string} address */
export function agentOf(address) {
  return String(address || "").split(":")[0];
}

/** The member an address names, or nothing for the agent itself. @param {any[]} list @param {string} address */
export function findMember(list, address) {
  const agent = list.find((tool) => tool.id === agentOf(address));
  return agent?.members?.find((/** @type {any} */ member) => member.address === address && member.address !== agent.id) || null;
}

/** "Hermes Agent · coder", or the name of the agent. @param {any[]} list @param {string} address */
export function placeName(list, address) {
  const agent = list.find((tool) => tool.id === agentOf(address));
  const member = findMember(list, address);
  return member ? `${agent.name} · ${member.name}` : agent?.name || address;
}

/** Makes an agent the current one, and the member too when the address names one. @param {string} address */
export function selectPlace(address) {
  const agent = agentOf(address);
  activeToolId.set(agent);
  if (agent !== address || get(tools).find((tool) => tool.id === agent)?.members?.some((/** @type {any} */ member) => member.address === agent)) {
    chosenMembers.update((chosen) => ({ ...chosen, [agent]: address }));
  }
}

/** What was chosen for each agent, until Modus quits. @type {import("svelte/store").Writable<Record<string, string>>} */
export const chosenMembers = writable({});

/** The address of the member to show, or the agent itself without members. @param {any} agent @param {Record<string, string>} chosen */
export function shownMember(agent, chosen) {
  const members = agent?.members || [];
  const member = members.find((/** @type {any} */ one) => one.address === chosen[agent.id])
    || members.find((/** @type {any} */ one) => one.is_default) || members[0];
  return member?.address || agent?.id || "";
}

export async function loadTools() {
  const previousActiveToolId = get(activeToolId);
  const result = sortToolsByDisplayName(/** @type {Tool[]} */ (await listTools()));
  tools.set(result);
  const previousStillDetected = previousActiveToolId
    && result.some((/** @type {Tool} */ t) => t.id === previousActiveToolId && t.detected);
  const first = result.find((/** @type {Tool} */ t) => t.detected);
  if (!previousStillDetected && first) {
    activeToolId.set(first.id);
  }
  return result;
}

/**
 * Returns the official display name for a given tool ID.
 * @param {string} toolId
 * @param {Tool[]} toolsList - The current list of tools (e.g. $tools)
 * @returns {string}
 */
export function getToolName(toolId, toolsList = []) {
  if (!toolId) return "";
  if (toolId === "generic") return "共享来源";
  const tool = toolsList.find((t) => t.id === toolId);
  return tool ? tool.name : toolId;
}
