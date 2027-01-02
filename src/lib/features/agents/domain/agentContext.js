// Purpose: Arrange what an agent loads for display, without deciding what loads.
import { formatPath } from "$lib/shared/utils/utils.js";

/** Agents whose loading rules the backend knows. */
export const SUPPORTED_AGENT_IDS = [
  "antigravity-2", "claude-code", "codebuddy", "codex", "cursor", "deepseek-harness", "github-copilot", "hermes-agent",
  "kimi-code", "kiro", "minimax-code", "openclaw", "opencode", "pi-agent", "qoder", "qoder-cn", "trae", "trae-cn",
  "workbuddy", "workbuddy-ai", "zcode",
];

/** @param {string | null | undefined} toolId */
export function hasAgentPage(toolId) {
  return SUPPORTED_AGENT_IDS.includes(String(toolId || ""));
}

/**
 * Marks what every member of the agent has, where a member is chosen that has little of its own.
 * @template {{ path: string, origin?: string }} T
 * @param {T[]} items @param {string} root the folder of the member, or nothing when all is its own
 * @param {string} common the folder of the agent, which a member can have as its own folder as well
 */
export function markShared(items, root, common = "") {
  if (!root) return items;
  const shared = ["hooks/", "skills/", "extensions/", "openclaw.json"].map((name) => `${common}/${name}`);
  const isShared = (/** @type {string} */ path) => !path.startsWith(`${root}/`) || Boolean(common) && shared.some((place) => path.startsWith(place));
  return items.map((item) => ({ ...item, everyone: (item.origin || "personal") === "personal" && isShared(item.path) }));
}

// What a project adds comes first, so choosing one shows its effect.
/** @param {any} item */
function projectRank(item) {
  return item.origin === "project" ? 0 : item.origin === "parent" ? 1 : 2;
}

const HOOK_PROBLEMS = ["script_missing", "script_not_executable", "same_hook"];

/** Something the user can fix, unlike a hook that is only switched off. @param {any} hook */
export function isHookProblem(hook) {
  return HOOK_PROBLEMS.includes(hook.reason);
}

/** What deserves a look. Everything else is as the user or the agent decided. @param {any} item */
export function needsCare(item) {
  return isHookProblem(item) || ["broken_link", "truncated"].includes(item.reason);
}

/** `broken` stays in sight, `blocked` is folded away. @param {any[]} items */
export function splitItems(items) {
  const sorted = [...items].sort((a, b) => projectRank(a) - projectRank(b));
  const usable = sorted.filter((item) => item.state !== "blocked");
  const off = sorted.filter((item) => item.state === "blocked");
  return { usable, broken: off.filter(needsCare), blocked: off.filter((item) => !needsCare(item)) };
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

/** Every moment has one label, whatever each agent calls it. */
const HOOK_EVENTS = /** @type {Record<string, string>} */ ({
  sessionstart: "session_start", sessionend: "session_end",
  userpromptsubmit: "prompt", userpromptsubmitted: "prompt",
  pretooluse: "before_tool", pretoolcall: "before_tool", posttooluse: "after_tool", posttoolcall: "after_tool",
  posttoolusefailure: "tool_failed", posttoolbatch: "after_tools",
  stop: "stop", stopfailure: "failed", interrupt: "interrupted", notification: "notification",
  subagentstart: "subagent_start", subagentstop: "subagent_stop", teammateidle: "teammate_idle",
  precompact: "before_compact", postcompact: "after_compact",
  permissionrequest: "permission", permissionresult: "permission_result",
  elicitation: "question", elicitationresult: "answer",
  preinvocation: "before_model", prellmcall: "before_model", postinvocation: "after_model", postllmcall: "after_model",
});

/** @param {string} event @returns {string} the label key, or nothing for an unknown event */
export function hookEvent(event) {
  return HOOK_EVENTS[event.toLowerCase().replace(/[^a-z]/g, "").replace(/^on(?=session)/, "")] || "";
}

/** Problems first, then what runs, then what does not. @param {any[]} hooks */
export function sortHooks(hooks) {
  /** @param {any} hook */
  const rank = (hook) => (isHookProblem(hook) ? 0 : hook.state === "blocked" ? 2 : 1);
  return [...hooks].sort((a, b) => rank(a) - rank(b) || projectRank(a) - projectRank(b));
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

const SHOWN_EVENTS = 3;

/** The app or script, or when it runs if that is unknown. @param {any} t @param {any} hook */
export function hookName(t, hook) {
  return hook.source || hookTitle(t, hook);
}

/** When a hook runs, in words. @param {any} t @param {any} hook @param {number} [most] */
export function hookTitle(t, hook, most = SHOWN_EVENTS) {
  const names = hook.events.map((/** @type {string} */ event) => {
    const key = hookEvent(event);
    return key ? t(`agents.event.${key}`) : event;
  });
  const shown = names.slice(0, most).join(t("home.problem.separator"));
  const events = names.length > most ? t("agents.hooks.more_events", { events: shown, count: names.length }) : shown;
  return hook.matcher ? `${events} · ${hook.matcher}` : events;
}
