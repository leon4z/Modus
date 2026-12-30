// Purpose: MCP servers chosen by Modus, by what they are for. They come with the app, so the page
// needs no download to show them. The command line reads the same list. `scripts/check-discover-catalog.js` checks that they still answer.

import servers from "./serverCatalog.json" with { type: "json" };

export const SERVER_CATEGORIES = ["code", "browser", "database", "cloud", "teamwork", "search"];

/**
 * What the user can fill in. The value is written between `before` and `after`.
 * @typedef {{ place: "header" | "env", name: string, description: string, secret: boolean, required: boolean, before: string, after: string }} Input
 * One way to run a server.
 * @typedef {{ transport: string, url: string, command: string, args: string[], headers: Record<string, string>, env: Record<string, string>, inputs: Input[] }} Way
 * @typedef {{ id: string, name: string, title: string, repo: string, homepage: string, category: string, zh: string, en: string, login: boolean, ways: Way[] }} CatalogServer
 */

/** `login`: the agent opens a browser to sign in. @type {CatalogServer[]} */
export const SERVERS = /** @type {any} */ (servers);

/** @param {CatalogServer} server @param {string} language */
export function serverRow(server, language) {
  return {
    server, id: server.id, name: server.title, by: server.repo.split("/")[0] || new URL(server.homepage).hostname,
    text: language === "zh" ? server.zh : server.en, category: server.category,
  };
}
