// Purpose: Arrange what an agent loads for display, without deciding what loads.

/** Agents whose loading rules have been checked. */
export const SUPPORTED_AGENT_IDS = ["claude-code", "codex"];

/** @param {string | null | undefined} toolId */
export function hasAgentPage(toolId) {
  return SUPPORTED_AGENT_IDS.includes(String(toolId || ""));
}

// What a project adds comes first, so choosing one shows its effect.
/** @param {any} item */
function projectRank(item) {
  return item.origin === "project" ? 0 : item.origin === "parent" ? 1 : 2;
}

/** @param {any[]} items */
export function splitItems(items) {
  const usable = items.filter((item) => item.state !== "blocked");
  return {
    usable: usable.sort((a, b) => projectRank(a) - projectRank(b)),
    blocked: items.filter((item) => item.state === "blocked"),
  };
}

/** @param {any[]} items */
export function totalTokens(items) {
  return items.reduce((sum, item) => sum + (item.tokens || 0), 0);
}

/**
 * One group per source, the largest first.
 * @param {any[]} items
 */
export function groupBySource(items) {
  /** @type {Map<string, any>} */
  const groups = new Map();
  for (const item of items) {
    const key = `${item.origin}:${item.plugin || ""}`;
    /** @type {{ key: string, origin: string, plugin: string, items: any[], tokens: number }} */
    const group = groups.get(key) || { key, origin: item.origin, plugin: item.plugin || "", items: [], tokens: 0 };
    group.items.push(item);
    group.tokens += item.tokens || 0;
    groups.set(key, group);
  }
  for (const group of groups.values()) group.items.sort((/** @type {any} */ a, /** @type {any} */ b) => (b.tokens || 0) - (a.tokens || 0));
  return [...groups.values()].sort((a, b) => projectRank(a) - projectRank(b) || b.tokens - a.tokens);
}

/** The estimate is rough, so it never shows more than two digits. @param {number} count */
export function formatTokens(count) {
  if (count < 1000) return String(count < 10 ? count : Math.round(count / 10) * 10);
  if (count < 10000) return `${(count / 1000).toFixed(1)}k`;
  return `${Math.round(count / 1000)}k`;
}

/** @param {string} path */
export function folderName(path) {
  return path.split("/").filter(Boolean).at(-1) || path;
}

/** The skill's own folder, or the file itself for a command. @param {any} item */
export function skillFolder(item) {
  return item.path.replace(/\/SKILL\.md$/, "");
}

/** @typedef {{ path: string, agents: string[] }} RecordedProject */

/**
 * Recent choices first, then what the current agent has recorded, then the rest.
 * @param {RecordedProject[]} recorded @param {string[]} recent @param {string} agentId
 */
export function groupProjects(recorded, recent, agentId) {
  const rest = recorded.filter((project) => !recent.includes(project.path));
  /** @param {boolean} own */
  const paths = (own) => rest.filter((project) => project.agents.includes(agentId) === own).map((project) => project.path);
  return [
    { key: "recent", paths: recent },
    { key: "agent", paths: paths(true) },
    { key: "other", paths: paths(false) },
  ].filter((group) => group.paths.length);
}
