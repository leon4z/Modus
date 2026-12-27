// Purpose: What the home page counts for each agent, and where each number leads.
import { hasAgentPage } from "$lib/features/agents/index.js";

/** @typedef {{ view: string, section?: string, label: string, field: string }} Count */

/** @type {Count[]} */
export const MAIN_COUNTS = [
  { view: "rules", section: "rules", label: "dashboard.metrics.rules", field: "rule_count" },
  { view: "skills", section: "skills", label: "dashboard.metrics.skills", field: "skill_count" },
  { view: "mcp", section: "mcp", label: "dashboard.metrics.mcp", field: "mcp_count" },
];

/** @type {Count[]} */
export const MORE_COUNTS = [
  { view: "agents", section: "hooks", label: "dashboard.metrics.hooks", field: "hook_count" },
  { view: "agents", section: "plugins", label: "dashboard.metrics.plugins", field: "plugin_count" },
  { view: "agents", section: "config", label: "dashboard.metrics.configs", field: "config_count" },
];

/**
 * The page that lists exactly what the number counts. Plugins and what cannot be used make the
 * other pages show different numbers. For an agent the user added, only those pages list anything but its
 * configuration files.
 * @param {Count} count @param {string} toolId
 * @returns {[view: string, section?: string]}
 */
export function placeOf(count, toolId) {
  return count.section && (count.section === "config" || hasAgentPage(toolId)) ? ["agents", count.section] : [count.view];
}
