// Purpose: Pure rules for the plugin lists of Claude Code and Codex.

export const PLUGIN_AGENTS = ["claude-code", "codex"];

/** Both makers use their own words for the same things. */
const GROUPS = /** @type {Record<string, string>} */ ({
  development: "development", "developer tools": "development", testing: "development", migration: "development",
  productivity: "work", communication: "work", automation: "work", "business & operations": "work",
  database: "data", "data & analytics": "data",
  monitoring: "cloud", deployment: "cloud",
  security: "security",
  design: "creative", creativity: "creative",
  learning: "knowledge", "education & research": "knowledge", "scientific research": "knowledge", math: "knowledge",
});
const ORDER = ["development", "work", "data", "cloud", "security", "creative", "knowledge", "other"];

/** @param {any} plugin */
export function pluginGroup(plugin) {
  return GROUPS[plugin.category.toLowerCase()] || "other";
}

/** The groups that have plugins, in a fixed order. @param {any[]} plugins */
export function pluginGroups(plugins) {
  const present = new Set(plugins.map(pluginGroup));
  return ORDER.filter((group) => present.has(group));
}

/** @param {any[]} plugins @param {string} group @param {string} query */
export function filterPlugins(plugins, group, query) {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return plugins.filter((plugin) => {
    if (group && pluginGroup(plugin) !== group) return false;
    const text = `${plugin.name} ${plugin.title} ${plugin.author} ${plugin.description}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** @param {string} agent @param {any} plugin */
export function pluginRow(agent, plugin) {
  return { agent, plugin, id: plugin.name, name: plugin.title, by: plugin.author || plugin.name, text: plugin.description, category: pluginGroup(plugin) };
}

/** `config` is how a server is set up. Everything else has `files` below `folder`. @typedef {{ name: string, folder: string, files: string[], config: string }} PluginPart */

/** Kinds of content that the plugin has. @param {any} parts @returns {{ kind: string, parts: PluginPart[] }[]} */
export function pluginParts(parts) {
  return ["skills", "commands", "agents", "mcp", "lsp"]
    .map((kind) => ({ kind, parts: parts[kind] }))
    .filter((row) => row.parts.length);
}

const KNOWN_ERRORS = new Set(["offline", "busy", "no_program", "unknown_state", "no_list", "too_slow", "unknown_source", "too_large", "unreadable", "not_text", "not_found"]);

/** @param {unknown} cause */
export function pluginErrorKey(cause) {
  return KNOWN_ERRORS.has(String(cause)) ? `discover.plugin.error.${cause}` : "discover.plugin.error.other";
}
