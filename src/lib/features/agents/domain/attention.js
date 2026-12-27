// Purpose: Collect the certain problems Home and Agents can send the user to fix.
import { classifyRuleIssues } from "$lib/features/rules/index.js";
import { entryMode, sharedEntries, skillEntries } from "$lib/features/skills/index.js";

const IGNORED_KEY = "modus.home.ignored";

/** @param {any} status */
function toolId(status) {
  return status.tool_id || status.toolId;
}

/** @param {any} skill */
function allEntries(skill) {
  const own = (skill.tool_statuses || skill.toolStatuses || []).flatMap((/** @type {any} */ status) =>
    skillEntries(status).map((/** @type {any} */ entry) => ({ entry, toolId: toolId(status) })));
  return [...sharedEntries(skill).map((/** @type {any} */ entry) => ({ entry, toolId: "" })), ...own];
}

/** @param {any} skill */
function skillProblems(skill) {
  const problems = [];
  const broken = allEntries(skill).filter(({ entry }) => entryMode(entry) === "broken");
  // A link in the shared folder belongs to no single agent, whoever reads it.
  const own = broken.filter(({ entry }) => (entry.pathOrigin || entry.path_origin) !== "generic");
  if (broken.length) {
    problems.push({
      kind: "broken_link",
      key: `broken:${skill.name}`,
      skill: skill.name,
      name: skill.display_name || skill.name,
      path: broken[0].entry.path,
      toolIds: [...new Set(broken.map((item) => item.toolId).filter(Boolean))],
      agentIds: [...new Set(own.map((item) => item.toolId).filter(Boolean))],
    });
  }
  const copies = new Map();
  const paths = new Set();
  for (const { entry, toolId: id } of allEntries(skill)) {
    const hash = entry.contentHash || entry.content_hash;
    if (!hash || !["direct", "link", "local"].includes(entryMode(entry))) continue;
    copies.set(hash, [...(copies.get(hash) || []), id]);
    paths.add(entry.path);
  }
  if (copies.size > 1) {
    problems.push({
      kind: "different_copies",
      key: `different:${skill.name}:${[...copies.keys()].sort().join(",")}`,
      skill: skill.name,
      name: skill.display_name || skill.name,
      path: "",
      count: copies.size,
      paths: [...paths],
      toolIds: [...new Set([...copies.values()].flat().filter(Boolean))],
      // Every agent still works with the copy it has, so it is no problem of any of them.
      agentIds: [],
    });
  }
  return problems;
}

/** @param {any} hook */
function hookKey(hook) {
  return [hook.reason, hook.path, hook.events.join(), hook.matcher, hook.command].join("|");
}

/** @param {any} tool */
function toolProblems(tool) {
  const problems = [];
  // A missing default folder only means the agent has not been opened yet.
  const config = tool.primary_config_health === "unreadable" ? "config_unreadable" : tool.custom_path_missing ? "config_missing" : "";
  if (config) problems.push({ kind: config, key: `config:${tool.tool_id}`, toolIds: [tool.tool_id] });
  for (const file of tool.unreadable_files || []) {
    problems.push({ kind: "unreadable_file", key: `file:${file.path}`, toolIds: [tool.tool_id], path: file.path, view: file.view });
  }
  const hooks = tool.hook_problems || [];
  if (hooks.length) {
    problems.push({ kind: "hooks", key: `hooks:${tool.tool_id}:${hooks.map(hookKey).sort().join("\n")}`, toolIds: [tool.tool_id], hooks });
  }
  return problems;
}

/**
 * Rule targets that need a manual decision stay on the Rules page, where they can be dismissed.
 * @param {{ tools: any[], skills: any[], ruleTargets: any[] }} state
 * @returns {any[]}
 */
export function collectProblems({ tools, skills, ruleTargets }) {
  const { changes, creates } = classifyRuleIssues(ruleTargets);
  const rules = [...changes, ...creates];
  return [
    ...tools.filter((tool) => tool.detected).flatMap(toolProblems),
    ...(rules.length ? [{ kind: "rules", key: "rules", toolIds: rules.map((target) => target.tool_id) }] : []),
    ...skills.flatMap(skillProblems),
  ];
}

/** What is wrong with one agent itself. Its mark on Home and its own page both show exactly these. @param {any[]} problems @param {string} agentId */
export function problemsOf(problems, agentId) {
  return problems.filter((problem) => (problem.agentIds || problem.toolIds).includes(agentId));
}

const GROUPED_KINDS = ["broken_link", "different_copies", "hooks"];

/**
 * Problems of the same kind share one row, placed where the first of them was.
 * @param {any[]} problems
 * @returns {{ kind: string, grouped: boolean, problems: any[] }[]}
 */
export function groupProblems(problems) {
  /** @type {{ kind: string, grouped: boolean, problems: any[] }[]} */
  const groups = [];
  for (const problem of problems) {
    const grouped = GROUPED_KINDS.includes(problem.kind);
    const group = grouped && groups.find((item) => item.kind === problem.kind);
    if (group) group.problems.push(problem);
    else groups.push({ kind: problem.kind, grouped, problems: [problem] });
  }
  return groups;
}

/** @returns {string[]} */
export function ignoredProblems() {
  try {
    const saved = JSON.parse(localStorage.getItem(IGNORED_KEY) || "[]");
    return Array.isArray(saved) ? saved : [];
  } catch {
    return [];
  }
}

/**
 * The key holds what was wrong, such as the content hashes, so a change is reported again.
 * @param {string} key @param {any[]} problems
 */
export function ignoreProblem(key, problems) {
  const current = new Set(problems.map((problem) => problem.key));
  const next = [...new Set([...ignoredProblems().filter((item) => current.has(item)), key])];
  try {
    localStorage.setItem(IGNORED_KEY, JSON.stringify(next));
  } catch {
    /* The reminder comes back next time. */
  }
  return next;
}
