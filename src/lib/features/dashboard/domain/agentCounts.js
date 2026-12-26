// Purpose: What the home page counts for each agent, and the page each number opens.

/** @typedef {{ view: string, label: string, field: string }} Count */

/** @type {Count[]} */
export const MAIN_COUNTS = [
  { view: "rules", label: "dashboard.metrics.rules", field: "rule_count" },
  { view: "skills", label: "dashboard.metrics.skills", field: "skill_count" },
  { view: "mcp", label: "dashboard.metrics.mcp", field: "mcp_count" },
];

/** @type {Count[]} */
export const MORE_COUNTS = [
  { view: "agents", label: "dashboard.metrics.hooks", field: "hook_count" },
  { view: "agents", label: "dashboard.metrics.plugins", field: "plugin_count" },
  { view: "config", label: "dashboard.metrics.configs", field: "config_count" },
];
