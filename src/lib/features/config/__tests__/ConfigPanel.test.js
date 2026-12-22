import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const apiMocks = vi.hoisted(() => ({
  listConfigFiles: vi.fn(),
  readConfigFile: vi.fn(),
  saveConfigFile: vi.fn(),
}));

vi.mock("$lib/features/config/api/config.js", () => apiMocks);
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import ConfigPanel from "$lib/features/config/components/ConfigPanel.svelte";
import { activeToolId, managedToolIds, tools } from "$lib/features/tools/index.js";
import {
  modulePerformanceSummaries,
  setModulePerformanceDiagnosticsEnabledState,
} from "$lib/shared/diagnostics/modulePerformance.js";
import { setDiscardPrompt } from "$lib/shared/unsavedChanges.js";
import { locale } from "$lib/shared/i18n/index.js";

/**
 * @param {import("@testing-library/user-event").UserEvent} user
 * @param {string} text
 */
async function replaceSourceEditorText(user, text) {
  const editor = screen.getByRole("textbox");
  await user.click(editor);
  await user.keyboard("{Control>}a{/Control}");
  await user.paste(text);
  return editor;
}

/** @param {ParentNode} container */
function sourceEditorLineNumbers(container = document) {
  return [...container.querySelectorAll(".cm-lineNumbers .cm-gutterElement")]
    .filter((node) => !node.getAttribute("style")?.includes("visibility: hidden"))
    .map((node) => node.textContent);
}

const writableFile = {
  id: "settings",
  label: "Settings",
  path: "/Users/visual/.claude/settings.json",
  format: "json",
  access: "writable",
  editable: true,
  exists: true,
  size_bytes: 18,
  modified_unix: 1_700_000_000,
};

const missingFile = {
  id: "missing",
  label: "Missing Settings",
  path: "/tmp/missing.json",
  format: "json",
  access: "writable",
  editable: false,
  exists: false,
  size_bytes: null,
  modified_unix: null,
};

const readOnlyFile = {
  id: "readonly",
  label: "Read Only Settings",
  path: "/tmp/readonly.json",
  format: "json",
  access: "read_only",
  editable: false,
  exists: true,
  size_bytes: 2,
  modified_unix: 1_700_000_002,
};

const unknownFile = {
  id: "unknown",
  label: "Unknown Settings",
  path: "/tmp/unknown.json",
  format: "json",
  access: "unknown",
  editable: false,
  exists: true,
  size_bytes: 2,
  modified_unix: null,
};

const unsupportedFile = {
  id: "unsupported",
  label: "Unsupported Settings",
  path: "/tmp/unsupported.json",
  format: "json",
  access: "unsupported",
  editable: false,
  exists: true,
  size_bytes: 2,
  modified_unix: null,
};

function configureTool() {
  tools.set([{
    id: "codex",
    name: "Codex",
    detected: true,
    capabilities: [{ kind: "ordinary_config", access: "writable" }],
  }]);
  managedToolIds.set(["codex"]);
  activeToolId.set("codex");
}

describe("ConfigPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    locale.set("en");
    setModulePerformanceDiagnosticsEnabledState(false);
    configureTool();
    apiMocks.listConfigFiles.mockResolvedValue([writableFile, missingFile]);
    apiMocks.readConfigFile.mockResolvedValue({
      ...writableFile,
      content: "{\n  \"model\": \"gpt\"\n}",
    });
    apiMocks.saveConfigFile.mockResolvedValue({
      backup_path: "/tmp/backup/settings.json",
      size_bytes: 24,
      modified_unix: 1_700_000_001,
    });
  });

  afterEach(() => {
    cleanup();
    tools.set([]);
    managedToolIds.set([]);
    activeToolId.set(null);
  });

  it("shows OpenCode load order and opens the chosen original file", async () => {
    tools.set([{ id: "opencode", name: "OpenCode", detected: true, capabilities: [{ kind: "ordinary_config", access: "writable" }] }]);
    managedToolIds.set(["opencode"]);
    activeToolId.set("opencode");
    const files = ["config.json", "opencode.json", "opencode.jsonc"].map((label, index) => ({
      ...writableFile, id: String(index), label, path: `/test/${label}`, format: "jsonc",
    }));
    files.push({ ...files[0], id: "opencode-cli", label: "V2 · cli.json", path: "/test/cli.json" });
    apiMocks.listConfigFiles.mockResolvedValue(files);
    apiMocks.readConfigFile.mockResolvedValue({ ...files[1], content: "{}" });
    render(ConfigPanel);
    expect(await screen.findByText(/config.json → opencode.json → opencode.jsonc/)).toBeInTheDocument();
    expect(screen.getByText("V2 · cli.json")).toBeInTheDocument();
    expect(screen.queryByText(/opencode.jsonc →/)).not.toBeInTheDocument();
    await fireEvent.click(screen.getByText("opencode.json"));
    expect(apiMocks.readConfigFile).toHaveBeenCalledWith("opencode", "1");
  });

  it.each(["qoder", "qoder-cn"])("shows one %s shared settings file alongside IDE settings", async id => {
    tools.set([{ id, name: id, detected: true, presence_cli_detected: false }]);
    managedToolIds.set([id]);
    activeToolId.set(id);
    const app = { ...writableFile, id: "ordinary-settings", path: "/home/." + id + "/settings.json" };
    const ide = { ...writableFile, id: "ide-settings", path: "/home/User/settings.json" };
    apiMocks.listConfigFiles.mockResolvedValue([app, { ...app, id: "alias" }, ide]);
    apiMocks.readConfigFile.mockResolvedValue({ ...app, content: "{}" });
    render(ConfigPanel);
    const card = await screen.findByRole("button", { name: /settings.json.*APP \/ CLI/ });
    expect(screen.getAllByText("settings.json")).toHaveLength(2);
    expect(screen.getByText("IDE")).toBeVisible();
    await fireEvent.click(card);
    expect(apiMocks.readConfigFile).toHaveBeenCalledWith(id, "ordinary-settings");
    expect(await screen.findByText("APP / CLI")).toBeVisible();
  });

  it("hides the client marker on a sole Antigravity file even if registered twice", async () => {
    tools.set([{ id: "antigravity-2", name: "Antigravity", detected: true }]);
    managedToolIds.set(["antigravity-2"]);
    activeToolId.set("antigravity-2");
    const file = { ...writableFile, id: "cli-settings", path: "/test/cli/settings.json", label: "CLI · settings.json" };
    apiMocks.listConfigFiles.mockResolvedValue([file, { ...file, id: "ide-settings" }]);
    apiMocks.readConfigFile.mockResolvedValue({ ...file, content: "{}" });
    render(ConfigPanel);
    expect(await screen.findByText("settings.json")).toBeVisible();
    expect(screen.queryByText(/^(IDE|CLI)$/)).toBeNull();
    expect(apiMocks.readConfigFile).toHaveBeenCalledTimes(1);
  });

  it("shows registered configuration file cards without raw content", async () => {
    const { container } = render(ConfigPanel);

    await screen.findByText("settings.json");
    expect(screen.getByRole("heading", { name: "Config" })).toBeInTheDocument();
    expect(container.querySelector(".view-fixed-header .view-header")).not.toBeNull();
    expect(container.querySelector(".view-pinned-toolbar .tool-selector-capsule")).not.toBeNull();
    expect(container.querySelector(".config-tabs")).toBeNull();
    expect(screen.queryByLabelText("Module performance diagnostics")).not.toBeInTheDocument();
    expect(get(modulePerformanceSummaries)).toEqual({});
    expect(screen.getByRole("button", { name: "Codex" })).toHaveClass("tool-selector-capsule__segment", "is-active");
    expect(screen.getByRole("button", { name: "Codex" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("missing.json")).toBeInTheDocument();
    expect(screen.getByText("Editable")).toBeInTheDocument();
    expect(screen.getByText("Missing")).toBeInTheDocument();
    expect(screen.queryByText(/\"model\"/)).not.toBeInTheDocument();
    expect(apiMocks.listConfigFiles).toHaveBeenCalledWith("codex");
  });

  it("filters registered configuration cards from the page header without scanning content first", async () => {
    const user = userEvent.setup();
    const { container } = render(ConfigPanel);

    await screen.findByText("settings.json");
    expect(screen.getByText("missing.json")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Search" }));
    await fireEvent.input(screen.getByPlaceholderText("Search registered configuration files"), {
      target: { value: "claude" },
    });
    expect(container.querySelector(".view-fixed-header")).not.toHaveClass("view-fixed-header--search-popover");
    expect(screen.queryByRole("region", { name: "Module search results" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^settings\.json\b/ })).toBeInTheDocument();
    expect(screen.queryByText("missing.json")).not.toBeInTheDocument();
    expect(apiMocks.readConfigFile).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: /^settings\.json\b/ }));

    await waitFor(() => {
      expect(apiMocks.readConfigFile).toHaveBeenCalledWith("codex", "settings");
    });
  });

  it("opens a single registered configuration file directly", async () => {
    apiMocks.listConfigFiles.mockResolvedValueOnce([writableFile]);
    const { container } = render(ConfigPanel);

    await screen.findByRole("textbox");
    expect(screen.queryByRole("button", { name: /^settings\.json\b/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Back to list" })).not.toBeInTheDocument();
    expect(screen.getByRole("textbox")).toHaveTextContent("\"model\"");
    expect(container.querySelector(".file-viewer-title")?.textContent).toBe("settings.json");
    expect(container.querySelector(".file-viewer-subtitle")?.textContent).toBe("~/.claude/settings.json");
    expect(container.querySelector(".file-viewer-shell")).toHaveClass("variant-single-file");
    expect(container.querySelector(".file-viewer-navigation")).toBeNull();
    expect(container.querySelector(".content-editor")).toHaveClass("unframed");
  });

  it.each(["list", "read"])("ignores a previous tool's late %s after switching to a missing file", async phase => {
    tools.set([{ id: "codex", name: "Codex", detected: true }, { id: "github-copilot", name: "GitHub Copilot", detected: true }]);
    managedToolIds.set(["codex", "github-copilot"]);
    let finish = () => {};
    const slowResponse = new Promise(resolve => {
      finish = () => resolve(phase === "list" ? [writableFile] : { ...writableFile, content: "{}" });
    });
    apiMocks.listConfigFiles.mockResolvedValueOnce(phase === "list" ? slowResponse : [writableFile])
      .mockResolvedValueOnce([missingFile]);
    if (phase === "read") apiMocks.readConfigFile.mockResolvedValueOnce(slowResponse);
    render(ConfigPanel);
    const pending = phase === "list" ? apiMocks.listConfigFiles : apiMocks.readConfigFile;
    await waitFor(() => expect(pending).toHaveBeenCalledTimes(1));
    activeToolId.set("github-copilot");
    await screen.findByText("This configuration file is missing");

    finish();
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(screen.getByText("/tmp/missing.json")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Back to list" })).toBeNull();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(apiMocks.readConfigFile).toHaveBeenCalledTimes(phase === "list" ? 0 : 1);
  });

  it("opens an existing file and cancels editing without saving", async () => {
    const user = userEvent.setup();
    const { container } = render(ConfigPanel);

    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    expect(await screen.findByRole("textbox")).toHaveTextContent("\"model\"");
    expect(screen.getByRole("textbox")).toHaveTextContent("\"gpt\"");
    expect(sourceEditorLineNumbers(container)).toEqual(["1", "2", "3"]);
    expect(container.querySelector(".content-line-numbers")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Edit" }));
    expect(screen.getByRole("textbox")).toHaveAttribute("contenteditable", "true");
    expect(container.querySelector(".file-viewer-badge")).toBeNull();
    expect(container.querySelector(".file-viewer-mode")?.textContent).toBe("EDITING");
    await replaceSourceEditorText(user, "{}");
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(apiMocks.readConfigFile).toHaveBeenCalledWith("codex", "settings");
    expect(apiMocks.saveConfigFile).not.toHaveBeenCalled();
    expect(screen.getByRole("textbox")).toHaveAttribute("contenteditable", "false");
    expect(screen.getByRole("textbox")).toHaveTextContent("\"model\"");
  });

  it("asks before a tool switch or going back drops a draft", async () => {
    tools.set([{ id: "codex", name: "Codex", detected: true }, { id: "claude-code", name: "Claude Code", detected: true }]);
    managedToolIds.set(["codex", "claude-code"]);
    const ask = vi.fn().mockResolvedValue(false);
    setDiscardPrompt(ask);
    const user = userEvent.setup();
    render(ConfigPanel);
    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "{\"draft\":1}");
    expect(screen.getByRole("button", { name: "Refresh" })).toBeDisabled();

    await user.click(screen.getByRole("button", { name: "Claude Code" }));
    await user.click(screen.getByRole("button", { name: "Back to list" }));
    expect(ask).toHaveBeenCalledTimes(2);
    expect(get(activeToolId)).toBe("codex");
    expect(screen.getByRole("textbox")).toHaveTextContent("draft");

    ask.mockResolvedValue(true);
    await user.click(screen.getByRole("button", { name: "Claude Code" }));
    await waitFor(() => expect(get(activeToolId)).toBe("claude-code"));
    setDiscardPrompt(null);
  });

  it("rereads the open file on refresh", async () => {
    const user = userEvent.setup();
    render(ConfigPanel);
    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("gpt"));
    apiMocks.readConfigFile.mockResolvedValue({ ...writableFile, content: "{\"outside\":1}" });
    await user.click(screen.getByRole("button", { name: "Refresh" }));
    await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("outside"));
  });

  it("does not report a saved file as failed when only the list refresh fails", async () => {
    const user = userEvent.setup();
    render(ConfigPanel);
    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "{}");
    apiMocks.listConfigFiles.mockRejectedValue(new Error("list failed"));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.getByRole("textbox")).toHaveAttribute("contenteditable", "false"));
    expect(screen.queryByText(/list failed/)).toBeNull();
    expect(screen.getByRole("textbox")).toHaveTextContent("{}");
  });

  it("searches the visible draft of the open configuration file", async () => {
    const user = userEvent.setup();
    render(ConfigPanel);

    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "{\n  \"draftNeedle\": true,\n  \"copy\": \"draftNeedle\"\n}");
    await user.click(screen.getByRole("button", { name: "Search" }));
    await fireEvent.input(screen.getByPlaceholderText("Search current content"), {
      target: { value: "draftNeedle" },
    });

    expect(screen.queryByRole("region", { name: "Module search results" })).not.toBeInTheDocument();
    expect(screen.getByText("1/2")).toBeInTheDocument();
    await waitFor(() => {
      expect(document.querySelector(".cm-searchMatch")).not.toBeNull();
    });
    await user.click(screen.getByRole("button", { name: "Next match" }));
    expect(screen.getByText("2/2")).toBeInTheDocument();
    expect(
      screen.getAllByRole("textbox").some((textbox) => textbox.textContent?.includes("draftNeedle")),
    ).toBe(true);
    expect(apiMocks.saveConfigFile).not.toHaveBeenCalled();
  });

  it("opens a missing Copilot settings file directly with its path and no list navigation", async () => {
    locale.set("zh");
    tools.set([{ id: "github-copilot", name: "GitHub Copilot", detected: true }]);
    managedToolIds.set(["github-copilot"]);
    activeToolId.set("github-copilot");
    const file = { ...missingFile, id: "ordinary-settings", path: "/Users/visual/.copilot/settings.json" };
    apiMocks.listConfigFiles.mockResolvedValueOnce([file]);
    render(ConfigPanel);

    await screen.findByText("此配置文件不存在");
    expect(screen.getByText("settings.json")).toBeVisible();
    expect(screen.getByText("~/.copilot/settings.json")).toBeVisible();
    expect(screen.queryByRole("button", { name: "返回列表" })).toBeNull();
    expect(screen.queryByRole("button", { name: "编辑" })).toBeNull();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(apiMocks.readConfigFile).not.toHaveBeenCalled();
  });

  it("keeps the single-file header on a failed read without showing a back or edit button", async () => {
    apiMocks.listConfigFiles.mockResolvedValueOnce([writableFile]);
    apiMocks.readConfigFile.mockRejectedValueOnce("Permission denied");
    render(ConfigPanel);

    await screen.findByText("This configuration file could not be opened");
    expect(screen.getByText("Permission denied")).toBeVisible();
    expect(screen.getByText("settings.json")).toBeVisible();
    expect(screen.getByText("~/.claude/settings.json")).toBeVisible();
    expect(screen.queryByRole("button", { name: "Back to list" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("uses the same header navigation for missing and readable files from a list", async () => {
    const user = userEvent.setup();
    render(ConfigPanel);

    await user.click(await screen.findByRole("button", { name: /missing\.json/ }));

    await screen.findByText("This configuration file is missing");
    expect(screen.getByText("missing.json")).toBeVisible();
    expect(screen.getByText("/tmp/missing.json")).toBeVisible();
    expect(apiMocks.readConfigFile).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
    const back = screen.getByRole("button", { name: "Back to list" });
    expect(back.closest(".file-viewer-titlebar")).toContainElement(screen.getByText("missing.json"));
    await user.click(back);

    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    await screen.findByRole("textbox");
    const backFromEditor = screen.getByRole("button", { name: "Back to list" });
    expect(backFromEditor.closest(".file-viewer-titlebar")).toContainElement(screen.getByText("settings.json"));
    await user.click(backFromEditor);
    expect(await screen.findByRole("button", { name: /missing\.json/ })).toBeVisible();
  });

  it("shows read-only, unknown, and unsupported states without edit actions", async () => {
    const user = userEvent.setup();
    apiMocks.listConfigFiles.mockResolvedValueOnce([readOnlyFile, unknownFile, unsupportedFile]);
    apiMocks.readConfigFile.mockResolvedValueOnce({
      ...readOnlyFile,
      content: "{}",
    });
    render(ConfigPanel);

    await screen.findByText("Read-only");
    expect(screen.getByText("Unknown support")).toBeInTheDocument();
    expect(screen.getByText("Unsupported")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /^readonly\.json\b/ }));

    await screen.findByRole("textbox");
    expect(apiMocks.readConfigFile).toHaveBeenCalledWith("codex", "readonly");
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
    expect(screen.queryByText("1 lines")).not.toBeInTheDocument();
  });

  it("keeps the OpenCode revision across saves and reloads a conflict only after cancel", async () => {
    const user = userEvent.setup();
    tools.set([{ id: "opencode", name: "OpenCode", detected: true }]);
    managedToolIds.set(["opencode"]);
    activeToolId.set("opencode");
    const file = { ...writableFile, id: "ordinary-config", path: "/test/opencode.jsonc", format: "jsonc" };
    apiMocks.listConfigFiles.mockResolvedValue([file]);
    apiMocks.readConfigFile
      .mockResolvedValueOnce({ ...file, content: "{}", revision: "first" })
      .mockResolvedValueOnce({ ...file, content: '{"model":"external"}', revision: "external" });
    apiMocks.saveConfigFile.mockResolvedValueOnce({ revision: "second" }).mockRejectedValueOnce("configuration_changed");
    render(ConfigPanel);
    for (const [model, revision] of [["saved", "first"], ["draft", "second"]]) {
      await user.click(await screen.findByRole("button", { name: "Edit" }));
      const content = JSON.stringify({ model });
      await replaceSourceEditorText(user, content);
      await user.click(screen.getByRole("button", { name: "Save" }));
      expect(apiMocks.saveConfigFile).toHaveBeenLastCalledWith("opencode", file.id, content, revision);
    }
    await screen.findByText(/Your draft is still here/);
    expect(screen.getByRole("textbox")).toHaveTextContent("draft");
    expect(apiMocks.readConfigFile).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.getByRole("textbox")).toHaveTextContent("external"));
    expect(apiMocks.readConfigFile).toHaveBeenCalledTimes(2);
  });

  it("shows validation errors returned by save", async () => {
    const user = userEvent.setup();
    apiMocks.saveConfigFile.mockRejectedValueOnce("Invalid JSON: expected value");
    render(ConfigPanel);

    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "{invalid");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await screen.findByText("Invalid JSON: expected value");
  });

  it("shows list loading errors as the primary shared error state", async () => {
    apiMocks.listConfigFiles.mockRejectedValueOnce("List failed");
    render(ConfigPanel);

    await screen.findByText("List failed");
    expect(screen.getByRole("status")).toHaveTextContent("List failed");
    expect(screen.queryByText("No registered configuration files")).not.toBeInTheDocument();
  });

  it("keeps read failures out of edit mode", async () => {
    const user = userEvent.setup();
    apiMocks.readConfigFile.mockRejectedValueOnce("Failed to read file");
    render(ConfigPanel);

    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));

    await screen.findByText("Failed to read file");
    await screen.findByText("This configuration file could not be opened");
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to list" }));
    await screen.findByRole("button", { name: /^settings\.json\b/ });
    expect(apiMocks.listConfigFiles).toHaveBeenCalledTimes(2);
  });

  it("saves valid edits and reloads file metadata", async () => {
    const user = userEvent.setup();
    render(ConfigPanel);

    await user.click(await screen.findByRole("button", { name: /^settings\.json\b/ }));
    await user.click(screen.getByRole("button", { name: "Edit" }));
    await replaceSourceEditorText(user, "{}");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await screen.findByText("Saved");
    expect(apiMocks.saveConfigFile).toHaveBeenCalledWith("codex", "settings", "{}", undefined);
    expect(apiMocks.listConfigFiles).toHaveBeenCalledTimes(2);
  });
});
