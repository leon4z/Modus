import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const discover = vi.hoisted(() => ({ searchServers: vi.fn(), cancelOpening: vi.fn(), listPlugins: vi.fn(), getPluginTargets: vi.fn(), inspectPlugin: vi.fn(), getPluginCommand: vi.fn(), readPluginFile: vi.fn(), changePlugin: vi.fn(), getCliCommand: vi.fn(), installCli: vi.fn() }));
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
import { activeToolId, activeView, managedToolIds, tools } from "$lib/features/tools/index.js";
import { locale } from "$lib/shared/i18n/index.js";

const claude = { tool_id: "claude-code", source_id: "mcp-config", label: "MCP", path: "/home/.claude.json", problem: null, twin: null };
const codex = { ...claude, tool_id: "codex", path: "/home/.codex/config.toml" };
const target = (/** @type {any} */ place) => ({ tool_id: place.tool_id, source_id: place.source_id });

beforeEach(() => {
  vi.resetAllMocks();
  locale.set("en");
  tools.set([{ id: "claude-code", name: "Claude Code", detected: true }, { id: "codex", name: "Codex", detected: true }]);
  managedToolIds.set(["claude-code", "codex"]);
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
    await click("Install GitHub");
    const boxes = await screen.findAllByRole("checkbox");
    expect(boxes[2]).toBeDisabled();
    await fireEvent.click(boxes[0]);
    await fireEvent.click(boxes[1]);
    const key = /** @type {HTMLInputElement} */ (screen.getByLabelText(/^Authorization/));
    expect(key.type).toBe("password");
    await fireEvent.input(key, { target: { value: "Bearer abc" } });
    await screen.findAllByText("covered ••••••");
    await waitFor(() => expect(screen.getByRole("button", { name: "Install" })).toBeEnabled());
    expect(mcp.addMcpServer).not.toHaveBeenCalled();
    await click("Install");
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

  it("adds to several members of one agent at once", async () => {
    const member = { ...claude, tool_id: "hermes-agent:coder", path: "/home/.hermes/profiles/coder/config.yaml" };
    const own = { ...claude, tool_id: "hermes-agent", path: "/home/.hermes/config.yaml" };
    tools.set([{ id: "hermes-agent", name: "Hermes Agent", detected: true, members: [
      { address: "hermes-agent", name: "", is_agent: true, is_default: true, own_settings: true, tool: null },
      { address: "hermes-agent:coder", name: "coder", own_settings: true, tool: { id: "hermes-agent:coder", name: "Hermes Agent · coder" } },
    ] }]);
    mcp.listMcpAddPlaces.mockResolvedValue([own, member]);
    mcp.addMcpServer.mockResolvedValue([{ ...target(own), path: own.path, error: null }, { ...target(member), path: null, error: "member_gone" }]);
    render(DiscoverModule);
    await click("MCP");
    await click("Install GitHub");
    for (const name of [/Default/, /coder/]) await fireEvent.click(await screen.findByRole("checkbox", { name }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Install" })).toBeEnabled());
    await click("Install");
    await waitFor(() => expect(mcp.addMcpServer.mock.calls[0]?.[1]).toEqual([target(own), target(member)]));
    expect(await screen.findByText(/Hermes Agent · coder/)).toBeInTheDocument();
    expect(screen.queryByText(/member_gone/)).toBeNull();
  });

  it("goes from reading about a server to adding it", async () => {
    render(DiscoverModule);
    await click("MCP");
    await click("GitHub");
    await click("Install");
    expect(await screen.findByLabelText(/^Authorization/)).toBeInTheDocument();
  });

  it("writes only what the preview showed, under the name that was typed", async () => {
    /** @type {((value: any) => void)[]} */
    const answers = [];
    const preview = (/** @type {string} */ content) => [{ ...target(claude), path: claude.path, content, creates: false }];
    mcp.previewMcpServer.mockImplementation(() => new Promise((resolve) => { answers.push(resolve); }));
    mcp.addMcpServer.mockResolvedValue([{ ...target(claude), path: claude.path, error: null }]);
    render(DiscoverModule);
    await click("MCP");
    await click("Install DeepWiki");
    const boxes = await screen.findAllByRole("checkbox");
    const install = screen.getByRole("button", { name: "Install" });
    expect(install).toBeDisabled();
    await fireEvent.click(boxes[0]);
    await waitFor(() => expect(answers).toHaveLength(1));
    answers[0](preview("first"));
    await screen.findByText("first");
    expect(install).toBeEnabled();
    await fireEvent.input(screen.getByLabelText(/^Name/), { target: { value: "wiki2" } });
    // What is on screen still shows the other name.
    expect(install).toBeDisabled();
    await waitFor(() => expect(mcp.listMcpAddPlaces).toHaveBeenLastCalledWith(expect.objectContaining({ name: "wiki2" })));
    await waitFor(() => expect(answers).toHaveLength(2));
    answers[1](preview("second"));
    await screen.findByText("second");
    expect(install).toBeEnabled();
    await click("Install");
    await screen.findByRole("button", { name: "View on the MCP page" });
    expect(mcp.addMcpServer).toHaveBeenCalledWith(expect.objectContaining({ name: "wiki2" }), [target(claude)]);
  });

  it("says why nothing can be written, and installs once that has changed", async () => {
    mcp.previewMcpServer.mockRejectedValueOnce("mcp_unreadable");
    render(DiscoverModule);
    await click("MCP");
    await click("Install DeepWiki");
    const boxes = await screen.findAllByRole("checkbox");
    await fireEvent.click(boxes[0]);
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
    await fireEvent.click(boxes[1]);
    await waitFor(() => expect(screen.getByRole("button", { name: "Install" })).toBeEnabled());
    expect(screen.queryByRole("alert")).toBeNull();
    expect(mcp.previewMcpServer).toHaveBeenCalledTimes(2);
  });

  it("says when the program a server needs is missing", async () => {
    mcp.isMcpProgramFound.mockResolvedValue(false);
    render(DiscoverModule);
    await click("MCP");
    await click("Install Playwright");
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
    expect(screen.queryByRole("button", { name: "Install Unity" })).toBeNull();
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

describe("leaving the page", () => {
  it("stays as it was and looks again at what is installed", async () => {
    discover.listPlugins.mockResolvedValue({ program: true, plugins: [] });
    const { rerender, component } = render(DiscoverModule, { shown: true });
    await click("MCP");
    await click("Browser");
    await click("Plugins");
    await waitFor(() => expect(discover.listPlugins).toHaveBeenCalledTimes(2));
    await click("MCP");
    await click("Install Playwright");
    expect(component.hasWindow()).toBe(true);
    await click("Cancel");
    expect(component.hasWindow()).toBe(false);
    await rerender({ shown: false });
    expect(screen.getByText("Playwright")).not.toBeVisible();
    await rerender({ shown: true });
    expect(screen.getByText("Playwright")).toBeVisible();
    expect(screen.queryByText("Context7")).toBeNull();
    await waitFor(() => expect(discover.listPlugins).toHaveBeenCalledTimes(4));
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
  const plugin = { id: "guard@claude-plugins-official", title_zh: "守卫", description_zh: "", name: "guard", title: "guard", description: "Checks code", category: "security", author: "Anthropic", homepage: "", state: "no" };
  const parts = {
    skills: [{ name: "check", folder: "skills/check", files: ["SKILL.md", "notes.md"], config: "" }], commands: [], agents: [],
    mcp: [{ name: "scanner", folder: "", files: [], config: '{ "url": "https://example.com/mcp" }' }], lsp: [], rules: [], hooks: true, apps: false };

  beforeEach(() => {
    discover.listPlugins.mockImplementation(async (/** @type {string} */ agent) => ({
      program: true, plugins: agent === "codex" ? [{ ...plugin, id: "figma@openai-curated", name: "figma", title: "Figma", state: "account" }] : [plugin],
    }));
    discover.inspectPlugin.mockResolvedValue(parts);
    discover.getPluginCommand.mockImplementation(async (agent, id, add) => `${agent} plugin ${add ? "install" : "uninstall"} ${id.split("@")[0]}`);
    discover.getPluginTargets.mockResolvedValue([{ agent: "claude-code", state: "no", problem: null }, { agent: "zcode", state: "no", problem: null }, { agent: "cursor", state: "yes", problem: null }]);
  });

  it("installs in the chosen agents and retries only the one that failed", async () => {
    discover.inspectPlugin.mockImplementation(async (/** @type {string} */ agent) => (agent === "zcode" ? { ...parts, mcp: [] } : parts));
    discover.changePlugin.mockResolvedValueOnce({ ok: true, output: "", state: "yes" }).mockResolvedValueOnce({ ok: false, output: "no space left", state: "no" });
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "Install guard" }));
    expect(screen.queryByText("Checks code", { selector: "[role=dialog] *" })).toBeNull();
    await screen.findByText(/Contains hooks.*you agree/);
    const boxes = await screen.findAllByRole("checkbox");
    expect(boxes.map((box) => [/** @type {HTMLInputElement} */ (box).checked, box.hasAttribute("disabled")])).toEqual([[true, false], [false, false], [false, true]]);
    expect(screen.queryByText(/may not work in other agents/)).toBeNull();
    await fireEvent.click(boxes[1]);
    expect(screen.getByText(/may not work in other agents/)).toBeInTheDocument();
    expect(await screen.findByText(/claude-code plugin install guard\s+zcode plugin install guard/)).toBeInTheDocument();
    expect(screen.getByText("Claude Code: Skills: 1 · MCP servers: 1")).toBeInTheDocument();
    expect(screen.getByText("ZCode: Skills: 1")).toBeInTheDocument();
    expect(discover.inspectPlugin.mock.calls.map(([agent]) => agent)).toEqual(["claude-code", "zcode"]);
    expect(discover.changePlugin).not.toHaveBeenCalled();
    await click("Install");
    await screen.findByText("no space left");
    expect(screen.getByText("Installed in Claude Code")).toBeInTheDocument();
    discover.changePlugin.mockResolvedValue({ ok: true, output: "", state: "yes" });
    await click("Try again");
    await screen.findByText("Installed in ZCode");
    expect(discover.changePlugin.mock.calls.map(([agent, , , line]) => [agent, line])).toEqual(["claude-code", "zcode", "zcode"].map((agent) => [agent, `${agent} plugin install guard`]));
    await click("Done");
    expect(screen.getByRole("button", { name: "Uninstall guard" })).toBeInTheDocument();
  });

  it("only reads in the details, and leads to a window for each change", async () => {
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "guard" }));
    const dialog = within(screen.getByRole("dialog", { name: "guard" }));
    expect(dialog.getByText("Checks code")).toBeInTheDocument();
    expect(discover.getPluginCommand).not.toHaveBeenCalled();
    await fireEvent.click(dialog.getByRole("button", { name: "Install" }));
    expect(screen.getByRole("dialog", { name: "Install “guard”" })).toBeInTheDocument();
    discover.changePlugin.mockResolvedValue({ ok: true, output: "", state: "yes" });
    await waitFor(() => expect(screen.getByRole("button", { name: "Install" })).toBeEnabled());
    await click("Install");
    await fireEvent.click(await screen.findByRole("button", { name: "Done" }));
    await click("guard");
    await click("Uninstall");
    expect(await screen.findByText("claude-code plugin uninstall guard")).toBeInTheDocument();
    expect(discover.changePlugin).toHaveBeenCalledTimes(1);
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    discover.changePlugin.mockResolvedValue({ ok: true, output: "", state: "no" });
    await click("Uninstall");
    expect(await screen.findByText("Uninstalled “guard”")).toBeInTheDocument();
  });

  it("leaves uninstalling to the Agents page when only the name is known", async () => {
    discover.listPlugins.mockResolvedValue({ program: true, by_name: true, plugins: [{ ...plugin, state: "yes" }] });
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "guard" }));
    expect(screen.queryByRole("button", { name: /^Uninstall/ })).toBeNull();
    expect(screen.getByText(/may come from another source/)).toBeInTheDocument();
    await click("View on the Agents page");
    expect(get(activeView)).toBe("agents");
  });

  it("shows the agents in use, loads a list when it is opened, and lets Codex only be read", async () => {
    tools.set(["claude-code", "codex", "kiro", "zed"].map((id) => ({ id, name: id === "codex" ? "Codex" : id, detected: true })));
    managedToolIds.set(["codex", "kiro", "zed"]);
    discover.listPlugins.mockImplementation(async (/** @type {string} */ agent) => ({ program: true, read_only: agent === "codex", plugins: [{ ...plugin, category: "" }] }));
    render(DiscoverModule);
    await click("Plugins");
    const agents = within(screen.getByRole("group", { name: "Selected agents" }));
    expect(agents.getAllByRole("button")).toHaveLength(2);
    expect(await screen.findByText(/so install them in Codex/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Install guard" })).toBeNull();
    expect(screen.queryByRole("group", { name: "Purpose" })).toBeNull();
    expect(discover.listPlugins).not.toHaveBeenCalledWith("kiro");
    await fireEvent.click(agents.getByRole("button", { name: /kiro/ }));
    expect(await screen.findByRole("button", { name: "Install guard" })).toBeInTheDocument();
    locale.set("zh");
    expect(await screen.findByRole("button", { name: "守卫" })).toBeInTheDocument();
  });

  it("opens what a plugin brings and comes back to the same window", async () => {
    discover.readPluginFile.mockResolvedValue("How to check");
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "guard" }));
    await fireEvent.click(await screen.findByRole("button", { name: "check" }));
    const skill = screen.getByRole("dialog", { name: "check" });
    expect(await within(skill).findByText("How to check")).toBeInTheDocument();
    expect(discover.readPluginFile).toHaveBeenLastCalledWith("claude-code", "guard@claude-plugins-official", "skills/check/SKILL.md");
    await fireEvent.click(within(skill).getByRole("button", { name: /notes\.md/ }));
    await waitFor(() => expect(discover.readPluginFile).toHaveBeenLastCalledWith("claude-code", "guard@claude-plugins-official", "skills/check/notes.md"));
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
    await fireEvent.click(await screen.findByRole("button", { name: "Install guard" }));
    await waitFor(() => expect(discover.inspectPlugin).toHaveBeenCalled());
    expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
    fail("offline");
    await screen.findByText(/may include commands that run by themselves/);
    await waitFor(() => expect(screen.getByRole("button", { name: "Install" })).toBeEnabled());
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
    expect(screen.queryByRole("button", { name: /^(Install|Uninstall) Figma/ })).toBeNull();
    await click("Figma");
    expect(await screen.findByText(/To uninstall it, use ChatGPT or Codex/)).toBeInTheDocument();
    expect(discover.getPluginCommand).not.toHaveBeenCalled();
    expect(within(screen.getByRole("dialog")).queryByRole("button", { name: /^(Install|Uninstall)/ })).toBeNull();
    cleanup();
    discover.listPlugins.mockResolvedValue({ program: false, plugins: [plugin] });
    render(DiscoverModule);
    await click("Plugins");
    await screen.findByText(/which was not found on this Mac/);
    expect(screen.queryByRole("button", { name: "Install guard" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Install command line" })).toBeNull();
  });

  it("offers the command line only where the desktop app gains from it, and then the plugins", async () => {
    managedToolIds.set(["cursor", "kiro"]);
    tools.set([{ id: "cursor", name: "Grok Build", detected: true }, { id: "kiro", name: "Kiro", detected: true }]);
    discover.listPlugins.mockResolvedValue({ program: false, plugins: [plugin] });
    discover.getCliCommand.mockResolvedValue("brew install --cask kiro-cli");
    discover.installCli.mockResolvedValueOnce({ ok: false, output: "curl: (6)" }).mockResolvedValueOnce({ ok: true, output: "" });
    render(DiscoverModule);
    await click("Plugins");
    await screen.findByText(/desktop app does not use them/);
    expect(screen.queryByRole("button", { name: "Install command line" })).toBeNull();
    await click("Kiro");
    await fireEvent.click(await screen.findByRole("button", { name: "Install command line" }));
    await screen.findByText("brew install --cask kiro-cli");
    expect(discover.installCli).not.toHaveBeenCalled();
    await click("Install");
    await screen.findByText("curl: (6)");
    discover.listPlugins.mockRejectedValue("offline");
    await click("Try again");
    await screen.findByText(/You can install plugins now/);
    expect(discover.installCli).toHaveBeenLastCalledWith("kiro", "brew install --cask kiro-cli");
    await click("Done");
    expect(await screen.findByRole("button", { name: "Install guard" })).toBeInTheDocument();
  });

  it("points to the website without Homebrew", async () => {
    managedToolIds.set(["kiro"]);
    tools.set([{ id: "kiro", name: "Kiro", detected: true }]);
    discover.listPlugins.mockResolvedValue({ program: false, plugins: [plugin] });
    discover.getCliCommand.mockResolvedValue(null);
    render(DiscoverModule);
    await click("Plugins");
    await fireEvent.click(await screen.findByRole("button", { name: "Install command line" }));
    expect(await screen.findByRole("button", { name: "Open instructions" })).toBeInTheDocument();
    expect(within(screen.getByRole("dialog")).queryByRole("button", { name: "Install" })).toBeNull();
  });

  it("groups the words of all makers and finds by several words", () => {
    const rows = [plugin, { ...plugin, name: "b", category: "Developer Tools" }, { ...plugin, name: "c", category: "location" }];
    expect(pluginGroups(rows)).toEqual(["development", "security", "other"]);
    expect(filterPlugins(rows, "", "checks anthropic")).toHaveLength(3);
    expect(filterPlugins(rows, "security", "")).toEqual([plugin]);
  });
});
