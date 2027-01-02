// Purpose: Pure rules for the plugin lists of all agents that have one.

/** Agents with a list, and their names while Modus has not found them on this Mac. */
export const PLUGIN_AGENTS = /** @type {Record<string, string>} */ ({
  "claude-code": "Claude Code", codex: "Codex", cursor: "Grok Build", "antigravity-2": "Antigravity", "github-copilot": "GitHub Copilot",
  kiro: "Kiro", zcode: "ZCode", "minimax-code": "MiniMax Code",
});
/** Shown while none of the agents above is in use. */
const COMMON = ["claude-code", "codex"];

/** Their app has no command line of its own but uses the plugins it installs. `size` is in MB. */
export const CLI_SETUP = /** @type {Record<string, { size: number, page: string }>} */ ({ kiro: { size: 500, page: "https://kiro.dev/docs/cli/installation/" } });
/** Their app does not use what their command line installs. */
export const CLI_ONLY = new Set(["cursor"]);

/** Their command can keep what a plugin saved. */
export const KEEPS_DATA = new Set(["claude-code", "cursor", "codebuddy", "qoder", "qoder-cn"]);

/** What their commands delete beyond what somebody would expect. @type {Record<string, string>} */
export const REMOVE_CAUTIONS = { openclaw: "discover.plugin.remove_openclaw", "hermes-agent": "discover.plugin.remove_folder", "antigravity-2": "discover.plugin.remove_folder" };

/** @param {{ id: string }[]} managed */
export function pluginAgents(managed) {
  const found = Object.keys(PLUGIN_AGENTS).filter((id) => managed.some((tool) => tool.id === id));
  return found.length ? found : COMMON;
}

/** A plugin of the Claude Code list that goes to another agent. @param {string} id @param {string[]} agents */
export function madeForAnother(id, agents) {
  return id.endsWith("@claude-plugins-official") && agents.some((agent) => agent !== "claude-code");
}

/** The makers use their own words for the same things. */
const GROUPS = /** @type {Record<string, string>} */ ({
  development: "development", "developer tools": "development", testing: "development", migration: "development",
  productivity: "work", communication: "work", automation: "work", "business & operations": "work",
  database: "data", "data & analytics": "data",
  monitoring: "cloud", deployment: "cloud",
  security: "security",
  design: "creative", creativity: "creative",
  "developer-tools": "development", "testing & qa": "development", "backend & apis": "development", "frontend & ui": "development", "ci/cd & automation": "development",
  "planning & design": "creative", "游戏/3d": "creative", finance: "work", legal: "work", marketing: "work",
  "data & storage": "data", databases: "data", "cloud & infrastructure": "cloud", observability: "cloud", cloud: "cloud", "security & compliance": "security",
  research: "knowledge", learning: "knowledge", "education & research": "knowledge", "scientific research": "knowledge", math: "knowledge",
});
const ORDER = ["development", "work", "data", "cloud", "security", "creative", "knowledge", "other"];

/** @param {any} plugin */
export function pluginGroup(plugin) {
  return GROUPS[plugin.category.toLowerCase()] || "other";
}

/** The groups that have plugins, in a fixed order. @param {any[]} plugins */
export function pluginGroups(plugins) {
  // A list without any categories has no groups either.
  const present = new Set(plugins.some((plugin) => plugin.category) ? plugins.map(pluginGroup) : []);
  return ORDER.filter((group) => present.has(group));
}

/** @param {any[]} plugins @param {string} group @param {string} query */
export function filterPlugins(plugins, group, query) {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return plugins.filter((plugin) => {
    if (group && pluginGroup(plugin) !== group) return false;
    const text = `${plugin.name} ${plugin.title} ${plugin.title_zh || ""} ${plugin.author} ${plugin.description} ${plugin.description_zh || ""}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** In the language of the interface when the list has it. @param {any} plugin @param {string} locale */
export function localized(plugin, locale) {
  if (locale !== "zh") return plugin;
  return { ...plugin, title: plugin.title_zh || plugin.title, description: plugin.description_zh || plugin.description };
}

/** @param {string} agent @param {any} plugin @param {string} locale */
export function pluginRow(agent, plugin, locale) {
  const shown = localized(plugin, locale);
  return { agent, plugin: shown, id: plugin.id, name: shown.title, by: plugin.author || plugin.name, text: shown.description, category: pluginGroup(plugin) };
}

/** `config` is how a server is set up. Everything else has `files` below `folder`. @typedef {{ name: string, folder: string, files: string[], config: string }} PluginPart */

/** Kinds of content that the plugin has. @param {any} parts @returns {{ kind: string, parts: PluginPart[] }[]} */
export function pluginParts(parts) {
  return ["skills", "commands", "agents", "mcp", "lsp", "rules"]
    .map((kind) => ({ kind, parts: parts[kind] }))
    .filter((row) => row.parts.length);
}

const KNOWN_ERRORS = new Set(["offline", "busy", "no_program", "unknown_state", "no_list", "too_slow", "unknown_source", "too_large", "unreadable", "not_text", "not_found", "moved", "not_public", "changed", "not_installed", "read_only", "command_changed", "name_taken", "member_gone", "member_settings_linked"]);

/** @param {unknown} cause */
export function pluginErrorKey(cause) {
  return KNOWN_ERRORS.has(String(cause)) ? `discover.plugin.error.${cause}` : "discover.plugin.error.other";
}
