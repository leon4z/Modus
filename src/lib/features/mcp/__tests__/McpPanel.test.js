import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const apiMocks = vi.hoisted(() => ({
  listMcpConfigSources: vi.fn(),
  readMcpServerConfigFragment: vi.fn(),
  removeMcpServer: vi.fn(),
  saveMcpServerConfigFragment: vi.fn(),
}));

vi.mock("$lib/features/mcp/api/mcp.js", () => apiMocks);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import McpPanel from "$lib/features/mcp/components/McpPanel.svelte";
import { requestedServer } from "$lib/features/mcp/stores/requestedServer.js";
import { activeToolId, managedToolIds, pendingSubTab, tools } from "$lib/features/tools/index.js";
import {
  modulePerformanceSummaries,
  setModulePerformanceDiagnosticsEnabledState,
} from "$lib/shared/diagnostics/modulePerformance.js";
import { setDiscardPrompt } from "$lib/shared/unsavedChanges.js";
import { locale } from "$lib/shared/i18n/index.js";

function configureMcpTool() {
  tools.set([{
    id: "codex",
    name: "Codex",
    detected: true,
    capabilities: [{ kind: "mcp", scope: "global", access: "writable" }],
  }]);
  managedToolIds.set(["codex"]);
  activeToolId.set("codex");
}

function source(overrides = {}) {
  return {
    id: "mcp-config",
    tool_id: "codex",
    label: "MCP configuration",
    path: "/Users/visual/.codex/config.toml",
    format: "toml",
    access: "writable",
    source_kind: "file",
    state: "loaded",
    editable: true,
    exists: true,
    size_bytes: 128,
    modified_unix: 1770000000,
    server_count: 1,
    message: "MCP configuration loaded",
    servers: [{
      name: "browser-tools",
      server_type: "stdio",
      command: "npx",
      args: [],
      env_keys: ["BROWSER_TOKEN"],
      enabled: true,
      activation_state: "enabled",
      description: "Browser MCP",
    }],
    ...overrides,
  };
}

/**
 * @param {ReturnType<typeof userEvent.setup>} user
 * @param {string} text
 */
async function replaceSourceEditorText(user, text) {
  const editor = screen.getByRole("textbox");
  await user.click(editor);
  await user.keyboard("{Control>}a{/Control}");
  await user.paste(text);
}

/** The name button of the card that says where its entry comes from. @param {RegExp} text */
function openerOf(text) {
  return within(/** @type {HTMLElement} */ (screen.getByText(text).closest("li"))).getAllByRole("button")[0];
}

describe("McpPanel for an agent with members", () => {
  it("reads the servers of the chosen member only", async () => {
    vi.clearAllMocks();
    locale.set("en");
    const tool = (/** @type {string} */ id) => ({ id, name: id, detected: true, capabilities: [{ kind: "mcp", scope: "global", access: "writable" }] });
    tools.set([{ ...tool("hermes-agent"), name: "Hermes Agent", members: [
      { address: "hermes-agent", name: "", is_agent: true, is_default: true, own_settings: true, tool: null },
      { address: "hermes-agent:coder", name: "coder", own_settings: true, tool: tool("hermes-agent:coder") },
    ] }]);
    managedToolIds.set(["hermes-agent"]);
    activeToolId.set("hermes-agent");
    apiMocks.listMcpConfigSources.mockImplementation(async (id) => [source({ tool_id: id, path: `/home/${id}/config.yaml` })]);
    render(McpPanel, { view: "tool" });
    await waitFor(() => expect(apiMocks.listMcpConfigSources).toHaveBeenLastCalledWith("hermes-agent"));
    await fireEvent.change(screen.getByLabelText("Choose a member"), { target: { value: "hermes-agent:coder" } });
    await waitFor(() => expect(apiMocks.listMcpConfigSources).toHaveBeenLastCalledWith("hermes-agent:coder"));
    cleanup();
  });
});

describe("McpPanel opened from another page", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    locale.set("en");
    configureMcpTool();
  });
  afterEach(cleanup);

  it("opens the server that was chosen there", async () => {
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({ content: "x = 1", editable: true, exists: true });
    requestedServer.set({ toolId: "codex", path: "/Users/visual/.codex/config.toml", name: "browser-tools" });
    pendingSubTab.set("tool");
    render(McpPanel);
    await waitFor(() => expect(apiMocks.readMcpServerConfigFragment).toHaveBeenCalledWith("codex", "mcp-config", "browser-tools"));
    expect(get(requestedServer)).toBe(null);
  });
});

describe("McpPanel configuration sources", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    locale.set("en");
    setModulePerformanceDiagnosticsEnabledState(false);
    configureMcpTool();
  });

  afterEach(() => {
    cleanup();
    tools.set([]);
    managedToolIds.set([]);
    activeToolId.set(null);
  });

  it("keeps same-name OpenCode entries separate and shows the file merge order", async () => {
    tools.set([{ id: "opencode", name: "OpenCode", detected: true, capabilities: [{ kind: "mcp", scope: "global", access: "writable" }] }]);
    managedToolIds.set(["opencode"]);
    activeToolId.set("opencode");
    const lower = source({ id: "json-mcp", label: "opencode.json", path: "/test/opencode.json", tool_id: "opencode", format: "jsonc" });
    const higher = source({ id: "mcp-config", label: "opencode.jsonc", path: "/test/opencode.jsonc", tool_id: "opencode", format: "jsonc" });
    apiMocks.listMcpConfigSources.mockResolvedValue([lower, higher]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({ content: "{}" });
    render(McpPanel, { view: "tool" });
    expect(await screen.findByText(/opencode.json → opencode.jsonc/)).toBeInTheDocument();
    expect(screen.getAllByText("browser-tools")).toHaveLength(2);
    await fireEvent.click(openerOf(/^Source: opencode.json$/));
    expect(apiMocks.readMcpServerConfigFragment).toHaveBeenCalledWith("opencode", "json-mcp", "browser-tools");
  });

  describe("overview", () => {
    const kb = (name = "kb") => ({ name, server_type: "http", url: "https://kb.test", address_key: "k1" });
    /** @type {Record<string, () => any[]>} */
    const files = {
      codex: () => [source({ servers: [kb()] })],
      "claude-code": () => [source({ tool_id: "claude-code", path: "/test/claude.json", format: "json", servers: [kb()] })],
      opencode: () => [source({ tool_id: "opencode", state: "empty", servers: [], server_count: 0 })],
    };
    beforeEach(() => {
      const names = { codex: "Codex", "claude-code": "Claude Code", opencode: "OpenCode" };
      tools.set(Object.entries(names).map(([id, name]) => ({
        id, name, detected: true, capabilities: [{ kind: "mcp", scope: "global", access: "writable" }],
      })));
      managedToolIds.set(Object.keys(names));
      apiMocks.listMcpConfigSources.mockImplementation(async (id) => files[id]());
      apiMocks.readMcpServerConfigFragment.mockImplementation(async (id) => ({
        content: `{"from":"${id}"}`, editable: true, revision: `${id}-1`,
      }));
    });

    it("opens a service, switches tools and saves to the tool on screen", async () => {
      apiMocks.saveMcpServerConfigFragment.mockResolvedValue({ revision: "next" });
      const user = userEvent.setup();
      render(McpPanel);
      await user.click(await screen.findByRole("button", { name: /^kb/ }));
      await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("claude-code"));
      expect(screen.queryByText(/OpenCode/)).not.toBeInTheDocument();

      await user.click(screen.getByRole("button", { name: "Codex" }));
      await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("codex"));
      await user.click(screen.getByRole("button", { name: "Edit" }));
      await replaceSourceEditorText(user, '{"from":"edited"}');
      const ask = vi.fn().mockResolvedValue(false);
      setDiscardPrompt(ask);
      const dialog = within(screen.getByRole("dialog"));
      for (const name of ["Claude Code", "Close (Esc)"]) await user.click(dialog.getByRole("button", { name }));
      setDiscardPrompt(null);
      expect(ask).toHaveBeenCalledTimes(2);
      expect(screen.getByRole("textbox")).toHaveTextContent("edited");
      await user.click(screen.getByRole("button", { name: "Save" }));
      await waitFor(() => expect(apiMocks.saveMcpServerConfigFragment)
        .toHaveBeenCalledWith("codex", "mcp-config", "kb", '{"from":"edited"}', "codex-1"));
      expect(get(activeToolId)).toBe("codex");
      await user.click(screen.getByRole("button", { name: "Close (Esc)" }));
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(screen.getByRole("button", { name: "kb" })).toBeInTheDocument();
    });

    it("says on the card where a server runs, which agents have it and which name shares its address", async () => {
      apiMocks.listMcpConfigSources.mockImplementation(async (id) => id === "codex"
        ? [source({ servers: [kb(), kb("kb-dev"), source().servers[0]] })] : files[id]());
      render(McpPanel);
      const card = (/** @type {string} */ name) => within(/** @type {HTMLElement} */ (screen.getByRole("button", { name }).closest("li")));
      await screen.findByRole("button", { name: "kb" });
      expect(card("kb").getByText("Online")).toBeInTheDocument();
      expect(card("kb").getByText("Same address as kb-dev")).toBeInTheDocument();
      expect(card("kb").getByRole("img", { name: /Codex · Claude Code|Claude Code · Codex/ })).toBeInTheDocument();
      expect(card("browser-tools").getByText("Runs on this Mac")).toBeInTheDocument();
      expect(card("browser-tools").queryByText(/Same address/)).toBeNull();
    });

    it("ignores a slow read after switching to another tool", async () => {
      let finish = /** @type {(value: any) => void} */ (() => {});
      apiMocks.readMcpServerConfigFragment.mockImplementation((id) => id === "claude-code"
        ? new Promise((resolve) => { finish = resolve; }) : Promise.resolve({ content: "codex text", editable: true }));
      const user = userEvent.setup();
      render(McpPanel);
      await user.click(await screen.findByRole("button", { name: /^kb/ }));
      await user.click(screen.getByRole("button", { name: "Codex" }));
      await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("codex text"));
      finish({ content: "claude text", editable: true });
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(screen.getByRole("textbox")).toHaveTextContent("codex text");
    });

    it("keeps readable tools when one of them fails and names the failed one", async () => {
      apiMocks.listMcpConfigSources.mockImplementation(async (id) => {
        if (id === "opencode") throw new Error("read failed");
        return files[id]();
      });
      const user = userEvent.setup();
      render(McpPanel);
      expect(await screen.findByText(/could not be read: OpenCode/)).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: /^kb/ }));
      expect((await screen.findByText("Unclear")).nextElementSibling).toHaveTextContent("OpenCode");
    });

    it("reports unreadable tools without also claiming there are no services", async () => {
      apiMocks.listMcpConfigSources.mockRejectedValue(new Error("read failed"));
      render(McpPanel);
      expect(await screen.findByText(/could not be read/)).toBeInTheDocument();
      expect(screen.queryByText(/No MCP servers/i)).toBeNull();
    });

    it("lists only the host of a server address in the tool view", async () => {
      apiMocks.listMcpConfigSources.mockResolvedValue([source({ servers: [
        { ...source().servers[0], name: "remote", server_type: "http", command: null, url: "https://kb.example.com/mcp?key=secret" },
      ] })]);
      render(McpPanel, { view: "tool" });
      expect(await screen.findByText(/https:\/\/kb\.example\.com/)).toBeInTheDocument();
      expect(document.body.textContent).not.toContain("secret");
    });

    it("opens the tool view when the dashboard asks for one tool", async () => {
      activeToolId.set("codex");
      pendingSubTab.set("tool");
      render(McpPanel);
      await screen.findByRole("button", { name: "kb" });
      expect(screen.getByRole("button", { name: "Agents" })).toHaveAttribute("aria-current", "page");
      expect(get(pendingSubTab)).toBeNull();
    });
  });

  it("shows MCP server cards and opens a selected server configuration fragment", async () => {
    const user = userEvent.setup();
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...source(),
      label: "browser-tools",
      server_name: "browser-tools",
      source_id: "mcp-config",
      server: source().servers[0],
      content: "command = \"npx\"\nenabled = false",
    });

    render(McpPanel, { view: "tool" });

    await screen.findByText("browser-tools");
    // One source needs no label.
    expect(screen.queryByText(/Source:/)).not.toBeInTheDocument();
    expect(screen.queryByText("Enabled")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /browser-tools/ }));

    const editor = await screen.findByRole("textbox");
    expect(editor).toHaveTextContent("command = \"npx\"");
    expect(editor).toHaveTextContent("enabled = false");
    expect(screen.queryByLabelText("Module performance diagnostics")).not.toBeInTheDocument();
    expect(get(modulePerformanceSummaries)).toEqual({});
    expect(within(screen.getByRole("dialog", { name: "browser-tools" })).getByText("~/.codex/config.toml")).toBeInTheDocument();
    expect(screen.queryByText(/May require tool restart/)).not.toBeInTheDocument();
    expect(apiMocks.listMcpConfigSources).toHaveBeenCalledWith("codex");
    expect(apiMocks.readMcpServerConfigFragment).toHaveBeenCalledWith("codex", "mcp-config", "browser-tools");
  });

  it("filters registered MCP entry cards from the page header", async () => {
    const user = userEvent.setup();
    apiMocks.listMcpConfigSources.mockResolvedValue([source({
      server_count: 2,
      servers: [
        source().servers[0],
        {
          ...source().servers[0],
          name: "alpha-tools",
          command: "alpha",
          description: "Alpha MCP",
          env_keys: [],
        },
      ],
    })]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...source(),
      label: "browser-tools",
      server_name: "browser-tools",
      source_id: "mcp-config",
      server: source().servers[0],
      content: "command = \"npx\"",
    });

    const { container } = render(McpPanel, { view: "tool" });

    await screen.findByText("browser-tools");
    expect(screen.getByRole("button", { name: /alpha-tools/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Search" }));
    await fireEvent.input(screen.getByPlaceholderText("Search registered MCP sources"), {
      target: { value: "browser" },
    });
    expect(container.querySelector(".view-fixed-header")).not.toHaveClass("view-fixed-header--search-popover");
    expect(screen.queryByRole("region", { name: "Module search results" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /browser-tools/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /alpha-tools/ })).not.toBeInTheDocument();
    expect(apiMocks.readMcpServerConfigFragment).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: /browser-tools/ }));

    await waitFor(() => {
      expect(
        screen.getAllByRole("textbox").some((textbox) => textbox.textContent?.includes("command = \"npx\""))
      ).toBe(true);
    });
    expect(apiMocks.readMcpServerConfigFragment).toHaveBeenCalledWith("codex", "mcp-config", "browser-tools");
  });

  it("searches the open MCP fragment content without a result popover", async () => {
    const user = userEvent.setup();
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...source(),
      label: "browser-tools",
      server_name: "browser-tools",
      source_id: "mcp-config",
      server: source().servers[0],
      content: "command = \"npx\"\nneedle = true\nneedle = false",
    });

    const { container } = render(McpPanel, { view: "tool" });

    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    await screen.findByRole("textbox");
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Search" }));
    await fireEvent.input(screen.getByPlaceholderText("Search current content"), {
      target: { value: "needle" },
    });

    expect(container.querySelector(".view-fixed-header")).not.toHaveClass("view-fixed-header--search-popover");
    expect(screen.queryByRole("region", { name: "Module search results" })).not.toBeInTheDocument();
    expect(screen.getByText("1/2")).toBeInTheDocument();
    await waitFor(() => {
      expect(document.querySelector(".cm-searchMatch")).not.toBeNull();
    });
    await user.click(screen.getByRole("button", { name: "Next match" }));
    expect(screen.getByText("2/2")).toBeInTheDocument();
    expect(
      screen.getAllByRole("textbox").some((textbox) => textbox.textContent?.includes("needle = true")),
    ).toBe(true);
  });

  it("marks manual refresh diagnostics partial when rereading the selected server fails", async () => {
    const user = userEvent.setup();
    setModulePerformanceDiagnosticsEnabledState(true);
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment
      .mockResolvedValueOnce({
        ...source(),
        label: "browser-tools",
        server_name: "browser-tools",
        source_id: "mcp-config",
        server: source().servers[0],
        content: "command = \"npx\"",
      })
      .mockRejectedValueOnce(new Error("Read failed"));

    render(McpPanel, { view: "tool" });

    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    await screen.findByRole("textbox");
    await user.click(screen.getByRole("button", { name: "Refresh" }));

    await waitFor(() => {
      expect(screen.getByLabelText("Module performance diagnostics")).toHaveTextContent("partial");
    });
  });

  it.each([
    ["missing", "MCP configuration file was not found"],
    ["empty", "No MCP services detected"],
    ["unreadable", "MCP configuration file is unreadable"],
    ["malformed", "MCP configuration is malformed"],
    ["unknown", "This agent does not support MCP configuration"],
    ["unsupported", "This agent does not support MCP configuration"],
    ["error", "MCP configuration file is unreadable"],
  ])("shows the %s source state as an informational empty state", async (state, message) => {
    apiMocks.listMcpConfigSources.mockResolvedValue([
      source({
        id: `mcp-${state}`,
        state,
        editable: false,
        exists: !["missing", "unknown", "unsupported"].includes(state),
        server_count: state === "empty" ? 0 : null,
        path: state === "unsupported" ? null : "/Users/visual/.codex/config.toml",
        message: "",
        servers: [],
      }),
      source({
        id: "other-mcp",
        label: "Other MCP",
        state: "missing",
        editable: false,
        exists: false,
        path: "/Users/visual/.codex/other.toml",
        server_count: null,
        message: "",
        servers: [],
      }),
    ]);

    render(McpPanel, { view: "tool" });

    await waitFor(() => {
      expect(screen.getAllByText(message).length).toBeGreaterThan(0);
    });
    expect(screen.queryByRole("button", { name: /MCP configuration/ })).not.toBeInTheDocument();
    expect(screen.queryByText("Enabled")).not.toBeInTheDocument();
    expect(screen.queryByText("Not enabled")).not.toBeInTheDocument();
  });

  it("does not render configuration source cards when no MCP entries are detected", async () => {
    apiMocks.listMcpConfigSources.mockResolvedValue([
      source({
        state: "empty",
        editable: true,
        exists: true,
        server_count: 0,
        servers: [],
        message: "MCP configuration exists but has no servers",
      }),
    ]);

    render(McpPanel, { view: "tool" });

    await screen.findByText("No MCP services detected");
    expect(screen.queryByText("MCP configuration has no services")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /MCP configuration/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();

    expect(apiMocks.readMcpServerConfigFragment).not.toHaveBeenCalled();
  });

  it("prioritizes malformed sources over empty sources in multi-source empty states", async () => {
    apiMocks.listMcpConfigSources.mockResolvedValue([
      source({
        id: "empty-source",
        state: "empty",
        editable: false,
        exists: true,
        server_count: 0,
        servers: [],
      }),
      source({
        id: "malformed-source",
        label: "Other MCP",
        state: "malformed",
        editable: false,
        exists: true,
        path: "/Users/visual/.pi/agent/mcp.json",
        server_count: null,
        message: "backend malformed details",
        servers: [],
      }),
    ]);

    render(McpPanel, { view: "tool" });

    await screen.findByText("MCP configuration is malformed");
    expect(screen.queryByText("No MCP services detected")).not.toBeInTheDocument();
    expect(screen.queryByText("backend malformed details")).not.toBeInTheDocument();
  });

  it("reports a missing native Pi file without prompting for a package", async () => {
    tools.set([{ id: "pi-agent", name: "Pi Agent", detected: true }]);
    managedToolIds.set(["pi-agent"]);
    activeToolId.set("pi-agent");
    apiMocks.listMcpConfigSources.mockResolvedValue([
      source({
        id: "pi-mcp-config",
        tool_id: "pi-agent",
        path: "/Users/visual/.pi/agent/mcp.json",
        format: "json",
        state: "missing",
        editable: false,
        exists: false,
        server_count: null,
        servers: [],
      }),
    ]);
    render(McpPanel, { view: "tool" });
    await screen.findByText("MCP configuration file was not found");
    expect(screen.queryByText(/pi-mcp-adapter/)).not.toBeInTheDocument();
    expect(apiMocks.readMcpServerConfigFragment).not.toHaveBeenCalled();
  });

  it("uses localized source prompts instead of backend diagnostic messages", async () => {
    locale.set("zh");
    apiMocks.listMcpConfigSources.mockResolvedValue([
      source({
        state: "malformed",
        editable: false,
        exists: true,
        server_count: null,
        servers: [],
        message: "MCP configuration source is malformed",
      }),
    ]);

    render(McpPanel, { view: "tool" });

    await screen.findByText("MCP 配置格式错误");
    expect(screen.queryByText("MCP configuration source is malformed")).not.toBeInTheDocument();
    expect(screen.getByText("/Users/visual/.codex/config.toml")).toBeInTheDocument();
  });

  it("saves edited MCP server configuration fragment with backup feedback", async () => {
    const user = userEvent.setup();
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...source(),
      label: "browser-tools",
      server_name: "browser-tools",
      source_id: "mcp-config",
      server: source().servers[0],
      content: "command = \"npx\"",
    });
    apiMocks.saveMcpServerConfigFragment.mockResolvedValue({
      backup_path: "/Users/visual/.modus/backups/mcp-config/codex/mcp-config/config.toml",
      size_bytes: 160,
      modified_unix: 1770000100,
      servers: [],
    });

    render(McpPanel, { view: "tool" });

    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    await screen.findByRole("button", { name: /Edit/ });
    await user.click(screen.getByRole("button", { name: /Edit/ }));
    await replaceSourceEditorText(user, "command = \"node\"");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await screen.findByText("Configuration saved");
    expect(apiMocks.saveMcpServerConfigFragment).toHaveBeenCalledWith(
      "codex",
      "mcp-config",
      "browser-tools",
      "command = \"node\"",
      undefined,
    );
    expect(screen.getByText(/Backup saved/)).toBeInTheDocument();
  });

  it("removes an entry after asking, and keeps it when the file cannot be edited safely", async () => {
    const user = userEvent.setup();
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({ content: "x = 1", revision: "r1", editable: true, exists: true });
    apiMocks.removeMcpServer.mockRejectedValueOnce("mcp_not_preserved").mockResolvedValueOnce("/backup/config.toml");
    render(McpPanel, { view: "tool" });
    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    const remove = async () => {
      await user.click(await screen.findByRole("button", { name: "Uninstall" }));
      await screen.findByText("Uninstall “browser-tools” from Codex?");
      await user.click(screen.getAllByRole("button", { name: "Uninstall" })[1]);
    };
    await remove();
    await screen.findByText(/nothing was changed/);
    apiMocks.listMcpConfigSources.mockResolvedValue([source({ servers: [] })]);
    await remove();
    await screen.findByText("Uninstalled “browser-tools”");
    expect(apiMocks.removeMcpServer).toHaveBeenLastCalledWith("codex", "mcp-config", "browser-tools", "r1");
    expect(screen.getByText(/backup\/config.toml/)).toBeInTheDocument();
  });

  it.each([false, true])("keeps the OpenCode draft until cancel and recovers when the entry is removed (%s)", async (removed) => {
    const user = userEvent.setup();
    tools.set([{ id: "opencode", name: "OpenCode", detected: true }]);
    managedToolIds.set(["opencode"]);
    activeToolId.set("opencode");
    const config = source({ id: "json-mcp", tool_id: "opencode", format: "jsonc" });
    apiMocks.listMcpConfigSources.mockResolvedValue([config]);
    const entry = { ...config, source_id: config.id, server: config.servers[0] };
    apiMocks.readMcpServerConfigFragment.mockResolvedValueOnce({ ...entry, content: "{}", revision: "first" });
    if (removed) {
      apiMocks.readMcpServerConfigFragment.mockRejectedValueOnce("MCP server configuration was not found");
    } else {
      apiMocks.readMcpServerConfigFragment.mockResolvedValueOnce({ ...entry, content: '{"command":["external"]}', revision: "latest" });
    }
    apiMocks.saveMcpServerConfigFragment.mockRejectedValueOnce("configuration_changed");
    render(McpPanel, { view: "tool" });
    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    await user.click(await screen.findByRole("button", { name: /Edit/ }));
    const draft = '{"command":["draft"]}';
    await replaceSourceEditorText(user, draft);
    await user.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByText(/Your draft is still here/);
    expect(screen.getByRole("textbox")).toHaveTextContent("draft");
    expect(apiMocks.saveMcpServerConfigFragment).toHaveBeenCalledWith("opencode", config.id, "browser-tools", draft, "first");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    if (removed) {
      apiMocks.listMcpConfigSources.mockResolvedValue([source({ servers: [{ ...entry.server, name: "renamed" }] })]);
      await screen.findByText("MCP configuration file is unreadable");
      await user.click(screen.getByRole("button", { name: "Close (Esc)" }));
      await screen.findByRole("button", { name: /renamed/ });
      expect(screen.queryByRole("button", { name: /browser-tools/ })).not.toBeInTheDocument();
    } else {
      await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("external"));
    }
    expect(apiMocks.readMcpServerConfigFragment).toHaveBeenLastCalledWith("opencode", config.id, "browser-tools");
  });

  it("presents one shared Qoder MCP table and preserves a same-name IDE service", async () => {
    const id = "qoder-cn";
    const path = "/local/.qoder-cn/settings.json";
    const app = source({ id: "qoder-cli-mcp", label: "APP / CLI · settings.json", path, tool_id: id, format: "jsonc" });
    const alias = { ...app, id: "alias" };
    const ide = { ...app, id: "mcp-config", label: "IDE · mcp.json", path: "/local/.qoder-cn/mcp.json" };
    const files = [app, alias, ide];
    tools.set([{ id, name: "Qoder CN", detected: true, capabilities: files.map(file => ({
      kind: "mcp", id: file.id, source_path: file.path + "#mcpServers",
    })) }]);
    managedToolIds.set([id]);
    activeToolId.set(id);
    apiMocks.listMcpConfigSources.mockResolvedValue(files);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({ content: "{}" });
    render(McpPanel, { view: "tool" });
    await screen.findByText("Source: APP / CLI · settings.json");
    expect(screen.getAllByText("browser-tools")).toHaveLength(2);
    expect(screen.getByText("Source: IDE · mcp.json")).toBeVisible();
    await fireEvent.click(openerOf(/^Source: APP \/ CLI/));
    expect(apiMocks.readMcpServerConfigFragment).toHaveBeenCalledWith(id, app.id, "browser-tools");
    expect(within(await screen.findByRole("dialog")).getByText("Qoder CN · APP / CLI · settings.json")).toBeVisible();
  });

  it("keeps same-name TRAE entries distinct through the editor and save", async () => {
    const user = userEvent.setup();
    tools.set([{ id: "trae", name: "TRAE", detected: true }]);
    managedToolIds.set(["trae"]);
    activeToolId.set("trae");
    const common = { tool_id: "trae", format: "jsonc", path: "/test/mcp.json" };
    const desktop = source({ ...common, id: "mcp-config", label: "mcpServers" });
    const launcher = source({ ...common, id: "launcher-mcp", label: "servers" });
    apiMocks.listMcpConfigSources.mockResolvedValue([desktop, launcher]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...desktop, source_id: desktop.id, server: desktop.servers[0], content: "{}", revision: "gui",
    });
    apiMocks.saveMcpServerConfigFragment.mockResolvedValue({ revision: "next" });
    render(McpPanel, { view: "tool" });
    await screen.findByText(/--add-mcp/);
    expect(screen.getAllByRole("button", { name: /browser-tools/ })).toHaveLength(2);
    await user.click(openerOf(/^Source: mcpServers/));
    await screen.findByText("/test/mcp.json#mcpServers");
    await user.click(await screen.findByRole("button", { name: /Edit/ }));
    const draft = '{"command":"echo"}';
    await replaceSourceEditorText(user, draft);
    await user.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByText("Configuration saved");
    expect(apiMocks.saveMcpServerConfigFragment).toHaveBeenCalledWith(
      "trae", desktop.id, "browser-tools", draft, "gui",
    );
  });

  it("shows a broken shared CLI source alongside a working custom TRAE CN source", async () => {
    const id = "trae-cn";
    tools.set([{ id, name: "TRAE CN", detected: true }]);
    managedToolIds.set([id]);
    activeToolId.set(id);
    apiMocks.listMcpConfigSources.mockResolvedValue([
      source({ id: "user-configured-mcp-config", tool_id: id, path: "/test/custom.toml" }),
      source({
        id: "trae-cli-mcp", tool_id: id, label: "TRAE CLI", path: "/test/.trae/traecli.toml",
        state: "malformed", editable: false, servers: [], server_count: 0,
      }),
    ]);
    render(McpPanel, { view: "tool" });
    await screen.findByRole("button", { name: /browser-tools/ });
    expect(screen.getByText(/TRAE CLI contains unreadable/)).toBeInTheDocument();
  });

  it.each([
    ["antigravity-2", "Antigravity", "antigravity-mcp"],
    ["pi-agent", "Pi Agent", "pi-mcp-config"],
    ["cursor", "Grok Build", "grok-tui-mcp"],
    ["qoder", "Qoder", "qoder-cli-mcp"],
    ["trae", "TRAE", "trae-cli-mcp"],
  ])("uses the latest %s revision for each save", async (id, name, sourceId) => {
    const user = userEvent.setup();
    tools.set([{ id, name, detected: true }]);
    managedToolIds.set([id]);
    activeToolId.set(id);
    const format = ["trae", "cursor"].includes(id) ? "toml" : id === "qoder" ? "jsonc" : "json";
    const config = source({ id: sourceId, tool_id: id, format });
    const fragment = (/** @type {string} */ command) => format === "toml"
      ? '[mcp_servers.browser-tools]\ncommand = "' + command + '"'
      : JSON.stringify({ command });
    apiMocks.listMcpConfigSources.mockResolvedValue([config]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...config,
      source_id: config.id,
      server: config.servers[0],
      content: fragment("npx"),
      revision: "first-revision",
    });
    apiMocks.saveMcpServerConfigFragment
      .mockResolvedValueOnce({ revision: "second-revision", content: fragment("saved-by-backend") })
      .mockResolvedValueOnce({ revision: "third-revision" });
    render(McpPanel, { view: "tool" });
    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    for (const [command, revision] of [["node", "first-revision"], ["python3", "second-revision"]]) {
      await user.click(await screen.findByRole("button", { name: /Edit/ }));
      const content = fragment(command);
      await replaceSourceEditorText(user, content);
      await user.click(screen.getByRole("button", { name: "Save" }));
      await screen.findByText("Configuration saved");
      expect(apiMocks.saveMcpServerConfigFragment).toHaveBeenLastCalledWith(
        id, config.id, "browser-tools", content, revision,
      );
      if (command === "node") {
        await waitFor(() => expect(document.body.textContent).toContain("saved-by-backend"));
      }
    }
  });

  it("opens same-name DSH declarations by source and saves only the selected patch", async () => {
    const user = userEvent.setup();
    tools.set([{ id: "deepseek-harness", name: "DeepSeek Harness", detected: true }]);
    managedToolIds.set(["deepseek-harness"]);
    activeToolId.set("deepseek-harness");
    const desktop = source({ id: "dsh-mcp-desktop", label: "Desktop profile", format: "yaml", editable: true, has_warnings: true });
    const overlay = source({ id: "dsh-mcp-home", label: "User override", format: "yaml", editable: true });
    apiMocks.listMcpConfigSources.mockResolvedValue([desktop, overlay]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...overlay, source_id: overlay.id, server: overlay.servers[0], content: "serverName: browser-tools\ntransport: stdio\ncommand: python3", revision: "overlay-revision",
    });
    apiMocks.saveMcpServerConfigFragment.mockResolvedValueOnce({ revision: "saved" });
    render(McpPanel, { view: "tool" });
    expect(await screen.findByText(/Desktop profile contains unreadable/)).toBeVisible();
    expect(screen.getAllByRole("button", { name: /browser-tools/ })).toHaveLength(2);
    await user.click(openerOf(/^Source: User override/));
    await waitFor(() => expect(apiMocks.readMcpServerConfigFragment).toHaveBeenCalledWith(
      "deepseek-harness", overlay.id, "browser-tools",
    ));
    await user.click(await screen.findByRole("button", { name: /Edit/ }));
    const content = "serverName: browser-tools\ntransport: stdio\ncommand: node";
    await replaceSourceEditorText(user, content);
    await user.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByText("Configuration saved");
    expect(apiMocks.saveMcpServerConfigFragment).toHaveBeenCalledWith(
      "deepseek-harness", overlay.id, "browser-tools", content, "overlay-revision",
    );
  });

  it("omits activation labels on entry cards while preserving native fields in the opened fragment", async () => {
    const user = userEvent.setup();
    const disabledSource = source({
      id: "disabled-mcp",
      label: "Disabled MCP",
      path: "/Users/visual/.codex/disabled.toml",
      servers: [
        {
          ...source().servers[0],
          name: "disabled-tools",
          enabled: false,
          activation_state: "disabled",
        },
      ],
    });
    const unknownSource = source({
      id: "unknown-mcp",
      label: "Unknown MCP",
      path: "/Users/visual/.codex/unknown.json",
      format: "json",
      servers: [
        {
          ...source().servers[0],
          name: "unknown-tools",
          activation_state: "unknown",
        },
      ],
    });
    apiMocks.listMcpConfigSources.mockResolvedValue([
      source(),
      disabledSource,
      unknownSource,
    ]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...source(),
      label: "browser-tools",
      server_name: "browser-tools",
      source_id: "mcp-config",
      server: source().servers[0],
      content: "command = \"npx\"\ndisabled = true",
    });

    render(McpPanel, { view: "tool" });

    await screen.findByText("browser-tools");
    expect(screen.queryByText("Enabled")).not.toBeInTheDocument();
    expect(screen.queryByText("Not enabled")).not.toBeInTheDocument();
    expect(screen.queryByText("Unknown")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /browser-tools/ }));
    expect(await screen.findByRole("textbox")).toHaveTextContent("disabled = true");
    await screen.findByRole("button", { name: "Edit" });
    await user.click(screen.getByRole("button", { name: "Edit" }));

    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    expect(screen.queryByText(/may contain credentials/)).not.toBeInTheDocument();
    expect(apiMocks.readMcpServerConfigFragment).toHaveBeenCalledWith("codex", "mcp-config", "browser-tools");
  });

  it("keeps the editor open when saving invalid MCP configuration text fails", async () => {
    const user = userEvent.setup();
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...source(),
      label: "browser-tools",
      server_name: "browser-tools",
      source_id: "mcp-config",
      server: source().servers[0],
      content: "command = \"npx\"",
    });
    apiMocks.saveMcpServerConfigFragment.mockRejectedValue(new Error("Invalid TOML"));

    render(McpPanel, { view: "tool" });

    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    await screen.findByRole("button", { name: /Edit/ });
    await user.click(screen.getByRole("button", { name: /Edit/ }));
    await replaceSourceEditorText(user, "[mcp_servers.browser-tools");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await screen.findByText("Error: Invalid TOML");
    expect(screen.queryByText("Configuration saved")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  });

  it("cancels editing and restores the opened content", async () => {
    const user = userEvent.setup();
    apiMocks.listMcpConfigSources.mockResolvedValue([source()]);
    apiMocks.readMcpServerConfigFragment.mockResolvedValue({
      ...source(),
      label: "browser-tools",
      server_name: "browser-tools",
      source_id: "mcp-config",
      server: source().servers[0],
      content: "command = \"npx\"",
    });

    render(McpPanel, { view: "tool" });

    await user.click(await screen.findByRole("button", { name: /browser-tools/ }));
    await screen.findByRole("button", { name: /Edit/ });
    await user.click(screen.getByRole("button", { name: /Edit/ }));
    await replaceSourceEditorText(user, "changed");
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.getByRole("textbox")).toHaveTextContent("command = \"npx\"");
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    expect(apiMocks.saveMcpServerConfigFragment).not.toHaveBeenCalled();
  });

  it("keeps managed tools visible when MCP support is undeclared", async () => {
    tools.set([{
      id: "dev_tool",
      name: "Dev Tool",
      detected: true,
      capabilities: [],
    }]);
    managedToolIds.set(["dev_tool"]);
    activeToolId.set("dev_tool");
    apiMocks.listMcpConfigSources.mockResolvedValue([]);

    render(McpPanel, { view: "tool" });

    await screen.findByRole("button", { name: /Dev Tool/ });
    await screen.findByText("This agent does not support MCP configuration");
    expect(apiMocks.listMcpConfigSources).toHaveBeenCalledWith("dev_tool");
  });

  it("shows loading while MCP sources are pending", async () => {
    apiMocks.listMcpConfigSources.mockReturnValue(new Promise(() => {}));

    render(McpPanel, { view: "tool" });

    await waitFor(() => {
      expect(screen.getByText("Loading…")).toBeInTheDocument();
    });
  });
});
