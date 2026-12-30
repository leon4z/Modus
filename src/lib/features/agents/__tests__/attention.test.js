import { describe, expect, it } from "vitest";
import { collectProblems, problemsOf } from "$lib/features/agents/index.js";

describe("home problems", () => {
  it("lists what the backend found, agents first", () => {
    const tools = [{ tool_id: "codex", problems: [{ kind: "config_missing", key: "config:codex", toolIds: ["codex"] }] }, { tool_id: "kiro" }];
    const skills = [{ name: "old", problems: [{ kind: "broken_link", key: "broken:old", toolIds: ["codex", "kiro"], agentIds: ["codex"] }] }, { name: "fine" }];
    const problems = collectProblems({ tools, skills, ruleTargets: [{ tool_id: "kiro", issue: "change" }] });
    expect(problems.map((problem) => problem.kind)).toEqual(["config_missing", "rules", "broken_link"]);
    expect(problemsOf(problems, "codex")).toHaveLength(2);
    // A link in the shared folder belongs to no agent that only reads it.
    expect(problemsOf(problems, "kiro").map((problem) => problem.kind)).toEqual(["rules"]);
  });

  it("groups rule targets and leaves those Modus cannot write to the Rules page", () => {
    const ruleTargets = [
      { tool_id: "codex", issue: "change" },
      { tool_id: "kiro", issue: "create" },
      { tool_id: "cursor", issue: "exception" },
      { tool_id: "claude-code" },
    ];
    const problems = collectProblems({ tools: [], skills: [], ruleTargets });
    expect(problems).toEqual([{ kind: "rules", key: "rules", toolIds: ["codex", "kiro"] }]);
  });
});
