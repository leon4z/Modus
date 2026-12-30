import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const apiMocks = vi.hoisted(() => ({
  getDashboard: vi.fn(),
}));
const toolApiMocks = vi.hoisted(() => ({
  listTools: vi.fn(),
}));

const rulesApiMocks = vi.hoisted(() => ({ getManagedRulesState: vi.fn() }));
const skillsApiMocks = vi.hoisted(() => ({ scanSkillInventory: vi.fn() }));

vi.mock("$lib/features/rules/api/rules.js", async (original) => ({ ...(await original()), ...rulesApiMocks }));
vi.mock("$lib/features/skills/api/skills.js", async (original) => ({ ...(await original()), ...skillsApiMocks }));
vi.mock("$lib/features/agents/api/overview.js", async (original) => ({ ...(await original()), ...apiMocks }));
vi.mock("$lib/features/tools/api/tools.js", () => toolApiMocks);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import Dashboard from "$lib/features/dashboard/components/Dashboard.svelte";
import { activeToolId, activeView, managedToolIds, pendingSubTab, tools } from "$lib/features/tools/index.js";
import { invalidateSkillInventory, requestedSkill } from "$lib/features/skills/index.js";
import { keepOverview, lastOverview } from "$lib/features/agents/index.js";
import { activeSettingsTab, changeHomeView, focusedSettingsToolId } from "$lib/features/settings/index.js";
import {
  modulePerformanceSummaries,
  setModulePerformanceDiagnosticsEnabledState,
} from "$lib/shared/diagnostics/modulePerformance.js";
import { locale } from "$lib/shared/i18n/index.js";

/** @param {string} first @param {string} second @param {string} [name] */
function differentSkill(first, second, name = "tidy") {
  return {
    name,
    tool_statuses: [
      { tool_id: "codex", status: "variant_installed_file", path: "/codex/tidy", content_hash: first },
      { tool_id: "claude-code", status: "variant_installed_file", path: "/claude/tidy", content_hash: second },
    ],
    problems: first === second ? [] : [{ kind: "different_copies", key: `different:${name}:${first},${second}`, skill: name, name, path: "", count: 2,
      paths: ["/codex/tidy", "/claude/tidy"], toolIds: ["codex", "claude-code"], agentIds: [] }],
  };
}

/** @param {string[]} toolIds */
function dashboardData(toolIds) {
  return {
    tools: toolIds.map((toolId) => ({
      tool_id: toolId,
      tool_name: toolId === "openclaw" ? "OpenClaw" : toolId === "claude-code" ? "Claude Code" : toolId === "my-tool" ? "My Tool" : "Codex",
      detected: true,
      rule_count: 1,
      skill_count: 2,
      mcp_count: 3,
      config_count: 1,
    })),
    detected_count: toolIds.length,
    total_rules: toolIds.length,
    total_skills: 0,
    total_configs: toolIds.length,
    total_mcp: 0,
  };
}

describe("Dashboard", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    locale.set("en");
    localStorage.clear();
    changeHomeView("cards");
    keepOverview(null);
    requestedSkill.set(null);
    invalidateSkillInventory();
    rulesApiMocks.getManagedRulesState.mockResolvedValue({ targets: [] });
    skillsApiMocks.scanSkillInventory.mockResolvedValue({ skills: [] });
    managedToolIds.set([]);
    activeToolId.set(null);
    activeView.set("dashboard");
    activeSettingsTab.set("general");
    focusedSettingsToolId.set(null);
    setModulePerformanceDiagnosticsEnabledState(false);
    tools.set([]);
    toolApiMocks.listTools.mockResolvedValue([
      { id: "codex", name: "Codex", detected: true, primary_config_health: "unreadable" },
    ]);
    apiMocks.getDashboard
      .mockResolvedValueOnce(dashboardData(["codex"]))
      .mockResolvedValueOnce(dashboardData(["codex", "openclaw"]));
  });

  afterEach(() => {
    cleanup();
    managedToolIds.set([]);
    activeToolId.set(null);
    activeSettingsTab.set("general");
    focusedSettingsToolId.set(null);
    tools.set([]);
  });

  it("refreshes dashboard data when managed tools change", async () => {
    render(Dashboard);

    await screen.findByText("Codex");
    expect(apiMocks.getDashboard).toHaveBeenCalledTimes(1);
    expect(screen.queryByLabelText("Module performance diagnostics")).not.toBeInTheDocument();
    expect(get(modulePerformanceSummaries)).toEqual({});

    managedToolIds.set(["codex", "openclaw"]);

    await waitFor(() => expect(apiMocks.getDashboard).toHaveBeenCalledTimes(2));
    await screen.findByText("OpenClaw");
  });

  it("shows managed environment count without aggregate totals", async () => {
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue({
      ...dashboardData(["codex"]),
      total_rules: 93,
      total_skills: 28,
    });

    render(Dashboard);

    expect(await screen.findByRole("heading", { name: "Agents 1" })).toBeInTheDocument();
    expect(screen.queryByText(/93/)).not.toBeInTheDocument();
    expect(screen.queryByText(/28/)).not.toBeInTheDocument();
  });

  it("shows the last contents at once and reads the files only once more", async () => {
    skillsApiMocks.scanSkillInventory.mockResolvedValue({ skills: [differentSkill("a", "b")] });
    managedToolIds.set(["codex"]);
    render(Dashboard);
    await screen.findByText("Skills with different versions: 1");
    expect(apiMocks.getDashboard).toHaveBeenCalledTimes(1);
    expect(skillsApiMocks.scanSkillInventory).toHaveBeenCalledTimes(1);
    cleanup();

    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue({ ...dashboardData(["codex"]), tools: [{ ...dashboardData(["codex"]).tools[0], skill_count: 9 }] });
    render(Dashboard);
    expect(screen.getByRole("button", { name: "Codex: Skills 2" })).toBeInTheDocument();
    expect(screen.getByText("Skills with different versions: 1")).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Codex: Skills 9" })).toBeInTheDocument();
    expect(apiMocks.getDashboard).toHaveBeenCalledTimes(1);
    expect(skillsApiMocks.scanSkillInventory).toHaveBeenCalledTimes(2);
  });

  it("ignores an answer that arrives after leaving the page", async () => {
    /** @type {(value: any) => void} */
    let finish = () => {};
    managedToolIds.set(["codex"]);
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockReturnValueOnce(new Promise((resolve) => { finish = resolve; })).mockResolvedValue(dashboardData(["codex"]));
    render(Dashboard);
    cleanup();
    render(Dashboard);
    await screen.findByRole("button", { name: "Codex: Skills 2" });
    finish({ ...dashboardData(["codex"]), tools: [{ ...dashboardData(["codex"]).tools[0], skill_count: 9 }] });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(lastOverview("codex")?.data.tools[0].skill_count).toBe(2);
  });

  it("does not reuse contents of other agents", async () => {
    managedToolIds.set(["codex"]);
    render(Dashboard);
    await screen.findByText("Codex");
    cleanup();
    managedToolIds.set(["openclaw"]);
    render(Dashboard);
    expect(screen.queryByText("Codex")).not.toBeInTheDocument();
  });

  it("lists agents as cards or as a table, with the problems of each", async () => {
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue({ ...dashboardData(["codex"]), tools: [{ ...dashboardData(["codex"]).tools[0], problems: [{ kind: "config_missing", key: "config:codex", toolIds: ["codex"] }] }] });
    render(Dashboard);
    expect(await screen.findByText("1 to handle")).toBeInTheDocument();
    expect(screen.queryByRole("table")).not.toBeInTheDocument();
    changeHomeView("table");
    const row = (await screen.findByRole("table")).querySelector("tbody tr");
    expect(row).toHaveTextContent("Codex");
    expect(row).toHaveTextContent("1 to handle");
    expect(localStorage.getItem("modus.home.view")).toBe("table");
    await fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(get(activeView)).toBe("settings");
  });

  it("mentions different versions once, without marking the agents that use them", async () => {
    skillsApiMocks.scanSkillInventory.mockResolvedValue({ skills: [differentSkill("a", "b")] });
    render(Dashboard);
    expect(await screen.findByText("Skills with different versions: 1")).toBeInTheDocument();
    expect(screen.queryByText(/to handle/)).not.toBeInTheDocument();
  });

  it("reports hooks that cannot work until they are ignored or change", async () => {
    /** @param {string} missing */
    const broken = (missing) => ({
      ...dashboardData(["codex"]),
      tools: [{ ...dashboardData(["codex"]).tools[0], problems: [{ kind: "hooks", key: `hooks:${missing}`, toolIds: ["codex"], hooks: [
        { events: ["Stop"], command: missing, path: "/hooks.json", origin: "personal", state: "blocked", reason: "script_missing", missing },
      ] }] }],
    });
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue(broken("/a.sh"));
    render(Dashboard);
    expect(await screen.findByText("Agents with hook problems: 1")).toBeInTheDocument();
    expect(screen.getByText(/Codex · .*\/a\.sh/)).toBeInTheDocument();
    expect(screen.getByText("1 to handle")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Review Codex" }));
    expect(get(activeView)).toBe("agents");
    expect(get(activeToolId)).toBe("codex");

    await fireEvent.click(screen.getByRole("button", { name: "Ignore Codex" }));
    expect(screen.queryByText("1 to handle")).not.toBeInTheDocument();
    cleanup();
    keepOverview(null);
    apiMocks.getDashboard.mockResolvedValue(broken("/b.sh"));
    render(Dashboard);
    expect(await screen.findByText("1 to handle")).toBeInTheDocument();
  });

  it("lists agents alphabetically", async () => {
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue(dashboardData(["openclaw", "codex", "claude-code"]));

    render(Dashboard);

    await screen.findByText("Claude Code");
    const names = screen.getAllByText(/Claude Code|Codex|OpenClaw/).map((entry) => entry.textContent);
    expect(names).toEqual(["Claude Code", "Codex", "OpenClaw"]);
  });

  it("keeps rows overview-only when capability remediation exists", async () => {
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue(dashboardData(["codex"]));
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        certified_global_rule_target: "/Users/visual/.codex/AGENTS.md",
        certified_shared_skill_direct_read: true,
        capabilities: [
          {
            id: "user-configured-global-rule-target",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/Users/visual/.codex/CUSTOM.md",
            source_confidence: "user_configured",
            action_evidence: [
              { action: "inject", supported: true, evidence: "user configured" },
            ],
          },
          {
            id: "shared-skills",
            kind: "skill",
            scope: "shared",
            access: "unsupported",
            format: "skill_directory",
            source_path: "/Users/visual/.agents/skills",
            source_confidence: "user_configured",
          },
        ],
      },
    ]);

    render(Dashboard);

    expect(await screen.findByText("Codex")).toBeInTheDocument();
    expect(screen.queryByText("Online")).not.toBeInTheDocument();
    expect(screen.queryByText("Global rule target configured")).not.toBeInTheDocument();
    expect(screen.queryByText("Shared Skills: Symlink")).not.toBeInTheDocument();
    expect(screen.queryByText("Custom")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Settings" })).not.toBeInTheDocument();

    expect(screen.getByRole("button", { name: "Codex: Rules 1" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Codex: Skills 2" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Codex: MCP 3" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Codex: Config 1" })).toBeEnabled();

    await fireEvent.click(screen.getByRole("button", { name: "Codex: Skills 2" }));

    expect([get(activeView), get(pendingSubTab)]).toEqual(["agents", "skills"]);
    expect(get(activeToolId)).toBe("codex");
    await fireEvent.click(screen.getByRole("button", { name: "Codex: Config 1" }));
    expect([get(activeView), get(pendingSubTab)]).toEqual(["agents", "config"]);
  });

  it("opens the pages themselves for an agent the user added, except for its config files", async () => {
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue(dashboardData(["my-tool"]));
    tools.set([{ id: "my-tool", name: "My Tool", detected: true }]);
    managedToolIds.set(["my-tool"]);
    render(Dashboard);
    await fireEvent.click(await screen.findByRole("button", { name: "My Tool: Skills 2" }));
    expect([get(activeView), get(pendingSubTab)]).toEqual(["skills", "tool"]);
    await fireEvent.click(screen.getByRole("button", { name: "My Tool: Config 1" }));
    expect([get(activeView), get(pendingSubTab)]).toEqual(["agents", "config"]);
  });

  it("shows nothing to handle when everything is in order", async () => {
    render(Dashboard);

    await screen.findByText("Codex");
    await waitFor(() => expect(rulesApiMocks.getManagedRulesState).toHaveBeenCalled());
    expect(screen.queryByText("Needs attention")).not.toBeInTheDocument();
  });

  it("routes configuration problems to Settings for the affected agent", async () => {
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue({
      ...dashboardData(["codex", "openclaw"]),
      tools: [{ ...dashboardData(["codex"]).tools[0], problems: [{ kind: "config_unreadable", key: "config:codex", toolIds: ["codex"] }] }, dashboardData(["openclaw"]).tools[0]],
    });

    render(Dashboard);

    expect(await screen.findByText("The configuration folder for Codex cannot be read")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(get(activeView)).toBe("settings");
    expect(get(activeToolId)).toBe("codex");
    expect(get(activeSettingsTab)).toBe("tools");
    expect(get(focusedSettingsToolId)).toBe("codex");
    await waitFor(() => expect(toolApiMocks.listTools).toHaveBeenCalled());
  });

  it("opens the agent page from a row", async () => {
    apiMocks.getDashboard.mockReset();
    apiMocks.getDashboard.mockResolvedValue(dashboardData(["codex", "my-tool"]));

    render(Dashboard);

    await fireEvent.click(await screen.findByRole("button", { name: "Codex" }));
    expect(get(activeView)).toBe("agents");
    expect(get(activeToolId)).toBe("codex");
    await fireEvent.click(screen.getByRole("button", { name: "My Tool" }));
    expect(get(activeToolId)).toBe("my-tool");
  });

  it("opens a different copy for comparison and remembers an ignored one", async () => {
    skillsApiMocks.scanSkillInventory.mockResolvedValue({ skills: [differentSkill("a", "b")] });
    invalidateSkillInventory();
    render(Dashboard);

    expect(await screen.findByText("Skills with different versions: 1")).toBeInTheDocument();
    expect(screen.getByText("tidy · 2 versions · Used by Codex, claude-code")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Compare tidy" }));
    expect(get(activeView)).toBe("dashboard");
    expect(get(requestedSkill)).toMatchObject({ name: "tidy", action: "compare" });

    await fireEvent.click(screen.getByRole("button", { name: "Ignore tidy" }));
    expect(screen.queryByText("Needs attention")).not.toBeInTheDocument();
    cleanup();

    skillsApiMocks.scanSkillInventory.mockResolvedValue({ skills: [differentSkill("a", "c")] });
    invalidateSkillInventory();
    render(Dashboard);
    expect(await screen.findByText("Skills with different versions: 1")).toBeInTheDocument();
  });

  it("folds problems of the same kind into one row", async () => {
    skillsApiMocks.scanSkillInventory.mockResolvedValue({ skills: [differentSkill("a", "b"), differentSkill("a", "b", "other")] });
    invalidateSkillInventory();
    render(Dashboard);

    const row = await screen.findByRole("button", { name: "Skills with different versions: 2" });
    expect(screen.queryByText("other")).not.toBeInTheDocument();
    await fireEvent.click(row);
    expect(screen.getByText("other")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Compare other" }));
    expect(get(requestedSkill)).toMatchObject({ name: "other", action: "compare" });
  });
});
