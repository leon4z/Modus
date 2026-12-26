import { describe, expect, it } from "vitest";
import { clientLabelsForPaths, clientSourceLabels, limitedSkillClients, uniqueSourceFiles } from "../domain/clientSources.js";

describe("client differences within a tool module", () => {
  it.each([
    ["antigravity-2", "ide-settings", "IDE", "cli-settings", "CLI"],
    ["codebuddy", "ide-settings", "IDE", "ordinary-settings", "CLI"],
    ["codebuddy", "mcp-config", "IDE", "codebuddy-cli-mcp", "CLI"],
    ["cursor", "cursor-desktop-mcp", "APP / CLI", "grok-tui-mcp", "CLI"],
    ["kiro", "ide-settings", "IDE", "ordinary-config", "CLI"],
    ["opencode", "json-config", "APP / CLI", "opencode-cli", "CLI"],
    ["qoder", "ordinary-settings", "APP / CLI", "ide-settings", "IDE"],
    ["qoder-cn", "qoder-cli-mcp", "APP / CLI", "mcp-config", "IDE"],
    ["trae", "ordinary-settings", "APP", "trae-cli-config", "CLI"],
    ["trae-cn", "skills", "APP", "trae-cli-skills", "CLI"],
  ])("%s annotates distinct sources independently of the installation badges", (tool, first, a, second, b) => {
    const files = [{ id: first, path: "/a/config" }, { id: second, path: "/b/config" }];
    expect([...clientSourceLabels(tool, files).values()]).toEqual([a, b]);
    expect(clientSourceLabels(tool, [files[0]]).size).toBe(0);
    expect(clientSourceLabels(tool, [files[0], { ...files[1], exists: false }]).size).toBe(0);
    const shared = [files[0], { ...files[1], path: files[0].path }];
    expect(clientSourceLabels(tool, shared).size).toBe(0);
    expect(uniqueSourceFiles(shared)).toEqual([files[0]]);
    expect(uniqueSourceFiles(files)).toEqual(files);
  });

  it.each([
    "claude-code", "codex", "deepseek-harness", "github-copilot", "hermes-agent",
    "openclaw", "pi-agent", "workbuddy", "workbuddy-ai", "custom",
  ])("%s does not infer clients from multiple files, accounts or workspaces", tool => {
    expect(clientSourceLabels(tool, [
      { id: "global-rule", path: "/one/APP/SOUL.md" },
      { id: "account-2", path: "/two/CLI/SOUL.md" },
      { id: "ide-settings", path: "/ide/settings.json" },
    ]).size).toBe(0);
  });

  it("matches the closest declared root, preserving path boundaries and overrides", () => {
    const tool = { id: "cursor", capabilities: [
      { id: "cursor-user-rules", kind: "rule", source_path: "/rules", format: "mdc" },
      { id: "grok-user-rules", kind: "rule", source_path: "/rules/native/", format: "directory" },
      { id: "grok-user-rules", kind: "rule", source_path: "/custom", format: "directory", source_confidence: "user_configured" },
    ] };
    const paths = ["/rules/native/a.md", "/rules/native-old/a.md", "/rules-other/a.md", "/custom/test.md"];
    expect([...clientLabelsForPaths(tool, "rule", paths)]).toEqual([
      [paths[0], "CLI"], [paths[1], "APP / CLI"],
    ]);
    expect(clientLabelsForPaths(tool, "skill", paths).size).toBe(0);
  });

  it("names the clients of a Skill directory only when other clients of the agent cannot read it", () => {
    /** @param {string} id @param {Record<string, string>} roots */
    const agent = (id, roots) => ({ id, capabilities: Object.entries(roots).map(([root, source_path]) =>
      ({ id: root, kind: "skill", source_path, format: "skill_directory" })) });
    const antigravity = agent("antigravity-2", { "shared-skills": "/shared", skills: "/all", "cli-skills": "/cli", "gemini-skills": "/gemini" });
    expect(["/shared/a", "/all/a", "/cli/a", "/gemini/a", "/elsewhere/a", ""].map(path => limitedSkillClients(antigravity, path)))
      .toEqual(["", "", "CLI", "CLI", "", ""]);
    const grok = agent("cursor", { "dedicated-skills": "/cursor", "grok-skills": "/grok" });
    expect(["/cursor/a", "/grok/a"].map(path => limitedSkillClients(grok, path))).toEqual(["", "CLI"]);
    const trae = agent("trae", { skills: "/app", "trae-cli-skills": "/cli" });
    expect(["/app/a", "/cli/a"].map(path => limitedSkillClients(trae, path))).toEqual(["APP", "CLI"]);
    expect(limitedSkillClients(agent("trae", { skills: "/app" }), "/app/a")).toBe("");
    expect(limitedSkillClients(agent("codex", { skills: "/codex" }), "/codex/a")).toBe("");
    expect(limitedSkillClients(null, "/codex/a")).toBe("");
  });

  it("does not treat two CLI roots or two desktop MCP sections as different clients", () => {
    expect(clientSourceLabels("antigravity-2", [
      { id: "cli-skills", path: "/cli/skills" }, { id: "gemini-skills", path: "/gemini/skills" },
    ]).size).toBe(0);
    expect(clientSourceLabels("trae-cn", [
      { id: "mcp-config", path: "/mcp.json" }, { id: "launcher-mcp", path: "/mcp.json" },
    ]).size).toBe(0);
  });
});
