// Purpose: Arrange what an agent loads for display, without deciding what loads.
import { formatPath } from "$lib/shared/utils/utils.js";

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

/** Folders macOS shows under another name, by their path below the home folder. */
const NAMED_FOLDERS = /** @type {const} */ ([
  ["~/Library/Mobile Documents/com~apple~CloudDocs", "icloud"],
  ["~/Documents", "documents"],
  ["~/Desktop", "desktop"],
  ["~/Downloads", "downloads"],
]);

/**
 * Splits a project path into the folder that groups it and what lies between that folder and the project.
 * @param {string} path
 */
function placeOf(path) {
  const parent = formatPath(path).replace(/\/[^/]*$/, "") || "/";
  const named = NAMED_FOLDERS.find(([folder]) => parent === folder || parent.startsWith(`${folder}/`));
  if (named) return { named: named[1], folder: "", between: parent.slice(named[0].length + 1) };
  const [, folder = "", between = ""] = parent.match(/^(~\/[^/]+)(?:\/(.*))?$/) || [];
  return { named: "", folder, between: folder ? between : parent };
}

/** @typedef {{ path: string, name: string, named: string, hint: string }} ProjectOption */

/**
 * Recent choices first, then one group per folder that holds several projects, then the rest.
 * @param {string[]} recorded @param {string[]} recent @param {string} [query]
 * @returns {{ key: string, options: ProjectOption[] }[]}
 */
export function groupProjects(recorded, recent, query = "") {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  // Match what the menu shows, not the hidden folders behind names such as iCloud Drive.
  /** @param {string} path */
  const matches = (path) => {
    const { named, folder, between } = placeOf(path);
    const text = [named, folder, between, folderName(path)].join("/").toLowerCase();
    return words.every((word) => text.includes(word));
  };
  /** @param {string} path @param {boolean} [inFolder] */
  const option = (path, inFolder = false) => {
    const { named, folder, between } = placeOf(path);
    const hint = inFolder ? between : [folder, between].filter(Boolean).join("/");
    return { path, name: folderName(path), named, hint };
  };
  /** @type {Map<string, string[]>} */
  const folders = new Map();
  // Groups come from the whole list, so they stay put while the user types.
  for (const path of recorded.filter((item) => !recent.includes(item))) {
    const { folder } = placeOf(path);
    folders.set(folder, [...(folders.get(folder) || []), path]);
  }
  const groups = [...folders].filter(([folder, paths]) => folder && paths.length > 1).sort((a, b) => b[1].length - a[1].length);
  const grouped = new Set(groups.map(([folder]) => folder));
  const others = [...folders].filter(([folder]) => !grouped.has(folder)).sort((a, b) => Number(!a[0]) - Number(!b[0])).flatMap(([, paths]) => paths);
  return [
    { key: "recent", options: recent.filter(matches).map((path) => option(path)) },
    ...groups.map(([folder, paths]) => ({ key: folder, options: paths.filter(matches).map((path) => option(path, true)) })),
    { key: "other", options: others.filter(matches).map((path) => option(path)) },
  ].filter((group) => group.options.length);
}
