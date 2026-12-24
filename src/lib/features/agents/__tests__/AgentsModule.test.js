import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ listAgentProjects: vi.fn(), getAgentContext: vi.fn() }));
const dialog = vi.hoisted(() => ({ open: vi.fn() }));

vi.mock("$lib/features/agents/api/agents.js", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => dialog);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import AgentsModule from "$lib/features/agents/components/AgentsModule.svelte";
import { formatTokens, groupBySource, groupProjects } from "$lib/features/agents/index.js";
import { agentProject, recentProjects } from "$lib/features/agents/stores/agentProject.js";
import { requestedSkill } from "$lib/features/skills/index.js";
import { activeToolId, activeView, managedToolIds, pendingSubTab, tools } from "$lib/features/tools/index.js";
import { locale } from "$lib/shared/i18n/index.js";

const personal = { name: "tidy", description: "Tidy up", path: "/home/.claude/skills/tidy/SKILL.md", origin: "personal", state: "active", tokens: 100 };
const fromProject = { name: "site", description: "Site", path: "/work/app/.claude/skills/site/SKILL.md", origin: "project", state: "active", tokens: 20 };
const plugin = { name: "workers", description: "Workers", path: "/plugins/cloud/skills/workers/SKILL.md", origin: "plugin", plugin: "cloud", state: "active", tokens: 300 };
const shared = { name: "shared-one", description: "", path: "/home/.agents/skills/shared-one/SKILL.md", origin: "shared", state: "blocked", reason: "shared_not_read" };

/** @param {any} [more] */
function context(more = {}) {
  return {
    rules: [{ name: "CLAUDE.md", description: "", path: "/home/.claude/CLAUDE.md", origin: "personal", state: "active", tokens: 1800 }],
    skills: [personal, plugin, shared],
    mcp: [{ name: "docs", description: "", path: "/plugins/cloud/.mcp.json", origin: "plugin", plugin: "cloud", state: "active" }],
    unknown: [{ section: "skills", reason: "account_skills", count: 15 }],
    skillListFull: false,
    ...more,
  };
}

describe("AgentsModule", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    locale.set("en");
    tools.set(["claude-code", "codex", "kiro"].map((id) => ({ id, name: { "claude-code": "Claude Code", codex: "Codex" }[id] || "Kiro", detected: true })));
    managedToolIds.set(["claude-code", "codex", "kiro"]);
    activeToolId.set("claude-code");
    activeView.set("agents");
    localStorage.clear();
    recentProjects.set([]);
    agentProject.set(null);
    requestedSkill.set(null);
    api.listAgentProjects.mockResolvedValue([{ path: "/work/app", agents: ["claude-code"] }]);
    api.getAgentContext.mockResolvedValue(context());
  });
  afterEach(cleanup);

  it("starts without a project and offers only agents with checked rules", async () => {
    render(AgentsModule);

    expect(await screen.findByText(/Likely available: 2 · about 400 tokens/)).toBeInTheDocument();
    expect(api.getAgentContext).toHaveBeenCalledWith("claude-code", null);
    expect(screen.queryByRole("button", { name: "Kiro" })).not.toBeInTheDocument();
    expect(screen.getByText("Skills synced from claude.ai")).toBeInTheDocument();
  });

  it("keeps the chosen project when switching agents and can clear it", async () => {
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: "Project: No project" }));
    await fireEvent.click(await screen.findByRole("menuitemradio", { name: /app/ }));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("claude-code", "/work/app"));

    await fireEvent.click(screen.getByRole("button", { name: "Codex" }));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("codex", "/work/app"));

    await fireEvent.click(screen.getByRole("button", { name: "Clear project" }));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("codex", null));
  });

  it("opens the user's own skills but keeps project skills read-only", async () => {
    api.getAgentContext.mockResolvedValue(context({ skills: [personal, fromProject] }));
    agentProject.set("/work/app");
    render(AgentsModule);

    await fireEvent.click(await screen.findByRole("button", { name: "From app (1)" }));
    await fireEvent.click(screen.getByRole("button", { name: "Personal (1)" }));
    expect(screen.queryByRole("button", { name: /^site/ })).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: /^tidy/ }));
    expect(get(activeView)).toBe("skills");
    expect(get(requestedSkill)).toEqual({ path: "/home/.claude/skills/tidy", name: "tidy", tab: "content", action: "" });
  });

  it("explains what is not available and offers the existing add flow", async () => {
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: "1 not available" }));
    expect(screen.getByText(/Only in a shared folder that Claude Code does not read/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(get(requestedSkill)).toMatchObject({ name: "shared-one", tab: "install", action: "add:claude-code" });
  });

  it("shows everything one plugin adds", async () => {
    render(AgentsModule);
    await fireEvent.click((await screen.findAllByRole("button", { name: "Plugin" }))[0]);
    expect(screen.getByText("Showing only what the cloud plugin adds")).toBeInTheDocument();
    expect(screen.getByText("workers")).toBeInTheDocument();
    expect(screen.getByText("docs")).toBeInTheDocument();
    expect(screen.queryByText("CLAUDE.md")).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Show all" }));
    expect(screen.getByText("CLAUDE.md")).toBeInTheDocument();
  });

  it("opens the matching page for the user's own rules", async () => {
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^CLAUDE.md/ }));
    expect(get(activeView)).toBe("rules");
    expect(get(pendingSubTab)).toBe("tool");
  });

  it("says when a project folder cannot be opened", async () => {
    api.getAgentContext.mockRejectedValue("project_unavailable");
    localStorage.setItem("modus.agents.recentProjects", JSON.stringify(["/gone", "/work/app"]));
    agentProject.set("/gone");
    render(AgentsModule);
    expect(await screen.findByText(/This folder cannot be opened/)).toBeInTheDocument();
    expect(get(recentProjects)).toEqual(["/work/app"]);
  });

  it("saves an opened project as recent and lists it first", async () => {
    api.listAgentProjects.mockResolvedValue([{ path: "/a/first", agents: ["claude-code"] }, { path: "/work/app", agents: ["codex"] }]);
    agentProject.set("/work/app");
    render(AgentsModule);
    await waitFor(() => expect(JSON.parse(localStorage.getItem("modus.agents.recentProjects") || "[]")).toEqual(["/work/app"]));
    await fireEvent.click(screen.getByRole("button", { name: "Project: app" }));
    expect(await screen.findByRole("group", { name: "Claude Code projects" })).toHaveTextContent("first");
    expect(screen.getAllByRole("menuitemradio").map((item) => item.textContent?.trim())).toEqual([
      "No project", expect.stringContaining("app"), expect.stringContaining("first"),
    ]);
  });
});

describe("agent context display", () => {
  it("orders projects by recent use, then by agent", () => {
    const recorded = [
      { path: "/a", agents: ["codex"] }, { path: "/b", agents: ["claude-code"] }, { path: "/c", agents: ["claude-code", "codex"] },
    ];
    expect(groupProjects(recorded, ["/c", "/picked"], "claude-code")).toEqual([
      { key: "recent", paths: ["/c", "/picked"] }, { key: "agent", paths: ["/b"] }, { key: "other", paths: ["/a"] },
    ]);
    expect(groupProjects([], [], "codex")).toEqual([]);
  });

  it("puts project content first, then the largest source", () => {
    expect(groupBySource([personal, plugin, fromProject]).map((group) => group.origin)).toEqual(["project", "plugin", "personal"]);
  });

  it("rounds rough token counts", () => {
    expect([7, 604, 4096, 12345].map(formatTokens)).toEqual(["7", "600", "4.1k", "12k"]);
  });
});
