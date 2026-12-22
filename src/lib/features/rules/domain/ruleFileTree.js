import { isWorkBuddy } from "$lib/features/tools/index.js";

// Folder identity and file actions always use disk paths. Display names may repeat.
/** @param {string} path */
const parent = (path) => path.slice(0, Math.max(0, path.lastIndexOf("/")));
/** @param {string} path */
const name = (path) => path.slice(path.lastIndexOf("/") + 1);

/** @param {any} rule */
export function ruleTreeEntry(rule) {
  return { ...rule, sourceLabel: rule.label, label: name(rule.path || "") || rule.label };
}

/** @param {string} path @param {string} current @param {Function} t @param {string} rootName */
function workBuddyGroup(path, current, t, rootName) {
  const folder = name(path);
  if (folder === rootName) return t("rules.tool.device");
  if (name(parent(path)) !== rootName || !folder.startsWith("user-")) return "";
  const personal = folder.endsWith("-personal");
  if (path === parent(current)) {
    return t(personal ? "rules.tool.current_personal" : "rules.tool.current_enterprise");
  }
  const id = folder.slice(5).replace(/-personal$/, "");
  const short = id.length > 12 ? id.slice(0, 4) + "…" + id.slice(-4) : id;
  return t(personal ? "rules.tool.personal_account" : "rules.tool.enterprise_account", { id: short });
}

/**
 * Keep a single fixed location flat. When several locations contribute files,
 * show the shortest distinct folder names, with the native tree below each root.
 * @param {any} tool
 * @param {any[]} rules
 * @param {Array<{path: string}>} localDirectories
 * @param {string} current
 * @param {Function} t
 * @param {(path: string) => boolean} expanded
 */
export function ruleFileTree(tool, rules, localDirectories, current, t, expanded) {
  const sources = (tool.capabilities || [])
    .filter((/** @type {any} */ cap) => cap.kind === "rule" && ["directory", "instructions_markdown", "mdc"].includes(cap.format))
    .map((/** @type {any} */ cap) => String(cap.source_path || "").replace(/\/+$/, ""))
    .filter(Boolean)
    .sort((/** @type {string} */ a, /** @type {string} */ b) => b.length - a.length);
  const workBuddy = isWorkBuddy(tool.id);
  const rootName = "." + tool.id;
  /** @type {Map<string, any>} */
  const folders = new Map();
  /** @type {Map<string, any[]>} */
  const files = new Map();
  const fixed = new Set();
  /** @param {string} path */
  function folder(path) {
    if (!folders.has(path)) {
      folders.set(path, {
        type: "directory", id: path, path, label: name(path), children: [], count: 0,
        sourceRoot: sources.includes(path),
      });
    }
    return folders.get(path);
  }

  for (const rule of [...rules, ...localDirectories.map(dir => ({ ...dir, format: "directory" }))]) {
    const directory = String(rule.format || "").toLowerCase() === "directory";
    const path = String(rule.path || "").replace(/\/+$/, "");
    const dir = directory ? path : parent(path);
    if (!directory) {
      if (!files.has(dir)) files.set(dir, []);
      files.get(dir)?.push(rule);
    }
    const root = sources.find((/** @type {string} */ p) => dir === p || dir.startsWith(p + "/"));
    if (root) {
      for (let p = dir; p && p.length >= root.length; p = parent(p)) folder(p);
    } else if (directory || rule.group) {
      const levels = Math.max(1, String(rule.group || "").split("/").filter(Boolean).length);
      let p = dir;
      for (let i = 0; i < levels && p; i++, p = parent(p)) folder(p);
    } else {
      fixed.add(dir);
      if (tool.id === "openclaw" && rule.sourceLabel?.endsWith(" · " + name(path))) {
        folder(dir).label = rule.sourceLabel.slice(0, -name(path).length - 3);
      }
    }
  }
  for (const path of fixed) {
    if (path && (workBuddy || fixed.size > 1)) folder(path);
  }

  /** @type {any[]} */
  const roots = [];
  for (const node of folders.values()) {
    const group = workBuddy ? workBuddyGroup(node.path, current, t, rootName) : "";
    if (group) node.label = group;
    const owner = group ? null : folders.get(parent(node.path));
    (owner ? owner.children : roots).push(node);
  }
  // E.g. ~/.cursor/rules and ~/.grok/rules must never merge into a single folder.
  const names = roots.map(node => node.label);
  for (const node of roots) {
    if (names.indexOf(node.label) === names.lastIndexOf(node.label)) continue;
    const parts = node.path.split("/");
    let depth = 2;
    while (depth < parts.length && roots.some(other => other !== node
      && other.path.split("/").slice(-depth).join("/") === parts.slice(-depth).join("/"))) depth++;
    node.label = parts.slice(-depth).join("/");
  }
  /** @param {any} a @param {any} b */
  const byName = (a, b) => a.label.localeCompare(b.label, undefined, { numeric: true }) || a.path.localeCompare(b.path);
  /** @param {any} node */
  function count(node) {
    node.children.sort(byName);
    node.count = (files.get(node.path)?.length || 0)
      + node.children.reduce((/** @type {number} */ total, /** @type {any} */ child) => total + count(child), 0);
    return node.count;
  }
  /** @type {any[]} */
  const rows = [];
  /** @param {any[]} list @param {number} depth */
  function appendFiles(list, depth) {
    const ordered = list.sort((a, b) => {
      if (workBuddy && a.label !== b.label) {
        if (a.label === "SOUL.md") return -1;
        if (b.label === "SOUL.md") return 1;
      }
      return byName(a, b);
    });
    for (const rule of ordered) rows.push({ type: "file", rule, depth });
  }
  /** @param {any} node @param {number} depth */
  function append(node, depth) {
    rows.push({ ...node, depth });
    if (!expanded(node.path)) return;
    appendFiles(files.get(node.path) || [], depth + 1);
    for (const child of node.children) append(child, depth + 1);
  }
  for (const [path, list] of files) {
    if (!folders.has(path)) appendFiles(list, 0);
  }
  /** @param {any} node */
  const rank = node => workBuddy && node.path === parent(current) ? 0 : workBuddy && name(node.path) === rootName ? 1 : 2;
  for (const node of roots.sort((a, b) => rank(a) - rank(b) || byName(a, b))) {
    count(node);
    append(node, 0);
  }
  return rows;
}
