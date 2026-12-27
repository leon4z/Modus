import { describe, expect, it } from "vitest";
import { collectProblems, problemsOf } from "$lib/features/agents/index.js";

/** @param {any[]} problems */
const kinds = (problems) => problems.map((problem) => problem.kind);

describe("home problems", () => {
  it("reports broken links with every affected agent", () => {
    const skills = [{
      name: "old",
      tool_statuses: ["codex", "claude-code"].map((tool_id) => ({ tool_id, status: "broken_symlink", path: `/${tool_id}/old` })),
    }];
    const [problem] = collectProblems({ tools: [], skills, ruleTargets: [] });
    expect(problem).toMatchObject({ kind: "broken_link", skill: "old", path: "/codex/old", toolIds: ["codex", "claude-code"] });
  });

  it("counts a broken link for its owner only, and not one in the shared folder", () => {
    const shared = { path: "/shared/old", status: "broken_symlink", path_origin: "generic" };
    const skills = [{
      name: "old",
      shared_sources: [shared],
      tool_statuses: [
        { tool_id: "codex", sources: [shared, { path: "/codex/old", status: "broken_symlink" }] },
        { tool_id: "kiro", sources: [shared] },
      ],
    }];
    const problems = collectProblems({ tools: [], skills, ruleTargets: [] });
    expect(problems).toHaveLength(1);
    expect(problemsOf(problems, "codex")).toHaveLength(1);
    expect(problemsOf(problems, "kiro")).toEqual([]);
  });

  it("does not report copies with equal content", () => {
    const skills = [{
      name: "same",
      tool_statuses: ["codex", "claude-code"].map((tool_id) => ({ tool_id, status: "variant_installed_file", path: `/${tool_id}/same`, content_hash: "a" })),
    }];
    expect(collectProblems({ tools: [], skills, ruleTargets: [] })).toEqual([]);
  });

  it("groups rule targets and leaves unwritable ones to the Rules page", () => {
    const target = { classification: "drifted", reason: "drifted", can_write: true };
    const ruleTargets = [
      { ...target, tool_id: "codex" },
      { ...target, tool_id: "kiro", classification: "requires_sync", reason: "file_missing" },
      { ...target, tool_id: "cursor", can_write: false },
      { ...target, tool_id: "claude-code", classification: "in_sync" },
    ];
    const problems = collectProblems({ tools: [], skills: [], ruleTargets });
    expect(kinds(problems)).toEqual(["rules"]);
    expect(problems[0].toolIds).toEqual(["codex", "kiro"]);
  });

  it("mentions a missing path only when the user chose it", () => {
    const tool = { detected: true, primary_config_health: "missing" };
    const tools = [{ ...tool, tool_id: "qoder", custom_path_missing: false }, { ...tool, tool_id: "codex", custom_path_missing: true }];
    expect(collectProblems({ tools, skills: [], ruleTargets: [] })).toEqual([{ kind: "config_missing", key: "config:codex", toolIds: ["codex"] }]);
  });

  it("reports unreadable files of detected agents only", () => {
    const file = { path: "/x/config.toml", view: "config" };
    const tools = [
      { tool_id: "codex", detected: true, primary_config_health: "ok", unreadable_files: [file] },
      { tool_id: "kiro", detected: false, primary_config_health: "missing", unreadable_files: [file] },
    ];
    expect(collectProblems({ tools, skills: [], ruleTargets: [] })).toEqual([
      { kind: "unreadable_file", key: "file:/x/config.toml", toolIds: ["codex"], ...file },
    ]);
  });
});
