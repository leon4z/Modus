import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const discover = vi.hoisted(() => ({ searchServers: vi.fn(), cancelOpening: vi.fn(), listPlugins: vi.fn(), inspectPlugin: vi.fn(), getPluginCommand: vi.fn(), readPluginFile: vi.fn(), changePlugin: vi.fn() }));
const translate = vi.hoisted(() => vi.fn());
const mcp = vi.hoisted(() => ({ listMcpAddPlaces: vi.fn(), previewMcpServer: vi.fn(), addMcpServer: vi.fn(), isMcpProgramFound: vi.fn() }));

vi.mock("$lib/features/discover/api/discover.js", async (original) => ({ ...(await original()), ...discover }));
vi.mock("$lib/features/mcp/api/mcp.js", async (original) => ({ ...(await original()), ...mcp }));
vi.mock("$lib/features/skills/api/skills.js", async (original) => ({ ...(await original()), scanSkillInventory: async () => ({ skills: [] }), translateMarkdown: translate }));
vi.mock("$lib/features/settings/api/settings.js", async (original) => ({ ...(await original()), getTranslationProviderConfig: async () => ({ enabled: true, mode: "system" }) }));
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import DiscoverModule from "$lib/features/discover/components/DiscoverModule.svelte";
import { filterPlugins, pluginGroups } from "$lib/features/discover/domain/plugins.js";
import { SERVER_CATEGORIES, SERVERS } from "$lib/features/discover/domain/serverCatalog.js";
import { buildServer, serverName } from "$lib/features/discover/domain/servers.js";
import { requestedServer } from "$lib/features/mcp/index.js";
import { activeToolId, activeView, tools } from "$lib/features/tools/index.js";
import { locale } from "$lib/shared/i18n/index.js";

const claude = { tool_id: "claude-code", source_id: "mcp-config", label: "MCP", path: "/home/.claude.json", problem: null, twin: null };
const codex = { ...claude, tool_id: "codex", path: "/home/.codex/config.toml" };
const target = (/** @type {any} */ place) => ({ tool_id: place.tool_id, source_id: place.source_id });

beforeEach(() => {
  vi.resetAllMocks();
  locale.set("en");
  tools.set([{ id: "claude-code", name: "Claude Code", detected: true }, { id: "codex", name: "Codex", detected: true }]);
  activeView.set("discover");
  discover.cancelOpening.mockResolvedValue(null);
  mcp.isMcpProgramFound.mockResolvedValue(true);
  mcp.listMcpAddPlaces.mockResolvedValue([claude, codex, { ...claude, tool_id: "openclaw", path: "/home/x", problem: "exists" }]);
  mcp.previewMcpServer.mockImplementation(async (_server, targets) => targets.map((/** @type {any} */ item) => ({ ...item, path: "/home/file", content: "covered ••••••", creates: false })));
});
afterEach(cleanup);

const click = (/** @type {string | RegExp} */ name) => fireEvent.click(screen.getByRole("button", { name }));

describe("adding an MCP server", () => {
  it("shows the entries before writing, reports each agent and retries only the failed one", async () => {
    mcp.addMcpServer
      .mockResolvedValueOnce([{ ...target(claude), path: claude.path, error: null }, { ...target(codex), path: null, error: "configuration_changed" }])
      .mockResolvedValueOnce([{ ...target(codex), path: codex.path, error: null }]);
    render(DiscoverModule);
    await click("MCP");
    await click("Add GitHub");
    const boxes = await screen.findAllByRole("checkbox");
    expect(boxes[2]).toBeDisabled();
    await fireEvent.click(boxes[0]);
    await fireEvent.click(boxes[1]);
    const key = /** @type {HTMLInputElement} */ (screen.getByLabelText(/^Authorization/));
    expect(key.type).toBe("password");
    await fireEvent.input(key, { target: { value: "Bearer abc" } });
    await click("Next");
    await screen.findAllByText("covered ••••••");
    expect(mcp.addMcpServer).not.toHaveBeenCalled();
    await click("Add");
    await screen.findByText(/Another program just changed/);
    const [server, targets] = mcp.addMcpServer.mock.calls[0];
    expect(server).toMatchObject({ name: "github", transport: "http", headers: { Authorization: "Bearer abc" } });
    expect(targets).toEqual([target(claude), target(codex)]);
    await click("Try again");
    await waitFor(() => expect(screen.queryByText(/Another program/)).toBeNull());
    expect(mcp.addMcpServer.mock.calls[1][1]).toEqual([target(codex)]);
    await click("View on the MCP page");
    expect(get(requestedServer)).toEqual({ toolId: "claude-code", path: claude.path, name: "github" });
    expect([get(activeView), get(activeToolId)]).toEqual(["mcp", "claude-code"]);
  });

  it("goes from reading about a server to adding it", async () => {
    render(DiscoverModule);
    await click("MCP");
    await click("GitHub");
    await click("Add");
    expect(await screen.findByLabelText(/^Authorization/)).toBeInTheDocument();
  });

  it("writes only what the preview showed, under the name that was typed", async () => {
    /** @type {(value: any) => void} */
    let answer = () => {};
    mcp.previewMcpServer.mockImplementation(() => new Promise((resolve) => { answer = resolve; }));
    mcp.addMcpServer.mockResolvedValue([{ ...target(claude), path: claude.path, error: null }]);
    render(DiscoverModule);
    await click("MCP");
    await click("Add DeepWiki");
    const boxes = await screen.findAllByRole("checkbox");
    await fireEvent.input(screen.getByLabelText(/^Name/), { target: { value: "wiki2" } });
    await waitFor(() => expect(mcp.listMcpAddPlaces).toHaveBeenLastCalledWith(expect.objectContaining({ name: "wiki2" })));
    await fireEvent.click(boxes[0]);
    await click("Next");
    expect(boxes[1]).toBeDisabled();
    expect(screen.getByLabelText(/^Name/)).toBeDisabled();
    answer([{ ...target(claude), path: claude.path, content: "covered", creates: false }]);
    await screen.findByText("covered");
    await click("Add");
    await screen.findByRole("button", { name: "View on the MCP page" });
    expect(mcp.addMcpServer).toHaveBeenCalledWith(expect.objectContaining({ name: "wiki2" }), [target(claude)]);
  });

  it("says when the program a server needs is missing", async () => {
    mcp.isMcpProgramFound.mockResolvedValue(false);
    render(DiscoverModule);
    await click("MCP");
    await click("Add Playwright");
    await screen.findByText(/Install Node.js first/);
    expect(mcp.isMcpProgramFound).toHaveBeenCalledWith("npx");
  });

  it("offers no adding for servers that need more setup, and never searches for links", async () => {
    discover.searchServers.mockResolvedValue([{ id: "x/unity-mcp", title: "Unity", description: "", repo: "x/unity-mcp", homepage: "", ways: [] }]);
    render(DiscoverModule);
    await click("MCP");
    const input = screen.getByPlaceholderText("Search MCP servers");
    await fireEvent.input(input, { target: { value: "unity" } });
    await fireEvent.submit(/** @type {HTMLFormElement} */ (input.closest("form")));
    await screen.findByText("Set up by hand");
    expect(screen.queryByRole("button", { name: "Add Unity" })).toBeNull();
    await fireEvent.input(input, { target: { value: "https://github.com/me/private" } });
    await fireEvent.submit(/** @type {HTMLFormElement} */ (input.closest("form")));
    await screen.findByText(/Links cannot be opened/);
    expect(discover.searchServers).toHaveBeenCalledTimes(1);
  });

  it("keeps a tab as it was when coming back", async () => {
    render(DiscoverModule);
    await click("MCP");
    await click("Browser");
    await click("Skills");
    await click("MCP");
    expect(screen.queryByText("Context7")).toBeNull();
    expect(screen.getByText("Playwright")).toBeVisible();
  });
});

describe("server rules", () => {
  it("leaves out optional keys and marks needed ones for later", () => {
    const input = { place: "header", name: "x-api-key", description: "", secret: true, required: false, before: "", after: "" };
    const way = { transport: "http", url: "https://x.dev", command: "", args: [], headers: {}, env: {}, inputs: [input] };
    expect(buildServer("x", way, {}).headers).toEqual({});
    expect(buildServer("x", { ...way, inputs: [{ ...input, required: true, before: "Bearer " }] }, {}).headers).toEqual({ "x-api-key": "Bearer YOUR_X_API_KEY" });
    expect(buildServer("x", { ...way, inputs: [{ ...input, place: "env" }] }, { "x-api-key": " k " }).env).toEqual({ "x-api-key": "k" });
  });

  it("makes names every agent accepts", () => {
    expect(serverName({ id: "io.x/chrome-devtools-mcp", title: "Chrome DevTools MCP" })).toBe("chrome-devtools");
    expect(serverName({ id: "x/天气-mcp-server", title: "天气" })).toBe("server");
    expect(serverName({ id: "x/y", title: "A very long name that goes on and on forever" })).toMatch(/^[a-z0-9-]{1,32}$/);
  });

  it("has a complete catalog", () => {
    expect(new Set(SERVERS.map((server) => server.name)).size).toBe(SERVERS.length);
    for (const server of SERVERS) {
      expect(server.name).toMatch(/^[a-z0-9][a-z0-9-]{0,31}$/);
      expect(SERVER_CATEGORIES).toContain(server.category);
      expect(server.zh && server.en && server.ways.length).toBeTruthy();
      expect(server.repo || server.homepage).toBeTruthy();
      for (const way of server.ways) expect(way.url ? way.url.startsWith("https://") : way.command === "npx").toBe(true);
    }
  });
});

describe("plugins", () => {
  const plugin = { name: "guard", title: "guard", description: "Checks code", category: "security", author: "Anthropic", homepage: "", state: "no" };
  const parts = {
    skills: [{ name: "check", folder: "skills/check", files: ["SKILL.md", "notes.md"], config: "" }], commands: [], agents: [],
    mcp: [{ name: "scanner", folder: "", files: [], config: '{ "url": "https://example.com/mcp" }' }], lsp: [], hooks: true, apps: false };

  beforeEach(() => {
    discover.listPlugins.mockImplementation(async (/** @type {string} */ agent) => ({
      program: true, plugins: agent === "codex" ? [{ ...plugin, name: "figma", title: "Figma", state: "account" }] : [plugin],
    }));
    discover.inspectPlugin.mockResolvedValue(parts);
    discover.getPluginCommand.mockImplementation(async (_agent, name, add) => `claude plugin ${add ? "install" : "uninstall"} ${name}`);
  });

  it("shows the content and the command, then the answer of a command that failed", async () => {
    discover.changePlugin.mockResolvedValueOnce({ ok: false, output: "no space left", state: "no" }).mockResolvedValueOnce({ ok: true, output: "", state: "yes" });
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "Add guard" }));
    await screen.findByText(/Contains hooks/);
    await screen.findByText("claude plugin install guard");
    expect(discover.changePlugin).not.toHaveBeenCalled();
    await click("Add to Claude Code");
    await screen.findByText("no space left");
    await click("Try again");
    await screen.findByText("Added “guard”");
    await click("Done");
    expect(screen.getByRole("button", { name: "Remove guard" })).toBeInTheDocument();
  });

  it("reads and adds in one window, and asks before removing", async () => {
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "guard" }));
    const dialog = screen.getByRole("dialog", { name: "guard" });
    expect(within(dialog).getByText("Checks code")).toBeInTheDocument();
    expect(await within(dialog).findByText("claude plugin install guard")).toBeInTheDocument();
    discover.changePlugin.mockResolvedValue({ ok: true, output: "", state: "yes" });
    await click("Add to Claude Code");
    expect(await within(dialog).findByText("Added “guard”")).toBeInTheDocument();
    await click("Done");
    await click("guard");
    await click("Remove");
    expect(await screen.findByText("claude plugin uninstall guard")).toBeInTheDocument();
    expect(discover.changePlugin).toHaveBeenCalledTimes(1);
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
  });

  it("opens what a plugin brings and comes back to the same window", async () => {
    discover.readPluginFile.mockResolvedValue("How to check");
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "guard" }));
    await fireEvent.click(await screen.findByRole("button", { name: "check" }));
    const skill = screen.getByRole("dialog", { name: "check" });
    expect(await within(skill).findByText("How to check")).toBeInTheDocument();
    expect(discover.readPluginFile).toHaveBeenLastCalledWith("claude-code", "guard", "skills/check/SKILL.md");
    await fireEvent.click(within(skill).getByRole("button", { name: /notes\.md/ }));
    await waitFor(() => expect(discover.readPluginFile).toHaveBeenLastCalledWith("claude-code", "guard", "skills/check/notes.md"));
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "check" })).toBeNull();
    expect(screen.getByRole("dialog", { name: "guard" })).toBeInTheDocument();
    await click("scanner");
    const server = screen.getByRole("dialog", { name: "scanner" });
    await waitFor(() => expect(server.textContent + [...server.querySelectorAll("textarea")].map((field) => field.value).join()).toContain("https://example.com/mcp"));
    expect(discover.readPluginFile).toHaveBeenCalledTimes(2);
  });


  it("translates an introduction into the language of the interface only", async () => {
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "guard" }));
    expect(screen.queryByRole("button", { name: "Translate" })).toBeNull();
    locale.set("zh");
    translate.mockRejectedValueOnce("broken").mockResolvedValueOnce({ content: "检查代码" });
    await fireEvent.click(await screen.findByRole("button", { name: "翻译介绍" }));
    expect(await screen.findByText("翻译失败：broken")).toBeInTheDocument();
    await click("翻译介绍");
    const dialog = screen.getByRole("dialog", { name: "guard" });
    expect(await within(dialog).findByText("检查代码")).toBeInTheDocument();
    expect(translate).toHaveBeenLastCalledWith("Checks code", "zh-CN", "system", undefined);
    await click("返回原文");
    expect(within(dialog).getByText("Checks code")).toBeInTheDocument();
  });

  it("waits with adding until the content or its absence can be seen", async () => {
    /** @type {(cause: any) => void} */
    let fail = () => {};
    discover.inspectPlugin.mockImplementation(() => new Promise((_, reject) => { fail = reject; }));
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "Add guard" }));
    await screen.findByText("claude plugin install guard");
    expect(screen.getByRole("button", { name: "Add to Claude Code" })).toBeDisabled();
    fail("offline");
    await screen.findByText(/may include commands that run by themselves/);
    expect(screen.getByRole("button", { name: "Add to Claude Code" })).toBeEnabled();
  });

  it("offers another try when the list cannot be loaded", async () => {
    discover.listPlugins.mockRejectedValue("unreadable");
    render(DiscoverModule);
    await click("Plugins");
    await screen.findByText(/try again later/i);
    discover.listPlugins.mockResolvedValue({ program: true, plugins: [plugin] });
    await click("Try again");
    await screen.findByText("guard");
  });

  it("leaves plugins of the account and agents without a command alone", async () => {
    render(DiscoverModule);
    await click("Plugins");
    await screen.findByText("guard");
    await click(/^Codex/);
    await screen.findByText("Installed by your ChatGPT account");
    expect(screen.queryByRole("button", { name: /^(Add|Remove) Figma/ })).toBeNull();
    await click("Figma");
    expect(await screen.findByText(/To remove it, use ChatGPT or Codex/)).toBeInTheDocument();
    expect(discover.getPluginCommand).not.toHaveBeenCalled();
    expect(within(screen.getByRole("dialog")).queryByRole("button", { name: /^(Add|Remove)/ })).toBeNull();
    cleanup();
    discover.listPlugins.mockResolvedValue({ program: false, plugins: [plugin] });
    render(DiscoverModule);
    await click("Plugins");
    await screen.findByText(/command line was not found/);
    expect(screen.queryByRole("button", { name: "Add guard" })).toBeNull();
  });

  it("groups the words of both makers and finds by several words", () => {
    const rows = [plugin, { ...plugin, name: "b", category: "Developer Tools" }, { ...plugin, name: "c", category: "location" }];
    expect(pluginGroups(rows)).toEqual(["development", "security", "other"]);
    expect(filterPlugins(rows, "", "checks anthropic")).toHaveLength(3);
    expect(filterPlugins(rows, "security", "")).toEqual([plugin]);
  });
});
