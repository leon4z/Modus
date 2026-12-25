// Client labels describe the source registered by the adapter. They do not
// depend on installed badges, the current session, or a client's load order.
const qoder = {
  "global-rule": "APP / CLI",
  "qoder-user-rules": "IDE / CLI",
  "mcp-config": "IDE",
  "qoder-cli-mcp": "APP / CLI",
  "ide-settings": "IDE",
  "ordinary-settings": "APP / CLI",
};
const trae = {
  "user-rules": "APP",
  "agents-rule": "APP",
  "legacy-user-rules": "APP",
  "trae-cli-agents": "CLI",
  "trae-cli-override": "CLI",
  skills: "APP",
  "trae-cli-skills": "CLI",
  "mcp-config": "APP",
  "launcher-mcp": "APP",
  "trae-cli-mcp": "CLI",
  "ordinary-settings": "APP",
  "trae-cli-config": "CLI",
};

// Only record client differences. Account, workspace, profile and file-format
// differences within one client keep their existing names and paths.
/** @type {Record<string, Record<string, string>>} */
const clients = {
  "antigravity-2": {
    skills: "APP / IDE / CLI",
    "cli-skills": "CLI",
    "gemini-skills": "CLI",
    "ide-settings": "IDE",
    "cli-settings": "CLI",
  },
  codebuddy: {
    "global-rule": "CLI",
    "user-rules-directory": "IDE / CLI",
    // Listed only when it exists, and then the command line reads nothing else.
    "mcp-config": "IDE",
    "codebuddy-cli-mcp": "CLI",
    "ide-settings": "IDE",
    "ordinary-settings": "CLI",
  },
  cursor: {
    "cursor-user-rules": "APP / CLI",
    "agents-rule": "APP / CLI",
    "grok-user-rules": "CLI",
    "dedicated-skills": "APP / CLI",
    "grok-skills": "CLI",
    "cursor-desktop-mcp": "APP / CLI",
    "grok-tui-mcp": "CLI",
    "ide-settings": "APP",
    "ordinary-config": "CLI",
    "grok-tui-config": "CLI",
  },
  kiro: { "ide-settings": "IDE", "ordinary-config": "CLI" },
  opencode: {
    "legacy-config": "APP / CLI", "json-config": "APP / CLI", "ordinary-config": "APP / CLI",
    "opencode-cli": "CLI", "opencode-tui": "CLI", "opencode-tui-jsonc": "CLI",
  },
  qoder,
  "qoder-cn": { ...qoder, "qoder-user-rules": "IDE" },
  trae,
  "trae-cn": trae,
};

/** @param {string} toolId @param {string} id */
function sourceClients(toolId, id) {
  if (!id || !Object.hasOwn(clients, toolId)) return "";
  if ((toolId === "qoder" || toolId === "qoder-cn") && id.startsWith("qoder-context-")) return "APP / CLI";
  if (toolId === "cursor" && /^(grok|cursor)-(agents?|claude(-local)?)$/.test(id)) return "CLI";
  return Object.hasOwn(clients[toolId], id) ? clients[toolId][id] : "";
}

/** @param {any[]} files */
export function uniqueSourceFiles(files) {
  const paths = new Set();
  return files.filter(file => {
    if (!file.path) return true;
    if (paths.has(file.path)) return false;
    paths.add(file.path);
    return true;
  });
}

/**
 * Group the displayed files before search or collapse. A shared path must not
 * acquire different badges when an alias is hidden or a folder is collapsed.
 * @param {string | null | undefined} toolId
 * @param {Array<{id: string, path?: string | null, exists?: boolean}>} sources
 */
export function clientSourceLabels(toolId, sources) {
  /** @type {Map<string, Set<string>>} */
  const groups = new Map();
  for (const { id, path, exists } of sources) {
    if (!path || exists === false) continue;
    const label = sourceClients(toolId || "", id);
    if (!label) continue;
    const group = groups.get(path) || new Set();
    for (const client of label.split(" / ")) group.add(client);
    groups.set(path, group);
  }
  /** @type {Map<string, string>} */
  const labels = new Map();
  for (const [path, group] of groups) {
    labels.set(path, ["APP", "IDE", "CLI"].filter(client => group.has(client)).join(" / "));
  }
  if (new Set(labels.values()).size < 2) labels.clear();
  return labels;
}

/**
 * Rule files and Skill entries carry paths, while the adapter declares their
 * roots. Prefer an exact file or the closest directory, never a filename guess.
 * @param {any} tool
 * @param {"rule" | "skill"} kind
 * @param {Iterable<string>} paths
 * @returns {Map<string, string>}
 */
export function clientLabelsForPaths(tool, kind, paths) {
  if (!tool || !Object.hasOwn(clients, tool.id)) return new Map();
  const roots = (tool.capabilities || [])
    .filter((/** @type {any} */ cap) => cap.kind === kind && cap.scope !== "project"
      && cap.source_path && cap.source_confidence !== "user_configured")
    .map((/** @type {any} */ cap) => ({
      id: cap.id, root: cap.source_path.replace(/\/+$/, ""),
      directory: ["directory", "skill_directory", "mdc", "instructions_markdown"].includes(cap.format),
    }))
    .sort((/** @type {any} */ a, /** @type {any} */ b) => b.root.length - a.root.length);
  const sources = [];
  for (const path of paths) {
    if (!path) continue;
    const match = roots.find((/** @type {any} */ item) =>
      path === item.root || (item.directory && path.startsWith(item.root + "/")));
    if (match) sources.push({ id: match.id, path });
  }
  return clientSourceLabels(tool.id, sources);
}
