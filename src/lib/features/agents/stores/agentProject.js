// Purpose: Remember the chosen project until Modus quits, and recently opened projects across launches.
import { writable } from "svelte/store";

const RECENT_KEY = "modus.agents.recentProjects";
const RECENT_LIMIT = 5;

/** @type {import("svelte/store").Writable<string | null>} */
export const agentProject = writable(null);

/** @returns {string[]} */
function savedProjects() {
  try {
    const saved = JSON.parse(localStorage.getItem(RECENT_KEY) || "[]");
    return Array.isArray(saved) ? saved.filter((path) => typeof path === "string").slice(0, RECENT_LIMIT) : [];
  } catch {
    return [];
  }
}

export const recentProjects = writable(savedProjects());

/** @param {string[]} next */
function save(next) {
  recentProjects.set(next);
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(next));
  } catch {
    /* The list still works until Modus quits. */
  }
}

/** @param {string} path */
export function rememberProject(path) {
  save([path, ...savedProjects().filter((item) => item !== path)].slice(0, RECENT_LIMIT));
}

/** @param {string} path */
export function forgetProject(path) {
  save(savedProjects().filter((item) => item !== path));
}
