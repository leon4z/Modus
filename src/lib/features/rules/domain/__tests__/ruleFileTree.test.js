import { describe, expect, it } from "vitest";
import { ruleFileTree, ruleTreeEntry } from "../ruleFileTree.js";

/** @param {string} key */
const translate = key => key;

/** @param {string} id @param {string[]} paths @param {string[]} [roots] */
function tree(id, paths, roots = [], closed = "") {
  const capabilities = roots.map(source_path => ({ kind: "rule", format: "directory", source_path }));
  const files = paths.map(path => ruleTreeEntry({ path, label: "Client · " + path }));
  return ruleFileTree({ id, capabilities }, files, [], "", translate, dir => dir !== closed);
}

describe("rule file navigation", () => {
  it.each([
    ["antigravity-2", "/.gemini/GEMINI.md"],
    ["claude-code", "/.claude/CLAUDE.md"],
    ["codebuddy", "/.codebuddy/CODEBUDDY.md"],
    ["codex", "/.codex/AGENTS.override.md"],
    ["cursor", "/.grok/rules/one.md", "/.grok/rules"],
    ["deepseek-harness", "/.dsh/AGENTS.md"],
    ["github-copilot", "/.copilot/copilot-instructions.md"],
    ["hermes-agent", "/.hermes/SOUL.md"],
    ["kiro", "/.kiro/steering/team.md", "/.kiro/steering"],
    ["openclaw", "/.openclaw/workspace/AGENTS.md", "/.openclaw/workspace"],
    ["opencode", "/.config/opencode/AGENTS.md"],
    ["pi-agent", "/.pi/agent/AGENTS.md"],
    ["qoder", "/.qoder/AGENTS.md"],
    ["qoder-cn", "/.qoder-cn/AGENTS.md"],
    ["trae", "/.trae/user_rules/code.md", "/.trae/user_rules"],
    ["trae-cn", "/.trae-cn/user_rules/code.md", "/.trae-cn/user_rules"],
    ["workbuddy", "/.workbuddy/user-a-personal/SOUL.md"],
    ["workbuddy-ai", "/.workbuddy-ai/user-a-personal/SOUL.md"],
  ])("uses only the filename in %s and retains the original path", (id, path, root) => {
    const rows = tree(id, [path], root ? [root] : []);
    expect(rows.at(-1).rule).toMatchObject({ label: path.split("/").at(-1), path });
    if (root) expect(rows[0]).toMatchObject({ path: root, sourceRoot: true, count: 1 });
    else if (id.startsWith("workbuddy")) expect(rows[0].label).toBe("rules.tool.personal_account");
    else expect(rows).toHaveLength(1);
  });

  it("distinguishes equally named roots and leaves the other tree expanded", () => {
    const roots = ["/home/.cursor/rules", "/home/.grok/rules"];
    const paths = roots.map(root => root + "/team/same.md");
    const rows = tree("cursor", paths, roots, roots[0]);
    expect(rows.filter(r => !r.depth).map(r => r.label)).toEqual([".cursor/rules", ".grok/rules"]);
    expect(rows.map(r => r.rule?.path || r.path)).toEqual([...roots, roots[1] + "/team", paths[1]]);
    expect(rows.at(-2).sourceRoot).toBe(false);
  });

  it("keeps nested Antigravity files distinct, including both GEMINI.md entries", () => {
    const paths = ["/.gemini/GEMINI.md", "/.gemini/config/GEMINI.md", "/.gemini/config/rules/test.md"];
    const rows = tree("antigravity-2", paths, ["/.gemini/config/rules"]);
    expect(rows.map(r => r.rule?.label || r.label)).toEqual([".gemini", "GEMINI.md", "config", "GEMINI.md", "rules", "test.md"]);
    expect(rows.filter(r => r.rule).map(r => r.rule.path)).toEqual(paths);
  });

  it("keeps the agent names of custom OpenClaw workspaces on the group", () => {
    const file = ruleTreeEntry({ path: "/project/AGENTS.md", label: "lead, helper · AGENTS.md" });
    const rows = ruleFileTree({ id: "openclaw" }, [file], [], "", translate, () => true);
    expect(rows[0]).toMatchObject({ label: "lead, helper", path: "/project" });
    expect(rows[1].rule.label).toBe("AGENTS.md");
  });
});
