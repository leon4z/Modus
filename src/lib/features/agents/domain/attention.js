// Purpose: Collect the certain problems Home and Agents can send the user to fix.
import { classifyRuleIssues } from "$lib/features/rules/index.js";
import { agentOf } from "$lib/features/tools/index.js";

const IGNORED_KEY = "modus.home.ignored";

/**
 * The backend decides what is wrong with an agent, a Skill or a rule file, and the command line shows the same.
 * Rule targets that need a manual decision stay on the Rules page, where they can be dismissed.
 * @param {{ tools: any[], skills: any[], ruleTargets: any[] }} state
 * @returns {any[]}
 */
export function collectProblems({ tools, skills, ruleTargets }) {
  const { changes, creates } = classifyRuleIssues(ruleTargets);
  const rules = [...changes, ...creates];
  return [
    ...tools.flatMap((tool) => tool.problems || []),
    ...(rules.length ? [{ kind: "rules", key: "rules", toolIds: rules.map((target) => target.tool_id) }] : []),
    ...skills.flatMap((skill) => skill.problems || []),
  ];
}

/** What is wrong with one agent itself, or with one of its members. Its mark on Home and its own page both show exactly these. @param {any[]} problems @param {string} agentId */
export function problemsOf(problems, agentId) {
  return problems.filter((problem) => (problem.agentIds || problem.toolIds).some((/** @type {string} */ id) => agentOf(id) === agentId));
}

const GROUPED_KINDS = ["broken_link", "different_copies", "hooks", "plugin_missing"];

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
