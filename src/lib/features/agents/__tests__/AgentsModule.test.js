import { readFileSync } from "node:fs";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ listAgentProjects: vi.fn(), getAgentContext: vi.fn(), readAgentItem: vi.fn(), saveAgentItem: vi.fn(), readAgentHook: vi.fn(), removeAgentHook: vi.fn(), trashAgentPlugin: vi.fn() }));
const skillsApi = vi.hoisted(() => ({ listSkillFiles: vi.fn(), readSkillFile: vi.fn() }));
const overviewApi = vi.hoisted(() => ({ getDashboard: vi.fn(), scanProblemSources: vi.fn() }));
const dialog = vi.hoisted(() => ({ open: vi.fn() }));

const configApi = vi.hoisted(() => ({ listConfigFiles: vi.fn(), readConfigFile: vi.fn(), saveConfigFile: vi.fn() }));
const rulesApi = vi.hoisted(() => ({ readRuleContent: vi.fn(), previewRuleChange: vi.fn(), writeRule: vi.fn() }));
const mcpApi = vi.hoisted(() => ({ listMcpConfigSources: vi.fn(), readMcpServerConfigFragment: vi.fn(), saveMcpServerConfigFragment: vi.fn(), removeMcpServer: vi.fn() }));

const discoverApi = vi.hoisted(() => ({ getPluginCommand: vi.fn(), changePlugin: vi.fn() }));
vi.mock("$lib/features/discover/api/discover.js", async (original) => ({ ...(await original()), ...discoverApi }));
vi.mock("$lib/features/agents/api/agents.js", () => api);
vi.mock("$lib/features/agents/api/configFiles.js", () => configApi);
vi.mock("$lib/features/agents/api/overview.js", () => overviewApi);
vi.mock("$lib/features/rules/api/rules.js", async (original) => ({ ...(await original()), ...rulesApi }));
vi.mock("$lib/features/skills/api/skills.js", async (original) => ({ ...(await original()), ...skillsApi }));
vi.mock("$lib/features/mcp/api/mcp.js", async (original) => ({ ...(await original()), ...mcpApi }));
vi.mock("@tauri-apps/plugin-dialog", () => dialog);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import AgentsModule from "$lib/features/agents/components/AgentsModule.svelte";
import { formatTokens, groupBySource, groupProjects, hasAgentPage, keepOverview, openProblem } from "$lib/features/agents/index.js";
import { markShared } from "$lib/features/agents/domain/agentContext.js";
import { agentProject, recentProjects } from "$lib/features/agents/stores/agentProject.js";
import { requestedServer } from "$lib/features/mcp/index.js";
import { requestedRule } from "$lib/features/rules/index.js";
import { requestedSkill } from "$lib/features/skills/index.js";
import { setDiscardPrompt } from "$lib/shared/unsavedChanges.js";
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
    plugins: [{ name: "cloud", path: "/plugins/cloud", enabled: true, apps: 1 }, { name: "old", path: "/plugins/old", enabled: false, apps: 0 }],
    hooks: [],
    unknown: [{ section: "skills", reason: "account_skills", count: 15 }],
    skillListFull: false,
    ...more,
  };
}

describe("AgentsModule", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    locale.set("en");
    tools.set(["claude-code", "codex", "my-tool"].map((id) => ({ id, name: { "claude-code": "Claude Code", codex: "Codex" }[id] || "My Tool", detected: true })));
    managedToolIds.set(["claude-code", "codex", "my-tool"]);
    activeToolId.set("claude-code");
    activeView.set("agents");
    localStorage.clear();
    keepOverview(null);
    overviewApi.getDashboard.mockResolvedValue({ tools: [] });
    overviewApi.scanProblemSources.mockResolvedValue({ skills: [], ruleTargets: [] });
    recentProjects.set([]);
    agentProject.set(null);
    requestedSkill.set(null);
    requestedRule.set(null);
    requestedServer.set(null);
    rulesApi.readRuleContent.mockResolvedValue({ content: "# Rules" });
    configApi.listConfigFiles.mockResolvedValue([]);
    api.listAgentProjects.mockResolvedValue(["/work/app"]);
    api.getAgentContext.mockResolvedValue(context());
  });
  afterEach(cleanup);

  it("starts without a project", async () => {
    render(AgentsModule);

    expect(await screen.findByText(/2 available · about 400 tokens · 1 from plugins · built-in not included/)).toBeInTheDocument();
    expect(api.getAgentContext).toHaveBeenCalledWith("claude-code", null);
    expect(screen.getByText("Skills in your claude.ai account")).toBeInTheDocument();
  });

  it("shows one member, and edits what its members share in the name of the agent", async () => {
    const member = (/** @type {string} */ address, /** @type {any} */ more) => ({ address, name: address.split(":")[1] || "", tool: { id: address }, ...more });
    tools.set([
      { id: "hermes-agent", name: "Hermes Agent", detected: true, members: [
        member("hermes-agent", { is_agent: true, is_default: true, own_settings: true, root: "/home/.hermes" }),
        member("hermes-agent:coder", { own_settings: true, root: "/home/.hermes/profiles/coder" })] },
      { id: "openclaw", name: "OpenClaw", detected: true, members: [
        member("openclaw:main", { is_default: true, root: "/home/.openclaw/workspace" }),
        member("openclaw:helper", { root: "/home/.openclaw/workspace-helper" })] },
    ]);
    managedToolIds.set(["hermes-agent", "openclaw"]);
    activeToolId.set("hermes-agent");
    render(AgentsModule);
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("hermes-agent", null));
    await fireEvent.change(screen.getByLabelText("Choose a member"), { target: { value: "hermes-agent:coder" } });
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("hermes-agent:coder", null));
    expect(configApi.listConfigFiles).toHaveBeenLastCalledWith("hermes-agent:coder");

    api.getAgentContext.mockResolvedValue(context({ skills: [], plugins: [],
      rules: [{ name: "AGENTS.md", path: "/home/.openclaw/workspace/AGENTS.md", origin: "personal", state: "active" }],
      mcp: [{ name: "docs", path: "/home/.openclaw/openclaw.json", origin: "personal", state: "active" }] }));
    await fireEvent.click(screen.getByRole("button", { name: "OpenClaw" }));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("openclaw:main", null));
    expect(configApi.listConfigFiles).toHaveBeenLastCalledWith("openclaw");
    expect(await screen.findAllByText("All members")).toHaveLength(1);
  });

  it("keeps shared items apart for a member that works in the folder of the agent itself", () => {
    const paths = ["AGENTS.md", "hooks/a/HOOK.md", "openclaw.json"].map((name) => ({ path: `/home/.openclaw/${name}` }));
    expect(markShared(paths, "/home/.openclaw", "/home/.openclaw").map((item) => /** @type {any} */ (item).everyone)).toEqual([false, true, true]);
  });

  it("says why each unconfirmed item cannot be settled", async () => {
    const reasons = ["account_skills", "account_plugins", "account_mcp", "account_apps", "managed_settings", "config_unreadable"];
    api.getAgentContext.mockResolvedValue(context({
      plugins: [{ name: "cloud", path: "/plugins/cloud", enabled: null, apps: 0 }],
      unknown: reasons.map((reason) => ({ section: "mcp", reason, count: 1 })),
    }));
    render(AgentsModule);
    const tips = (await screen.findAllByText("Unconfirmed")).map((tag) => tag.parentElement?.querySelector("[role=tooltip]")?.textContent?.trim());
    expect(tips).toHaveLength(reasons.length + 1);
    expect(tips).toContain("Files on this Mac do not show whether this plugin is on. Check in Claude Code.");
    for (const tip of tips) expect(tip).toMatch(/^[A-Z].* .*\.$/);
  });

  it("keeps the chosen project when switching agents and can clear it", async () => {
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: "Choose project" }));
    await fireEvent.click(await screen.findByRole("menuitemradio", { name: /app/ }));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("claude-code", "/work/app"));

    await fireEvent.click(screen.getByRole("button", { name: "Codex" }));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("codex", "/work/app"));

    await fireEvent.click(screen.getByRole("button", { name: "Clear project" }));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("codex", null));
  });

  it("opens the user's own skills where they can change and project skills only for reading", async () => {
    api.getAgentContext.mockResolvedValue(context({ skills: [personal, fromProject] }));
    agentProject.set("/work/app");
    render(AgentsModule);

    await fireEvent.click(await screen.findByRole("button", { name: "Project app 1" }));
    await fireEvent.click(screen.getByRole("button", { name: "Personal 1" }));
    skillsApi.listSkillFiles.mockResolvedValue([]);
    skillsApi.readSkillFile.mockResolvedValue("# Site");
    await fireEvent.click(screen.getByRole("button", { name: /^site/ }));
    const site = await screen.findByRole("dialog", { name: "site" });
    expect(get(requestedSkill)).toBeNull();
    expect(within(site).getByText("Claude Code · Project")).toBeVisible();
    await fireEvent.click(within(site).getByRole("button", { name: /^Close/ }));
    await fireEvent.click(screen.getByRole("button", { name: /^tidy/ }));
    expect(get(activeView)).toBe("agents");
    expect(get(requestedSkill)).toEqual({ path: "/home/.claude/skills/tidy", name: "tidy", tab: "content", action: "" });
  });

  it("explains what is not available and offers the existing add flow", async () => {
    render(AgentsModule);
    await fireEvent.click((await screen.findAllByRole("button", { name: "Not available 1" }))[0]);
    expect(screen.getByText("Shared only")).toBeInTheDocument();
    expect(screen.getByText(/skills\/shared-one$/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(get(requestedSkill)).toMatchObject({ name: "shared-one", tab: "install", action: "add:claude-code" });
  });

  it("starts with the problems of this agent and only those", async () => {
    overviewApi.getDashboard.mockResolvedValue({ tools: [
      { tool_id: "claude-code", detected: true, problems: [{ kind: "hooks", key: "hooks:claude-code", toolIds: ["claude-code"],
        hooks: [{ events: ["Stop"], command: "a", path: "/s.json", reason: "script_missing", missing: "/a.sh" }] }] },
      { tool_id: "codex", detected: true, problems: [{ kind: "config_missing", key: "config:codex", toolIds: ["codex"] }] },
    ] });
    overviewApi.scanProblemSources.mockResolvedValue({ ruleTargets: [], skills: [
      { name: "gone", tool_statuses: [{ tool_id: "claude-code", status: "broken_symlink", path: "/home/.claude/skills/gone" }],
        problems: [{ kind: "broken_link", key: "broken:gone", skill: "gone", name: "gone", path: "/home/.claude/skills/gone", toolIds: ["claude-code"], agentIds: ["claude-code"] }] },
    ] });
    render(AgentsModule);
    expect(await screen.findByRole("heading", { name: "Needs attention 2" })).toBeInTheDocument();
    expect(screen.getByText(/\/a\.sh/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Resolve gone" }));
    expect(get(requestedSkill)).toMatchObject({ name: "gone", tab: "install" });
    expect(get(activeView)).toBe("agents");

    await fireEvent.click(screen.getByRole("button", { name: "Ignore Claude Code" }));
    expect(screen.getByRole("heading", { name: "Needs attention 1" })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Codex" }));
    expect(await screen.findByText("A custom path for Codex does not exist")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Resolve gone" })).not.toBeInTheDocument();
    expect(overviewApi.getDashboard).toHaveBeenCalledTimes(1);
  });

  it("marks a skill with other versions without calling it a problem", async () => {
    overviewApi.scanProblemSources.mockResolvedValue({ ruleTargets: [], skills: [{ name: "tidy", tool_statuses: [
      { tool_id: "claude-code", status: "variant_installed_file", path: "/home/.claude/skills/tidy", content_hash: "a" },
      { tool_id: "codex", status: "variant_installed_file", path: "/home/.codex/skills/tidy", content_hash: "b" },
    ], problems: [{ kind: "different_copies", key: "different:tidy:a,b", skill: "tidy", name: "tidy", path: "", count: 2,
      paths: ["/home/.claude/skills/tidy", "/home/.codex/skills/tidy"], toolIds: ["claude-code", "codex"], agentIds: [] }] }] });
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: "Personal 1 · 1 with other versions" }));
    expect(screen.queryByText("Needs attention")).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Compare tidy" }));
    expect(get(requestedSkill)).toMatchObject({ name: "tidy", action: "compare" });
  });

  it("lists what a plugin brings only with the plugin", async () => {
    api.getAgentContext.mockResolvedValue(context({
      plugins: [{ name: "old", path: "/plugins/old", enabled: false, apps: 0 }, { name: "cloud", path: "/plugins/cloud", enabled: true, apps: 1 }],
    }));
    render(AgentsModule);
    expect(await screen.findByText("1 available · all from plugins")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Plugin cloud/ })).not.toBeInTheDocument();
    expect(screen.queryByText("docs")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Plugins 1 available" })).toBeInTheDocument();
    expect(screen.queryByText("old")).not.toBeInTheDocument();
    for (const button of screen.getAllByRole("button", { name: "Not available 1" })) await fireEvent.click(button);
    const row = screen.getByRole("button", { name: "cloud Skills 1 · MCP 1 · Apps 1" });
    expect(row.compareDocumentPosition(screen.getByText("old")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await fireEvent.click(row);
    expect(screen.getAllByText("workers")).toHaveLength(1);
    expect(screen.getByText("docs")).toBeInTheDocument();
    expect(screen.getByText("CLAUDE.md")).toBeInTheDocument();
  });

  it("keeps content of a plugin the list does not know, and marks plugins with broken hooks", async () => {
    const hook = { path: "/plugins/cloud/hooks.json", origin: "plugin", plugin: "cloud", events: ["Stop"], command: "", state: "blocked", reason: "script_missing", missing: "/work/x.sh" };
    api.getAgentContext.mockResolvedValue(context({ skills: [{ ...plugin, plugin: "elsewhere" }], hooks: [hook] }));
    render(AgentsModule);
    expect(await screen.findByRole("button", { name: "Plugin elsewhere 1" })).toBeInTheDocument();
    expect(screen.getAllByText(/problems 1/)).toHaveLength(2);
    expect(screen.getByRole("button", { name: /^cloud/ })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Script missing")).toHaveClass("warning");
  });

  it("leads to a plugin whose source folder is gone and says how to fix it", async () => {
    const lost = { id: "kit@mine", name: "kit", path: "/cache/kit", enabled: true, apps: 0, missing: "/work/kit" };
    api.getAgentContext.mockResolvedValue(context({ plugins: [{ name: "cloud", path: "/plugins/cloud", enabled: true, apps: 1 }, lost] }));
    overviewApi.getDashboard.mockResolvedValue({ tools: [{ tool_id: "claude-code", detected: true, problems: [
      { kind: "plugin_missing", key: "plugin:claude-code:kit:/cache/kit", name: "kit", path: "/work/kit", toolIds: ["claude-code"] }] }] });
    const { container } = render(AgentsModule);
    expect(await screen.findByRole("heading", { name: "Plugins 1 available" })).toBeInTheDocument();
    expect(screen.getByText(/^The plugin cannot load because \/work\/kit is gone/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Uninstall the kit plugin" })).toBeInTheDocument();
    expect(await screen.findByText("Plugins without their source folder: 1")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Review kit" }));
    expect(container.querySelector("[data-spotlight]")).toHaveAttribute("data-locate", "plugin-missing");
    await fireEvent.click(screen.getByRole("button", { name: "Ignore kit" }));
    expect(screen.queryByText("Plugins without their source folder: 1")).not.toBeInTheDocument();
  });

  it("puts broken hooks first, folds away what is off and says when the rest run", async () => {
    const hook = { id: "a1", path: "/home/.claude/settings.json", origin: "personal", state: "active" };
    api.getAgentContext.mockResolvedValue(context({ hooks: [
      { ...hook, events: ["SessionStart", "Stop"], source: "notify.sh", command: "/work/notify.sh" },
      { ...hook, events: ["CustomEvent"], command: "waiting", state: "blocked", reason: "turned_off" },
      { ...hook, events: ["preToolUse"], matcher: "Bash", command: "check.sh", state: "blocked", reason: "script_missing", missing: "/work/check.sh" },
      { ...hook, events: ["Stop"], command: "extra", origin: "plugin", plugin: "cloud", reason: "asks_first" },
    ] }));
    render(AgentsModule);
    expect(await screen.findByText("2 available · 1 from plugins · problems 1")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: /^cloud/ }));
    expect(screen.queryByText("CustomEvent")).toBeNull();
    const folded = screen.getAllByRole("button", { name: "Not available 1" });
    for (const button of folded) await fireEvent.click(button);
    expect(screen.queryByText("/work/notify.sh")).toBeNull();
    const titles = ["Before a tool · Bash", "notify.sh", "CustomEvent", "Reply finished"].map((text) => screen.getByText(text));
    for (let index = 1; index < titles.length; index += 1) {
      expect(titles[index - 1].compareDocumentPosition(titles[index]) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    }
    expect(screen.getByText("Session start, Reply finished")).toBeInTheDocument();
    expect(screen.getByText("Script missing")).toHaveClass("warning");
    // The hook, and the plugin that is off.
    expect(screen.getAllByText("Off")).toHaveLength(2);
    expect(screen.getByText("Asks first")).not.toHaveClass("warning");
    expect(screen.getByText("Skills 1 · MCP 1 · Hooks 1 · Apps 1")).toBeInTheDocument();
  });

  it("leaves out what an agent does not have", async () => {
    api.getAgentContext.mockResolvedValue(context({ hooks: null, plugins: null }));
    render(AgentsModule);
    expect(await screen.findByRole("heading", { name: /^Skills/ })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: /^Hooks/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: /^Plugins/ })).not.toBeInTheDocument();
  });

  it("reads the user's own rules in place and returns to the same agent", async () => {
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^CLAUDE.md/ }));
    expect(within(await screen.findByRole("dialog", { name: "CLAUDE.md" })).getByText("Claude Code")).toBeInTheDocument();
    await waitFor(() => expect(rulesApi.readRuleContent).toHaveBeenCalledWith("/home/.claude/CLAUDE.md"));
    expect(get(activeView)).toBe("agents");
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(api.getAgentContext).toHaveBeenCalledTimes(1);
  });

  it("leads to the Rules page from the menu, and opens that file", async () => {
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^CLAUDE.md/ }));
    await fireEvent.click(within(await screen.findByRole("dialog", { name: "CLAUDE.md" })).getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Open in Rules" }));
    expect(get(activeView)).toBe("rules");
    expect(get(pendingSubTab)).toBe("tool");
    expect(get(requestedRule)).toEqual({ toolId: "claude-code", path: "/home/.claude/CLAUDE.md" });
  });

  it("uninstalls the user's own server after a question and says where the backup is", async () => {
    const path = "/home/.claude.json";
    const source = { id: "user", label: "User", state: "loaded", path, servers: [{ name: "docs" }] };
    api.getAgentContext.mockResolvedValue(context({ mcp: [{ name: "docs", description: "", path, origin: "personal", state: "active" }] }));
    mcpApi.listMcpConfigSources.mockResolvedValue([source]);
    mcpApi.readMcpServerConfigFragment.mockResolvedValue({ content: "{}", editable: true, revision: "r1" });
    mcpApi.removeMcpServer.mockRejectedValueOnce("configuration_changed").mockResolvedValueOnce("/backups/claude.json");
    const { unmount } = render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^docs/ }));
    const uninstall = async () => {
      await fireEvent.click(await screen.findByRole("button", { name: "Uninstall" }));
      await screen.findByText("Uninstall “docs” from Claude Code?");
      await fireEvent.click(screen.getAllByRole("button", { name: "Uninstall" })[1]);
    };
    await uninstall();
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    await uninstall();
    expect(await screen.findByText(/\/backups\/claude\.json/)).toBeInTheDocument();
    expect(mcpApi.removeMcpServer).toHaveBeenLastCalledWith("claude-code", "user", "docs", "r1");
    await waitFor(() => expect(api.getAgentContext.mock.calls.length).toBeGreaterThan(1));
    unmount();
    // Two sections of one file can have the name, and only the MCP page tells them apart.
    mcpApi.listMcpConfigSources.mockResolvedValue([{ ...source, label: "servers" }, { ...source, id: "second", label: "mcpServers" }]);
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^docs/ }));
    await screen.findByRole("button", { name: "Edit" });
    expect(screen.queryByRole("button", { name: "Uninstall" })).toBeNull();
  });

  it("reads an MCP server in place", async () => {
    const path = "/home/.claude.json";
    api.getAgentContext.mockResolvedValue(context({ mcp: [{ name: "docs", description: "", path, origin: "personal", state: "active" }] }));
    mcpApi.listMcpConfigSources.mockResolvedValue([{ id: "user", label: "User", state: "loaded", path, servers: [{ name: "docs" }] }]);
    mcpApi.readMcpServerConfigFragment.mockResolvedValue({ content: "{}" });
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^docs/ }));
    await waitFor(() => expect(mcpApi.readMcpServerConfigFragment).toHaveBeenCalledWith("claude-code", "user", "docs"));
    await fireEvent.click(within(screen.getByRole("dialog", { name: "docs" })).getByRole("button", { name: "More" }));
    await fireEvent.click(screen.getByRole("menuitem", { name: "Open in MCP" }));
    expect(get(activeView)).toBe("mcp");
    expect(get(requestedServer)).toEqual({ toolId: "claude-code", path, name: "docs" });
  });

  /** @param {HTMLElement} dialog @param {string} text */
  async function rewrite(dialog, text) {
    const user = userEvent.setup();
    await user.click(await within(dialog).findByRole("button", { name: "Edit" }));
    await user.click(within(dialog).getByRole("textbox"));
    await user.keyboard("{Control>}a{/Control}");
    await user.paste(text);
  }

  it("edits the user's own rule in place, and keeps the draft when the file changed", async () => {
    rulesApi.readRuleContent.mockResolvedValue({ content: "old", identity: "id-1" });
    rulesApi.previewRuleChange.mockResolvedValue({ identity: "id-1", revision: "rev-1" });
    rulesApi.writeRule.mockRejectedValueOnce("configuration_changed").mockResolvedValueOnce("id-2");
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^CLAUDE.md/ }));
    const dialog = await screen.findByRole("dialog", { name: "CLAUDE.md" });
    await rewrite(dialog, "new");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save changes" }));
    expect(await within(dialog).findByRole("alert")).toBeVisible();
    expect(within(dialog).getByRole("textbox")).toHaveTextContent("new");

    // Cancelling reads the file again, so the next edit starts from what is there.
    rulesApi.readRuleContent.mockResolvedValue({ content: "from elsewhere", identity: "id-1" });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(await within(dialog).findByText("from elsewhere")).toBeVisible();
    await rewrite(dialog, "newer");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save changes" }));
    expect(await within(dialog).findByText("Saved")).toBeVisible();
    expect(rulesApi.writeRule).toHaveBeenLastCalledWith("claude-code", "/home/.claude/CLAUDE.md", "newer", "from elsewhere", "rev-1");
    expect(get(activeView)).toBe("agents");
    await waitFor(() => expect(api.getAgentContext).toHaveBeenCalledTimes(2));
  });

  it("does not offer to edit a rule Modus may not write", async () => {
    rulesApi.readRuleContent.mockResolvedValue({ content: "imported", identity: "id-1" });
    rulesApi.previewRuleChange.mockRejectedValue("not writable");
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^CLAUDE.md/ }));
    const dialog = await screen.findByRole("dialog", { name: "CLAUDE.md" });
    expect(await within(dialog).findByText("imported")).toBeVisible();
    expect(within(dialog).queryByRole("button", { name: "Edit" })).toBeNull();
  });

  it("edits a project's server, and asks before dropping the draft", async () => {
    const server = { name: "site", description: "", path: "/work/app/.mcp.json", origin: "project", state: "active" };
    api.getAgentContext.mockResolvedValue(context({ mcp: [server] }));
    api.readAgentItem.mockResolvedValue({ content: "{}", revision: "r1" });
    api.saveAgentItem.mockResolvedValue({ content: '{ "url": "x" }', revision: "r2" });
    const agree = vi.fn().mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    setDiscardPrompt(agree);
    agentProject.set("/work/app");
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^site/ }));
    const dialog = await screen.findByRole("dialog", { name: "site" });
    await rewrite(dialog, '{ "url": "x" }');
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save changes" }));
    expect(await within(dialog).findByText("Saved")).toBeVisible();
    expect(api.saveAgentItem).toHaveBeenCalledWith("claude-code", "/work/app", "mcp", expect.objectContaining({ name: "site" }), '{ "url": "x" }', "r1");

    await rewrite(dialog, "{ }");
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Close/ }));
    await waitFor(() => expect(agree).toHaveBeenCalledTimes(1));
    expect(within(dialog).getByRole("textbox")).toHaveTextContent("{ }");
    await fireEvent.click(within(dialog).getByRole("button", { name: /^Close/ }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "site" })).toBeNull());
    setDiscardPrompt(null);
  });

  it("keeps what is typed while a save is running", async () => {
    api.getAgentContext.mockResolvedValue(context({ mcp: [{ name: "site", description: "", path: "/work/app/.mcp.json", origin: "project", state: "active" }] }));
    api.readAgentItem.mockResolvedValue({ content: "{}", revision: "r1" });
    /** @type {(value: any) => void} */
    let finish = () => {};
    api.saveAgentItem.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
    agentProject.set("/work/app");
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^site/ }));
    const dialog = await screen.findByRole("dialog", { name: "site" });
    await rewrite(dialog, "first");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save changes" }));
    await userEvent.setup().type(within(dialog).getByRole("textbox"), "!");
    const typed = within(dialog).getByRole("textbox").textContent;
    finish({ content: "first", revision: "r2" });
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Save changes" })).toBeEnabled());
    expect(typed).not.toBe("first");
    expect(within(dialog).getByRole("textbox")).toHaveTextContent(String(typed));

    api.saveAgentItem.mockRejectedValueOnce("item_gone");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save changes" }));
    expect(await within(dialog).findByRole("alert")).toBeVisible();
    expect(api.saveAgentItem).toHaveBeenLastCalledWith("claude-code", "/work/app", "mcp", expect.anything(), typed, "r2");
    api.readAgentItem.mockRejectedValue("item_gone");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(await within(dialog).findByText("This item is no longer in the file")).toBeVisible();
    expect(within(dialog).queryByRole("button", { name: "Edit" })).toBeNull();
  });

  it("reads what a plugin brings, keys included, without offering to change it", async () => {
    skillsApi.listSkillFiles.mockResolvedValue([
      { relative_path: "references", is_dir: true }, { relative_path: "SKILL.md", is_dir: false }, { relative_path: "references/api.md", is_dir: false },
    ]);
    skillsApi.readSkillFile.mockImplementation(async (_folder, path) => `Text of ${path}`);
    api.readAgentItem.mockResolvedValue({ content: '{ "docs": { "env": { "KEY": "value-1" } } }', revision: null });
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^cloud/ }));

    await fireEvent.click(screen.getByRole("button", { name: /^workers/ }));
    const skill = await screen.findByRole("dialog", { name: "workers" });
    expect(await within(skill).findByText("Text of SKILL.md")).toBeVisible();
    expect(within(skill).getByText("Claude Code · Provided by the cloud plugin")).toBeVisible();
    await fireEvent.click(within(skill).getByRole("button", { name: /api\.md/ }));
    expect(await within(skill).findByText("Text of references/api.md")).toBeVisible();
    expect(skillsApi.readSkillFile).toHaveBeenLastCalledWith("/plugins/cloud/skills/workers", "references/api.md");
    expect(within(skill).queryByRole("button", { name: /Edit/ })).toBeNull();
    await fireEvent.click(within(skill).getByRole("button", { name: /^Close/ }));

    await fireEvent.click(screen.getByRole("button", { name: /^docs/ }));
    const server = await screen.findByRole("dialog", { name: "docs" });
    await waitFor(() => expect(server.textContent).toContain("value-1"));
    expect(api.readAgentItem).toHaveBeenCalledWith("claude-code", null, "mcp", expect.objectContaining({ name: "docs", plugin: "cloud" }));
    expect(within(server).queryByRole("button", { name: /Edit/ })).toBeNull();
  });

  it("opens a hook as written", async () => {
    const hook = { path: "/home/.claude/settings.json", origin: "personal", events: ["Stop"], command: "notify --token •••", state: "active" };
    api.getAgentContext.mockResolvedValue(context({ hooks: [hook, { ...hook, id: "b2", state: "blocked", reason: "script_missing", missing: "/work/x.sh" }] }));
    api.readAgentHook.mockResolvedValue('{ "Stop": [{ "command": "notify --token value-1" }] }');
    const { container } = render(AgentsModule);
    await waitFor(() => expect(container.querySelector("[data-locate='hook-problem'] button")).not.toBeNull());
    await fireEvent.click(/** @type {Element} */ (container.querySelector("[data-locate='hook-problem'] button")));
    const opened = await screen.findByRole("dialog");
    await waitFor(() => expect(opened.textContent).toContain("value-1"));
    expect(api.readAgentHook).toHaveBeenCalledWith("claude-code", null, expect.objectContaining({ id: "b2" }));
    expect(within(opened).queryByRole("button", { name: /Edit/ })).toBeNull();
  });

  describe("deleting a hook", () => {
    const hook = { id: "h1", path: "/home/.claude/settings.json", origin: "personal", events: ["Stop", "SessionStart"], source: "notify.sh", command: "notify", state: "active", removable: "entry" };
    const folder = { id: "h2", path: "/home/.hermes/hooks/log/HOOK.yaml", origin: "personal", events: ["agent:start"], source: "log", command: "log", state: "active", removable: "folder" };

    beforeEach(() => {
      api.getAgentContext.mockResolvedValue(context({ hooks: [hook, folder, { ...hook, id: "h3", source: "team.sh", removable: undefined }] }));
      api.readAgentHook.mockResolvedValue("{}");
    });

    /** @param {string} name @param {RegExp} says */
    async function remove(name, says) {
      await fireEvent.click(await screen.findByText("Delete"));
      await screen.findByText(`Delete “${name}” from Claude Code?`);
      expect(screen.getByText(says)).toBeInTheDocument();
      await fireEvent.click(screen.getAllByText("Delete")[1]);
    }

    it("asks first and says where the backup is", async () => {
      api.removeAgentHook.mockRejectedValueOnce("mcp_not_preserved").mockResolvedValueOnce("/backups/settings.json");
      render(AgentsModule);
      await fireEvent.click(await screen.findByText("notify.sh"));
      await remove("notify.sh", /that app may write it again/);
      expect(await screen.findByRole("alert")).toHaveTextContent("Not deleted");
      await remove("notify.sh", /deleted from ~\/settings\.json/);
      expect(await screen.findByText(/\/backups\/settings\.json/)).toBeInTheDocument();
      expect(api.removeAgentHook).toHaveBeenLastCalledWith("claude-code", null, expect.objectContaining({ id: "h1" }));
      await waitFor(() => expect(api.getAgentContext.mock.calls.length).toBeGreaterThan(1));
    });

    it("moves one kept as a folder to the Trash", async () => {
      api.removeAgentHook.mockResolvedValueOnce(null);
      render(AgentsModule);
      await fireEvent.click(await screen.findByText("log"));
      await remove("log", /folder ~\/hooks\/log will be moved to the Trash/);
      expect(await screen.findByText("You can find it in the Trash")).toBeInTheDocument();
    });

    it("is not offered for one that is only for reading", async () => {
      render(AgentsModule);
      await fireEvent.click(await screen.findByText("team.sh"));
      await waitFor(() => expect(api.readAgentHook).toHaveBeenLastCalledWith("claude-code", null, expect.objectContaining({ id: "h3" })));
      expect(screen.queryByText("Delete")).toBeNull();
    });
  });

  it("opens what is not available, except broken links", async () => {
    const off = { description: "", origin: "personal", state: "blocked" };
    api.getAgentContext.mockResolvedValue(context({
      skills: [{ ...off, name: "gone", path: "/home/.claude/skills/gone", reason: "broken_link" }],
      mcp: [{ ...off, name: "notes", path: "/home/.claude.json", reason: "turned_off" }],
    }));
    mcpApi.listMcpConfigSources.mockResolvedValue([]);
    render(AgentsModule);
    // What needs a fix is not folded away.
    expect(await screen.findByText("Broken link")).toHaveClass("warning");
    for (const button of await screen.findAllByRole("button", { name: "Not available 1" })) await fireEvent.click(button);
    expect(screen.queryByRole("button", { name: /^gone/ })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: /^notes/ }));
    expect(await screen.findByRole("dialog", { name: "notes" })).toBeVisible();
    expect(await screen.findByText("This item is no longer in the file")).toBeVisible();
  });

  it("moves a plugin put there by hand to the Trash instead of running a command", async () => {
    api.getAgentContext.mockResolvedValue(context({ plugins: [{ id: null, name: "mine", path: "/work/plugins/mine", enabled: true, apps: 0, own: true }] }));
    api.trashAgentPlugin.mockRejectedValueOnce("item_gone").mockResolvedValueOnce(undefined);
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: "mine" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Delete plugin mine" }));
    expect(await screen.findByText(/^\/work\/plugins\/mine will be moved to the Trash/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByText(/This plugin has changed/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByText("You can find it in the Trash")).toBeInTheDocument();
    expect(api.trashAgentPlugin).toHaveBeenLastCalledWith("claude-code", "/work/plugins/mine");
    expect(discoverApi.getPluginCommand).not.toHaveBeenCalled();
  });

  it("uninstalls a plugin from its row and from anything it brings", async () => {
    api.getAgentContext.mockResolvedValue(context({
      plugins: [{ id: "cloud@market", name: "cloud", path: "/plugins/cloud", enabled: true, apps: 0 }, { id: "bare@market", name: "bare", path: "/plugins/bare", enabled: true, apps: 0 },
        { id: null, name: "bundled", path: "/plugins/bundled", enabled: true, apps: 0 }],
    }));
    discoverApi.getPluginCommand.mockResolvedValue("claude plugin uninstall x");
    discoverApi.changePlugin.mockResolvedValue({ ok: true, output: "", state: "no" });
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: /^cloud/ }));
    await fireEvent.click(screen.getByRole("button", { name: /^workers/ }));
    await fireEvent.click(within(screen.getByRole("dialog", { name: "workers" })).getByRole("button", { name: "Uninstall its plugin" }));
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(discoverApi.getPluginCommand).toHaveBeenLastCalledWith("claude-code", "cloud@market", false);
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("button", { name: /^bundled/ })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: /^bare/ }));
    await fireEvent.click(screen.getByRole("button", { name: "Uninstall the bare plugin" }));
    await screen.findByText("claude plugin uninstall x");
    expect(discoverApi.changePlugin).not.toHaveBeenCalled();
    const reads = api.getAgentContext.mock.calls.length;
    await fireEvent.click(screen.getByRole("button", { name: "Uninstall" }));
    await screen.findByText("Uninstalled “bare”");
    expect(discoverApi.changePlugin).toHaveBeenCalledWith("claude-code", "bare@market", false, "claude plugin uninstall x");
    await waitFor(() => expect(api.getAgentContext.mock.calls.length).toBeGreaterThan(reads));
  });

  it("keeps two plugins with the same name apart", async () => {
    api.getAgentContext.mockResolvedValue(context({
      plugins: [{ name: "kit", path: "/a/kit", enabled: true, apps: 0 }, { name: "kit", path: "/b/kit", enabled: false, apps: 0 }],
      skills: [{ ...plugin, name: "one", plugin: "kit", path: "/a/kit/skills/one/SKILL.md" }, { ...plugin, name: "two", plugin: "kit", path: "/b/kit/skills/two/SKILL.md", state: "blocked", reason: "plugin_off" }],
      mcp: [],
    }));
    render(AgentsModule);
    await fireEvent.click(await screen.findByRole("button", { name: "Not available 1" }));
    const [first, second] = screen.getAllByRole("button", { name: "kit Skills 1" });
    await fireEvent.click(first);
    expect(screen.getByRole("button", { name: /^one/ })).toBeVisible();
    expect(screen.queryByRole("button", { name: /^two/ })).toBeNull();
    await fireEvent.click(second);
    expect(screen.getByRole("button", { name: /^two/ })).toBeVisible();
  });

  it("starts at the section whose number was selected on Home", async () => {
    const scroll = vi.fn();
    HTMLElement.prototype.scrollIntoView = scroll;
    pendingSubTab.set("skills");
    render(AgentsModule);
    await waitFor(() => expect(scroll).toHaveBeenCalledTimes(1));
    expect(scroll.mock.contexts[0]).toHaveAttribute("data-section", "skills");
    expect(get(pendingSubTab)).toBeNull();
  });

  it("points out the hooks and the file a problem on Home is about", async () => {
    const hook = { path: "/home/.claude/settings.json", origin: "personal", events: ["Stop"], command: "notify", state: "active" };
    api.getAgentContext.mockResolvedValue(context({ hooks: [hook, { ...hook, id: "b", command: "gone", state: "blocked", reason: "script_missing", missing: "/x.sh" }] }));
    configApi.listConfigFiles.mockResolvedValue([
      { id: "a", label: "Settings", path: "/home/a.json", format: "json", exists: true },
      { id: "b", label: "Local settings", path: "/home/b.json", format: "json", exists: true },
    ]);
    const lit = () => [...document.querySelectorAll("[data-spotlight]")].map((node) => node.textContent);

    openProblem({ kind: "hooks", toolIds: ["claude-code"] });
    expect(get(pendingSubTab)).toBeNull();
    render(AgentsModule);
    await waitFor(() => expect(lit()).toEqual([expect.stringContaining("gone")]));

    openProblem({ kind: "unreadable_file", view: "config", path: "/home/b.json", toolIds: ["claude-code"] });
    await waitFor(() => expect(lit()).toEqual([expect.stringContaining("b.json")]));
  });

  it("says when a project folder cannot be opened", async () => {
    api.getAgentContext.mockRejectedValue("project_unavailable");
    localStorage.setItem("modus.agents.recentProjects", JSON.stringify(["/gone", "/work/app"]));
    agentProject.set("/gone");
    render(AgentsModule);
    expect(await screen.findByText(/This folder cannot be opened/)).toBeInTheDocument();
    expect(get(recentProjects)).toEqual(["/work/app"]);
  });

  it("saves an opened project as recent, lists it first and finds others by path", async () => {
    api.listAgentProjects.mockResolvedValue(["/Users/me/studio/first", "/Users/me/studio/second", "/work/app"]);
    agentProject.set("/work/app");
    render(AgentsModule);
    await waitFor(() => expect(JSON.parse(localStorage.getItem("modus.agents.recentProjects") || "[]")).toEqual(["/work/app"]));
    await fireEvent.click(screen.getByRole("button", { name: "Project: app" }));
    expect(await screen.findByRole("group", { name: "~/studio" })).toHaveTextContent("first");
    expect(screen.getAllByRole("menuitemradio").map((item) => item.textContent?.trim())).toEqual([
      "No project", expect.stringContaining("app"), expect.stringContaining("first"), expect.stringContaining("second"),
    ]);

    const search = screen.getByRole("textbox", { name: "Search projects" });
    await fireEvent.input(search, { target: { value: "none" } });
    expect(screen.getByText("No matching projects")).toBeInTheDocument();
    await fireEvent.input(search, { target: { value: "sec" } });
    await fireEvent.submit(/** @type {HTMLFormElement} */ (search.closest("form")));
    await waitFor(() => expect(api.getAgentContext).toHaveBeenLastCalledWith("claude-code", "/Users/me/studio/second"));
  });

  const settings = { id: "settings", label: "Settings", path: "/home/.claude/settings.json", format: "json", access: "writable", editable: true, exists: true };

  describe("config files", () => {
    /** @param {string} name */
    const open = async (name) => {
      await fireEvent.click(await screen.findByRole("button", { name: new RegExp(`^${name}`) }));
      return screen.findByRole("dialog", { name });
    };

    beforeEach(() => {
      configApi.listConfigFiles.mockResolvedValue([settings]);
      configApi.readConfigFile.mockResolvedValue({ ...settings, content: '{ "model": "a", "other": "a" }', revision: "r1" });
    });

    it("saves in place, shows why a save is refused and keeps the draft", async () => {
      configApi.saveConfigFile.mockRejectedValueOnce("Invalid JSON: expected value").mockRejectedValueOnce("configuration_changed").mockResolvedValue({ revision: "r2" });
      render(AgentsModule);
      const dialog = await open("settings.json");
      await rewrite(dialog, "{bad");
      const save = () => fireEvent.click(within(dialog).getByRole("button", { name: "Save changes" }));
      await save();
      expect(await within(dialog).findByRole("alert")).toHaveTextContent(/^Invalid JSON: expected value$/);
      await save();
      await waitFor(() => expect(within(dialog).getByRole("alert")).toHaveTextContent(/draft is still here/));
      expect(within(dialog).getByRole("textbox")).toHaveTextContent("{bad");
      await fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
      await waitFor(() => expect(configApi.readConfigFile).toHaveBeenCalledTimes(2));

      await rewrite(dialog, "{}");
      await save();
      expect(await within(dialog).findByText("Saved")).toBeVisible();
      expect(configApi.saveConfigFile).toHaveBeenLastCalledWith("claude-code", "settings", "{}", "r1");
      await waitFor(() => expect(configApi.listConfigFiles).toHaveBeenCalledTimes(2));
      await rewrite(dialog, "[]");
      await save();
      expect(configApi.saveConfigFile).toHaveBeenLastCalledWith("claude-code", "settings", "[]", "r2");
    });

    it("finds text in the open file, and Escape closes the search before the window", async () => {
      const user = userEvent.setup();
      const { component } = render(AgentsModule);
      const dialog = await open("settings.json");
      await within(dialog).findByRole("button", { name: "Search" });
      component.focusModuleSearch();
      await user.type(await within(dialog).findByPlaceholderText("Search current content"), '"a"');
      expect(within(dialog).getByText("1/2")).toBeVisible();
      await waitFor(() => expect(dialog.querySelector(".cm-searchMatch")).not.toBeNull());
      await user.keyboard("{Enter}");
      expect(within(dialog).getByText("2/2")).toBeVisible();
      await user.keyboard("{Escape}");
      expect(within(dialog).queryByPlaceholderText("Search current content")).toBeNull();
      expect(dialog).toBeInTheDocument();
      await user.keyboard("{Escape}");
      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    });

    it("says which files cannot be opened or changed", async () => {
      configApi.listConfigFiles.mockResolvedValue([
        { ...settings, id: "gone", path: "/x/gone.json", exists: false, editable: false },
        { ...settings, id: "locked", path: "/x/locked.json", access: "read_only", editable: false },
        { ...settings, id: "odd", path: "/x/odd.json", access: "unknown", editable: false },
      ]);
      configApi.readConfigFile.mockResolvedValue({ content: "{}", editable: false, revision: "r1" });
      render(AgentsModule);
      const dialog = await open("locked.json");
      await waitFor(() => expect(dialog).toHaveTextContent("{}"));
      expect(within(dialog).queryByRole("button", { name: "Edit" })).toBeNull();
      expect(["Missing", "Read-only", "Unknown support"].map((text) => screen.getByText(text))).toHaveLength(3);
      expect(screen.queryByRole("button", { name: /^gone/ })).toBeNull();
    });

    it("reports a file that cannot be read", async () => {
      configApi.readConfigFile.mockRejectedValue("Permission denied");
      render(AgentsModule);
      const dialog = await open("settings.json");
      expect(await within(dialog).findByText(/Permission denied/)).toBeVisible();
      expect(within(dialog).queryByRole("button", { name: /Edit|Search/ })).toBeNull();
    });

    it.each(["qoder", "qoder-cn"])("lists the file shared by two clients of %s once, next to that of the editor", async (id) => {
      tools.set([{ id, name: id, detected: true, presence_cli_detected: false }]);
      managedToolIds.set([id]);
      activeToolId.set(id);
      const app = { ...settings, id: "ordinary-settings", path: `/home/.${id}/settings.json` };
      configApi.listConfigFiles.mockResolvedValue([app, { ...app, id: "alias" }, { ...app, id: "ide-settings", path: "/home/User/settings.json" }]);
      render(AgentsModule);
      expect(await screen.findAllByText("settings.json")).toHaveLength(2);
      expect(screen.getByText("IDE")).toBeVisible();
      expect(screen.getByText("APP / CLI")).toBeVisible();
    });

    it("explains the order OpenCode combines its files in, and follows a change to them", async () => {
      tools.set([{ id: "opencode", name: "OpenCode", detected: true }]);
      managedToolIds.set(["opencode"]);
      activeToolId.set("opencode");
      const files = ["config.json", "opencode.json"].map((label, index) => ({ ...settings, id: String(index), label, path: `/test/${label}` }));
      configApi.listConfigFiles.mockResolvedValue([...files, { ...settings, id: "opencode-cli", label: "V2 · cli.json", path: "/test/cli.json" }]);
      render(AgentsModule);
      expect(await screen.findByText(/config.json → opencode.json\./)).toBeVisible();
      expect(screen.getByText("V2 · cli.json")).toBeVisible();
    });

    it("lists only config files for an agent the user added", async () => {
      activeToolId.set("my-tool");
      agentProject.set("/work/app");
      render(AgentsModule);
      expect(await screen.findByText(/You added My Tool yourself/)).toBeVisible();
      expect(screen.getByText("settings.json")).toBeVisible();
      expect(screen.queryByRole("heading", { name: /^Skills/ })).toBeNull();
      expect(screen.queryByRole("button", { name: /project/i })).toBeNull();
      expect(api.getAgentContext).not.toHaveBeenCalled();
    });

    it("stays available when the project cannot be opened", async () => {
      agentProject.set("/work/app");
      api.getAgentContext.mockRejectedValue("project_unavailable");
      render(AgentsModule);
      expect(await open("settings.json")).toBeVisible();
      expect(screen.getByText(/without those of the project/)).toBeVisible();
    });

    it("ignores the answer for the agent before", async () => {
      /** @type {(value: any) => void} */
      let finish = () => {};
      configApi.listConfigFiles.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
      render(AgentsModule);
      await fireEvent.click(await screen.findByRole("button", { name: "Codex" }));
      await screen.findByText("settings.json");
      finish([{ ...settings, path: "/x/late.json" }]);
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(screen.queryByText("late.json")).toBeNull();
    });

    it("opens the file a problem is about", async () => {
      overviewApi.getDashboard.mockResolvedValue({ tools: [{ tool_id: "claude-code", detected: true, problems: [{ kind: "unreadable_file", key: "file", toolIds: ["claude-code"], path: settings.path, view: "config" }] }] });
      render(AgentsModule);
      const row = (await screen.findByText(/cannot be read/)).closest("li, .row, div");
      await fireEvent.click(within(/** @type {HTMLElement} */ (row?.parentElement)).getAllByRole("button")[0]);
      expect(await screen.findByRole("dialog", { name: "settings.json" })).toBeVisible();
    });
  });
});

describe("agent context display", () => {
  it("offers a page for exactly the agents the backend knows", () => {
    const known = [...readFileSync("src-tauri/src/domains/agents/profiles.rs", "utf8").matchAll(/^\s+"([a-z0-9-]+)" => &/gm)].map(([, id]) => id);
    expect(known).toHaveLength(19);
    expect([...known, "claude-code", "codex"].filter((id) => !hasAgentPage(id))).toEqual([]);
    expect(hasAgentPage("my-tool")).toBe(false);
  });

  it("groups projects by the folder they share and keeps the rest last", () => {
    const home = "/Users/me";
    const recorded = [
      `${home}/Documents/a/voice`, `${home}/Library/Mobile Documents/com~apple~CloudDocs/z`, `${home}/lone/one`,
      `${home}/work/app`, `${home}/work/group/nested`, `${home}/work/used`, "/opt/tool", `${home}/direct`,
    ];
    const groups = groupProjects(recorded, [`${home}/work/used`]);
    expect(groups.map((group) => [group.key, group.options.map(({ name, named, hint }) => [name, named, hint])])).toEqual([
      ["recent", [["used", "", "~/work"]]],
      ["~/work", [["app", "", ""], ["nested", "", "group"]]],
      ["other", [["one", "", "~/lone"], ["voice", "documents", "a"], ["z", "icloud", ""], ["tool", "", "/opt"], ["direct", "", "~"]]],
    ]);
    expect(groupProjects(recorded, [], "work nest").map((group) => group.key)).toEqual(["~/work"]);
    expect(groupProjects(recorded, [], "mobile")).toEqual([]);
    expect(groupProjects(recorded, [], "icloud").flatMap((group) => group.options.map(({ name }) => name))).toEqual(["z"]);
    expect(groupProjects([], [])).toEqual([]);
  });

  it("puts project content first, then the largest source", () => {
    expect(groupBySource([personal, plugin, fromProject]).map((group) => group.origin)).toEqual(["project", "plugin", "personal"]);
  });

  it("rounds rough token counts", () => {
    expect([7, 604, 4096, 12345].map(formatTokens)).toEqual(["7", "600", "4.1k", "12k"]);
  });
});
