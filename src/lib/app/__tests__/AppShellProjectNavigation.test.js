// @ts-nocheck
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const settingsMocks = vi.hoisted(() => ({
  getDamagedConfigCopy: vi.fn(),
  sendUsageCount: vi.fn(),
  getLanguage: vi.fn(),
  getModulePerformanceDiagnosticsEnabled: vi.fn(),
  getTheme: vi.fn(),
  isInitialized: vi.fn(),
  loadUiScale: vi.fn(),
  changeUiScale: vi.fn(),
  stepUiScale: vi.fn(),
}));

const toolApiMocks = vi.hoisted(() => ({
  getHandledNewToolIds: vi.fn(),
  getManagedTools: vi.fn(),
  loadTools: vi.fn(),
  setHandledNewToolIds: vi.fn(),
  setManagedTools: vi.fn(),
}));

const skillInventoryMocks = vi.hoisted(() => ({
  DEFAULT_SKILL_INVENTORY_TTL_MS: 60_000,
  prewarmSkillInventory: vi.fn(),
  invalidateSkillInventory: vi.fn(),
}));

const outsideMocks = vi.hoisted(() => ({ lastOutsideChange: vi.fn() }));
vi.mock("$lib/shared/api/outsideChange.js", () => outsideMocks);

const appUpdateMocks = vi.hoisted(() => ({
  loadAppUpdateState: vi.fn(),
  runAppUpdateCheck: vi.fn(),
}));

vi.mock("$lib/features/settings/index.js", () => settingsMocks);
vi.mock("$lib/features/tools/index.js", async () => {
  const { derived, writable } = await import("svelte/store");
  const tools = writable([]);
  const activeToolId = writable(null);
  const activeView = writable("dashboard");
  const detectedTools = derived(tools, ($tools) => $tools.filter((tool) => tool.detected));
  const managedToolIds = writable([]);
  const managedTools = derived(
    [detectedTools, managedToolIds],
    ([$detectedTools, $managedToolIds]) => $detectedTools.filter((tool) => $managedToolIds.includes(tool.id))
  );

  return {
    ...toolApiMocks,
    tools,
    activeToolId,
    activeView,
    detectedTools,
    managedTools,
    managedToolIds,
    appInitialized: writable(true),
    pendingSubTab: writable(null),
    theme: writable("system"),
  };
});
vi.mock("$lib/features/skills/queries/skillInventoryQuery.js", () => skillInventoryMocks);
vi.mock("$lib/features/appUpdates/index.js", async () => {
  const { derived, get, writable } = await import("svelte/store");
  const defaultState = {
    status: "idle",
    channel: "stable",
    canCheck: true,
    source: null,
    currentVersion: "0.1.0",
    availableUpdate: null,
    lastStartupCheckAt: null,
    lastSuccessfulCheckAt: null,
    lastFailureAt: null,
    lastFailureSummary: null,
  };
  const appUpdateState = writable(defaultState);
  const appUpdateAvailable = derived(
    appUpdateState,
    ($state) => Boolean($state?.availableUpdate?.version),
  );
  appUpdateMocks.loadAppUpdateState.mockImplementation(async () => get(appUpdateState));
  appUpdateMocks.runAppUpdateCheck.mockImplementation(async () => get(appUpdateState));
  return {
    UpdatePrompt: () => {},
    appUpdateAvailable,
    appUpdateState,
    loadAppUpdateState: appUpdateMocks.loadAppUpdateState,
    runAppUpdateCheck: appUpdateMocks.runAppUpdateCheck,
  };
});
vi.mock("$lib/features/dashboard/components/Dashboard.svelte", async () => {
  const mod = await import("../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/features/rules/components/RulesModule.svelte", async () => {
  const mod = await import("../../../test/stubs/RefreshableStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/features/skills/components/SkillsModule.svelte", async () => {
  const mod = await import("../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/features/mcp/components/McpPanel.svelte", async () => {
  const mod = await import("../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/features/settings/components/SettingsModule.svelte", async () => {
  const mod = await import("../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/dev/components/DesignPreview.svelte", async () => {
  const mod = await import("../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/shared/components/ConfirmDialog.svelte", async () => {
  const mod = await import("../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import AppShell from "$lib/app/AppShell.svelte";
import { appUpdateState } from "$lib/features/appUpdates/index.js";
import { activeView, tools } from "$lib/features/tools/index.js";
import { setModulePerformanceDiagnosticsEnabledState } from "$lib/shared/diagnostics/modulePerformance.js";
import { locale } from "$lib/shared/i18n/index.js";
import { holdUnsavedChanges, setDiscardPrompt } from "$lib/shared/unsavedChanges.js";

function installLocalStorageStub(seed = {}) {
  const storage = new Map(Object.entries(seed));
  vi.stubGlobal("localStorage", {
    getItem: vi.fn((key) => storage.has(key) ? storage.get(key) : null),
    setItem: vi.fn((key, value) => storage.set(key, String(value))),
  });
  return storage;
}

async function flushMicrotasks(cycles = 8) {
  for (let i = 0; i < cycles; i += 1) {
    await Promise.resolve();
  }
}

describe("AppShell primary navigation", () => {
  function defaultAppUpdateState(overrides = {}) {
    return {
      status: "idle",
      channel: "stable",
      canCheck: true,
      source: null,
      currentVersion: "0.1.0",
      availableUpdate: null,
      lastStartupCheckAt: null,
      lastSuccessfulCheckAt: null,
      lastFailureAt: null,
      lastFailureSummary: null,
      ...overrides,
    };
  }

  beforeEach(() => {
    installLocalStorageStub({
      "modus.sidebar.collapsed": "false",
      "modus.sidebar.width": "200",
    });
    locale.set("en");
    activeView.set("dashboard");
    tools.set([]);
    setModulePerformanceDiagnosticsEnabledState(false);
    settingsMocks.getLanguage.mockResolvedValue("en");
    settingsMocks.getModulePerformanceDiagnosticsEnabled.mockResolvedValue(false);
    settingsMocks.getTheme.mockResolvedValue("system");
    settingsMocks.isInitialized.mockResolvedValue(true);
    settingsMocks.getDamagedConfigCopy.mockResolvedValue(null);
    settingsMocks.sendUsageCount.mockResolvedValue(undefined);
    settingsMocks.loadUiScale.mockResolvedValue(undefined);
    settingsMocks.changeUiScale.mockResolvedValue(undefined);
    settingsMocks.stepUiScale.mockResolvedValue(undefined);
    outsideMocks.lastOutsideChange.mockResolvedValue("");
    toolApiMocks.getManagedTools.mockResolvedValue([]);
    toolApiMocks.getHandledNewToolIds.mockResolvedValue([]);
    toolApiMocks.loadTools.mockResolvedValue(undefined);
    toolApiMocks.setManagedTools.mockResolvedValue(undefined);
    toolApiMocks.setHandledNewToolIds.mockResolvedValue(undefined);
    skillInventoryMocks.prewarmSkillInventory.mockResolvedValue(null);
    appUpdateState.set(defaultAppUpdateState());
  });

  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    vi.clearAllMocks();
    vi.restoreAllMocks();
  });

  it("omits Project navigation and redirects stale Project state", async () => {
    activeView.set("project");
    render(AppShell);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Home" })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Project" })).not.toBeInTheDocument();
    });

    await waitFor(() => {
      expect(get(activeView)).toBe("dashboard");
    });
  });

  it("drops the accent from window chrome while the window is unfocused", async () => {
    const { container } = render(AppShell);
    const shell = container.querySelector(".app");

    await fireEvent.blur(window);
    expect(shell).toHaveClass("window-inactive");
    await fireEvent.focus(window);
    expect(shell).not.toHaveClass("window-inactive");
  });

  it("separates the toolbar only while the page's own scroller has moved", async () => {
    const { container } = render(AppShell);
    const main = container.querySelector(".main");
    // Page modules are stubbed here, so provide the shared scroller they render.
    const page = main.querySelector(".content").appendChild(document.createElement("div"));
    page.className = "view-scroll-content";
    const nested = page.appendChild(document.createElement("div"));

    nested.scrollTop = 40;
    await fireEvent.scroll(nested);
    expect(main).not.toHaveClass("content-scrolled");
    page.scrollTop = 40;
    await fireEvent.scroll(page);
    expect(main).toHaveClass("content-scrolled");
    page.scrollTop = 0;
    await fireEvent.scroll(page);
    expect(main).not.toHaveClass("content-scrolled");
  });

  it("reads everything again after the command line changed something, but not under a draft", async () => {
    vi.useFakeTimers();
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    render(AppShell);
    await vi.advanceTimersByTimeAsync(2500);
    toolApiMocks.loadTools.mockClear();
    skillInventoryMocks.invalidateSkillInventory.mockClear();

    const release = holdUnsavedChanges(() => true);
    outsideMocks.lastOutsideChange.mockResolvedValue("1");
    await vi.advanceTimersByTimeAsync(4000);
    expect(toolApiMocks.loadTools).not.toHaveBeenCalled();

    release();
    await vi.advanceTimersByTimeAsync(4000);
    expect(toolApiMocks.loadTools).toHaveBeenCalledTimes(1);
    expect(skillInventoryMocks.invalidateSkillInventory).toHaveBeenCalledTimes(1);
  });

  it("prewarms Skill inventory once without polling while idle", async () => {
    vi.useFakeTimers();
    render(AppShell);
    await flushMicrotasks();
    await vi.advanceTimersByTimeAsync(1000);
    expect(skillInventoryMocks.prewarmSkillInventory).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(180_000);
    expect(skillInventoryMocks.prewarmSkillInventory).toHaveBeenCalledTimes(1);
  });

  it("checks for app updates after startup without blocking navigation", async () => {
    render(AppShell);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Home" })).toBeInTheDocument();
      expect(appUpdateMocks.loadAppUpdateState).toHaveBeenCalled();
    });
    await waitFor(() => {
      expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledWith("startup");
    }, { timeout: 2000 });
  });

  it("checks for app updates on window focus without duplicating rapid focus events", async () => {
    const nowSpy = vi.spyOn(Date, "now").mockReturnValue(1000);

    render(AppShell);

    await waitFor(() => {
      expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledWith("startup");
    }, { timeout: 2000 });

    appUpdateMocks.loadAppUpdateState.mockClear();
    appUpdateMocks.runAppUpdateCheck.mockClear();

    nowSpy.mockReturnValue(1000 + 60 * 60 * 1000 + 1);
    window.dispatchEvent(new Event("focus"));
    window.dispatchEvent(new Event("focus"));

    await waitFor(() => {
      expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledTimes(1);
    });
    expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledWith("startup");
  });

  it("keeps checking for app updates while the initialized app remains open", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(1000);

    render(AppShell);

    await flushMicrotasks();
    await vi.advanceTimersByTimeAsync(800);
    await flushMicrotasks();

    expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledTimes(1);
    expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledWith("startup");

    appUpdateMocks.loadAppUpdateState.mockClear();
    appUpdateMocks.runAppUpdateCheck.mockClear();

    await vi.advanceTimersByTimeAsync(60 * 60 * 1000);
    await flushMicrotasks();

    expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledTimes(1);
    expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledWith("startup");
  });

  it("skips automatic app update checks until the persisted startup interval is due", async () => {
    vi.useFakeTimers();
    const lastStartupCheckAt = "2026-06-08T00:00:00.000Z";
    vi.setSystemTime(new Date("2026-06-08T00:10:00.000Z"));
    appUpdateState.set(defaultAppUpdateState({ lastStartupCheckAt }));

    render(AppShell);

    await flushMicrotasks();
    await vi.advanceTimersByTimeAsync(800);
    await flushMicrotasks();

    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();

    window.dispatchEvent(new Event("focus"));
    await flushMicrotasks();
    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(45 * 60 * 1000);
    await flushMicrotasks();
    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(15 * 60 * 1000);
    await flushMicrotasks();
    expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledTimes(1);
  });

  it("waits a day after a successful automatic check", async () => {
    vi.useFakeTimers();
    const last = "2026-06-08T00:00:00.000Z";
    vi.setSystemTime(new Date("2026-06-08T02:00:00.000Z"));
    appUpdateState.set(defaultAppUpdateState({ lastStartupCheckAt: last, lastSuccessfulCheckAt: last }));

    render(AppShell);

    await flushMicrotasks();
    await vi.advanceTimersByTimeAsync(21 * 60 * 60 * 1000);
    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(75 * 60 * 1000);
    expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledWith("startup");
  });

  it("does not check for app updates by itself when automatic checks are off", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(1000);
    appUpdateState.set(defaultAppUpdateState({ autoCheck: false }));

    render(AppShell);

    await flushMicrotasks();
    await vi.advanceTimersByTimeAsync(2 * 60 * 60 * 1000);
    window.dispatchEvent(new Event("focus"));
    await flushMicrotasks();
    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();
  });

  it("does not run automatic app update checks before onboarding completes", async () => {
    vi.useFakeTimers();
    settingsMocks.isInitialized.mockResolvedValue(false);

    render(AppShell);

    await flushMicrotasks();
    await vi.advanceTimersByTimeAsync(800);
    await flushMicrotasks();

    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();
  });

  it("uses the current local update status before automatic app update checks", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(1000);

    render(AppShell);

    await flushMicrotasks();
    appUpdateState.set(defaultAppUpdateState({ status: "checking" }));

    await vi.advanceTimersByTimeAsync(800);
    await flushMicrotasks();
    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();

    window.dispatchEvent(new Event("focus"));
    await flushMicrotasks();
    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(60 * 60 * 1000);
    await flushMicrotasks();
    expect(appUpdateMocks.runAppUpdateCheck).not.toHaveBeenCalled();
  });

  it("shows a Settings navigation update tag when an app update is available", async () => {
    appUpdateState.set(defaultAppUpdateState({
      status: "available",
      availableUpdate: {
        version: "0.2.0",
        currentVersion: "0.1.0",
        channel: "stable",
        date: null,
        body: null,
      },
    }));

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByText("Update")).toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();
  });

  it("collapses the sidebar behind a toolbar restore control without changing the active section", async () => {
    const user = userEvent.setup();
    activeView.set("rules");

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Collapse sidebar" })).toBeInTheDocument();
    });

    const collapseToggle = screen.getByRole("button", { name: "Collapse sidebar" });
    expect(collapseToggle).toHaveClass("refresh-btn");
    expect(collapseToggle).not.toHaveAttribute("title");
    expect(document.querySelector(".app")?.getAttribute("style")).toContain("--current-sidebar-width: 200px");

    const sidebar = document.querySelector(".sidebar");
    expect(sidebar).not.toHaveClass("collapsed");
    expect(screen.getByRole("button", { name: "Rules" })).toHaveClass("active");

    await user.click(collapseToggle);

    expect(sidebar).toHaveClass("collapsed");
    expect(localStorage.getItem("modus.sidebar.collapsed")).toBe("true");
    expect(document.querySelector(".app")?.getAttribute("style")).toContain("--current-sidebar-width: 0px");
    expect(screen.queryByRole("button", { name: "Rules" })).not.toBeInTheDocument();
    expect(get(activeView)).toBe("rules");
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Settings" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Expand sidebar" }));

    expect(sidebar).not.toHaveClass("collapsed");
    expect(localStorage.getItem("modus.sidebar.collapsed")).toBe("false");
    expect(get(activeView)).toBe("rules");
    expect(screen.getByRole("button", { name: "Rules" })).toHaveClass("active");
  });

  it("routes the platform find shortcut to the active module search", async () => {
    activeView.set("rules");

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Run refresh" })).toBeInTheDocument();
    });

    const isMac = /Mac|iPhone|iPad|iPod/.test(navigator.platform);
    await fireEvent.keyDown(window, {
      key: "f",
      code: "KeyF",
      ctrlKey: !isMac,
      metaKey: isMac,
    });

    await waitFor(() => {
      expect(screen.getByLabelText("Stub module search")).toHaveFocus();
    });
  });

  it("switches pages and scales the interface from the keyboard", async () => {
    render(AppShell);
    await screen.findByRole("button", { name: "Home" });

    await fireEvent.keyDown(window, { key: "4", metaKey: true });
    await waitFor(() => expect(get(activeView)).toBe("skills"));
    await fireEvent.keyDown(window, { key: ",", metaKey: true });
    await waitFor(() => expect(get(activeView)).toBe("settings"));

    await fireEvent.keyDown(window, { key: "=", metaKey: true });
    await fireEvent.keyDown(window, { key: "-", metaKey: true });
    await fireEvent.keyDown(window, { key: "0", metaKey: true });
    expect(settingsMocks.stepUiScale.mock.calls).toEqual([[1], [-1]]);
    expect(settingsMocks.changeUiScale).toHaveBeenCalledWith("standard");
  });

  it("leaves the page alone while a dialog is open or a draft is unsaved", async () => {
    render(AppShell);
    await screen.findByRole("button", { name: "Home" });
    const dialog = document.createElement("div");
    dialog.setAttribute("aria-modal", "true");
    document.body.append(dialog);
    await fireEvent.keyDown(window, { key: "3", metaKey: true });
    await flushMicrotasks();
    expect(get(activeView)).toBe("dashboard");
    dialog.remove();

    const release = holdUnsavedChanges();
    setDiscardPrompt(async () => false);
    await fireEvent.keyDown(window, { key: "3", metaKey: true });
    await flushMicrotasks();
    expect(get(activeView)).toBe("dashboard");
    release();
    await fireEvent.keyDown(window, { key: "3", metaKey: true });
    await waitFor(() => expect(get(activeView)).toBe("rules"));
  });

  it("localizes the Skills sidebar item in Chinese", async () => {
    settingsMocks.getLanguage.mockResolvedValue("zh");
    activeView.set("skills");

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "技能" })).toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: "技能" })).toHaveClass("active");
    expect(screen.queryByRole("button", { name: "Skills" })).not.toBeInTheDocument();
  });

  it("keeps sidebar restore motion lateral by not animating top padding", () => {
    const source = readFileSync("src/lib/app/components/Sidebar.svelte", "utf8");

    expect(source).toContain("transition: width 0.42s cubic-bezier(0.22, 1, 0.36, 1);");
    expect(source).not.toContain("transition: width 0.42s cubic-bezier(0.22, 1, 0.36, 1), padding");
    expect(source).toContain(".sidebar.collapsed {\n    padding: 0;\n    overflow: visible;\n  }");
  });

  it("shows the primary config directory in first-run onboarding", async () => {
    settingsMocks.isInitialized.mockResolvedValue(false);
    toolApiMocks.getManagedTools.mockResolvedValue(["codex"]);
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/Users/leon/.codex",
        primary_config_dir: "/Users/leon/.codex",
      },
      {
        id: "trae-cn",
        name: "TRAE CN",
        detected: true,
        config_dir: "/Users/leon/.trae-cn",
        primary_config_dir: "/Users/leon/.trae-cn",
      },
    ]);

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByText("Choose agents to manage")).toBeInTheDocument();
    });
    expect(screen.getByText("TRAE CN")).toBeInTheDocument();
    expect(screen.getByText("/Users/leon/.trae-cn")).toBeInTheDocument();
  });

  it("counts a use when the window opens in front or gets focus, not in the background", async () => {
    const focus = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    const view = render(AppShell);
    await waitFor(() => expect(appUpdateMocks.loadAppUpdateState).toHaveBeenCalled());
    expect(settingsMocks.sendUsageCount).not.toHaveBeenCalled();
    await fireEvent.focus(window);
    expect(settingsMocks.sendUsageCount).toHaveBeenCalledTimes(1);
    view.unmount();

    focus.mockReturnValue(true);
    settingsMocks.sendUsageCount.mockRejectedValue(new Error("offline"));
    render(AppShell);
    await waitFor(() => expect(settingsMocks.sendUsageCount).toHaveBeenCalledTimes(2));
  });

  it("says where a damaged settings file was kept, and counts nothing before setup", async () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    settingsMocks.isInitialized.mockResolvedValue(false);
    settingsMocks.getDamagedConfigCopy.mockResolvedValue("~/.modus/backups/config.damaged-1.json");
    render(AppShell);
    expect(await screen.findByRole("alert")).toHaveTextContent("~/.modus/backups/config.damaged-1.json");
    await fireEvent.focus(window);
    expect(settingsMocks.sendUsageCount).not.toHaveBeenCalled();
  });

  it("says that settings cannot be saved when the settings file cannot be read", async () => {
    settingsMocks.isInitialized.mockResolvedValue(false);
    settingsMocks.getDamagedConfigCopy.mockRejectedValue("Permission denied");
    render(AppShell);
    expect(await screen.findByRole("alert")).toHaveTextContent("Permission denied");
  });

  it("records first-run detected tools as handled when onboarding completes", async () => {
    const user = userEvent.setup();
    settingsMocks.isInitialized.mockResolvedValue(false);
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/Users/leon/.codex",
        primary_config_dir: "/Users/leon/.codex",
      },
      {
        id: "trae-cn",
        name: "TRAE CN",
        detected: true,
        config_dir: "/Users/leon/.trae-cn",
        primary_config_dir: "/Users/leon/.trae-cn",
      },
    ]);

    render(AppShell);

    await screen.findByText("Choose agents to manage");
    await user.click(screen.getByRole("button", { name: "Start" }));

    await waitFor(() => {
      expect(toolApiMocks.setManagedTools).toHaveBeenCalledWith(["codex", "trae-cn"]);
    });
    expect(toolApiMocks.setHandledNewToolIds).toHaveBeenCalledWith(["codex", "trae-cn"]);
  });

  it("allows first-run onboarding to be skipped into an empty managed scope", async () => {
    const user = userEvent.setup();
    settingsMocks.isInitialized.mockResolvedValue(false);
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/Users/leon/.codex",
        primary_config_dir: "/Users/leon/.codex",
      },
      {
        id: "trae-cn",
        name: "TRAE CN",
        detected: true,
        config_dir: "/Users/leon/.trae-cn",
        primary_config_dir: "/Users/leon/.trae-cn",
      },
    ]);

    render(AppShell);

    await screen.findByText("Choose agents to manage");
    await user.click(screen.getByRole("button", { name: "Skip" }));

    await waitFor(() => {
      expect(toolApiMocks.setManagedTools).toHaveBeenCalledWith([]);
    });
    expect(toolApiMocks.setHandledNewToolIds).toHaveBeenCalledWith(["codex", "trae-cn"]);
  });

  it("prompts to enable unhandled detected tools after onboarding", async () => {
    toolApiMocks.getManagedTools.mockResolvedValue(["codex"]);
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/Users/leon/.codex",
        primary_config_dir: "/Users/leon/.codex",
      },
      {
        id: "trae-cn",
        name: "TRAE CN",
        detected: true,
        config_dir: "/Users/leon/.trae-cn",
        primary_config_dir: "/Users/leon/.trae-cn",
      },
    ]);

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByText("New Agents Detected")).toBeInTheDocument();
    });
    expect(screen.getByText("TRAE CN")).toBeInTheDocument();
    expect(screen.getByText("/Users/leon/.trae-cn")).toBeInTheDocument();
  });

  it("prompts for unhandled detected tools after manual refresh", async () => {
    const user = userEvent.setup();
    const codex = {
      id: "codex",
      name: "Codex",
      detected: true,
      config_dir: "/Users/leon/.codex",
      primary_config_dir: "/Users/leon/.codex",
    };
    const traeCn = {
      id: "trae-cn",
      name: "TRAE CN",
      detected: true,
      config_dir: "/Users/leon/.trae-cn",
      primary_config_dir: "/Users/leon/.trae-cn",
    };
    activeView.set("rules");
    toolApiMocks.getManagedTools.mockResolvedValue(["codex"]);
    tools.set([codex]);
    toolApiMocks.loadTools
      .mockResolvedValueOnce([codex])
      .mockImplementationOnce(async () => {
        const refreshed = [codex, traeCn];
        tools.set(refreshed);
        return refreshed;
      });

    render(AppShell);

    await screen.findByRole("button", { name: "Run refresh" });
    expect(screen.queryByText("New Agents Detected")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Run refresh" }));

    await waitFor(() => {
      expect(screen.getByText("New Agents Detected")).toBeInTheDocument();
    });
    expect(screen.getByText("TRAE CN")).toBeInTheDocument();
  });

  it("prompts for unhandled detected tools after the window regains focus", async () => {
    const nowSpy = vi.spyOn(Date, "now").mockReturnValue(1000);
    const codex = {
      id: "codex",
      name: "Codex",
      detected: true,
      config_dir: "/Users/leon/.codex",
      primary_config_dir: "/Users/leon/.codex",
    };
    const traeCn = {
      id: "trae-cn",
      name: "TRAE CN",
      detected: true,
      config_dir: "/Users/leon/.trae-cn",
      primary_config_dir: "/Users/leon/.trae-cn",
    };
    toolApiMocks.getManagedTools.mockResolvedValue(["codex"]);
    tools.set([codex]);
    toolApiMocks.loadTools
      .mockResolvedValueOnce([codex])
      .mockImplementationOnce(async () => {
        const refreshed = [codex, traeCn];
        tools.set(refreshed);
        return refreshed;
      });

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Home" })).toBeInTheDocument();
    });
    expect(screen.queryByText("New Agents Detected")).not.toBeInTheDocument();

    nowSpy.mockReturnValue(32000);
    window.dispatchEvent(new Event("focus"));

    await waitFor(() => {
      expect(screen.getByText("New Agents Detected")).toBeInTheDocument();
    });
    expect(screen.getByText("TRAE CN")).toBeInTheDocument();
  });

  it("records skipped newly detected tools without enabling them", async () => {
    const user = userEvent.setup();
    toolApiMocks.getManagedTools.mockResolvedValue(["codex"]);
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/Users/leon/.codex",
        primary_config_dir: "/Users/leon/.codex",
      },
      {
        id: "trae-cn",
        name: "TRAE CN",
        detected: true,
        config_dir: "/Users/leon/.trae-cn",
        primary_config_dir: "/Users/leon/.trae-cn",
      },
    ]);

    render(AppShell);

    await screen.findByText("New Agents Detected");
    await user.click(screen.getByRole("button", { name: "Skip" }));

    await waitFor(() => {
      expect(toolApiMocks.setHandledNewToolIds).toHaveBeenCalledWith(["trae-cn"]);
    });
    expect(toolApiMocks.setManagedTools).not.toHaveBeenCalled();
    expect(screen.queryByText("New Agents Detected")).not.toBeInTheDocument();
  });

  it("enables selected newly detected tools and records the prompt as handled", async () => {
    const user = userEvent.setup();
    toolApiMocks.getManagedTools.mockResolvedValue(["codex"]);
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/Users/leon/.codex",
        primary_config_dir: "/Users/leon/.codex",
      },
      {
        id: "trae-cn",
        name: "TRAE CN",
        detected: true,
        config_dir: "/Users/leon/.trae-cn",
        primary_config_dir: "/Users/leon/.trae-cn",
      },
    ]);

    render(AppShell);

    await screen.findByText("New Agents Detected");
    await user.click(screen.getByRole("button", { name: "Confirm Enable" }));

    await waitFor(() => {
      expect(toolApiMocks.setManagedTools).toHaveBeenCalledWith(["codex", "trae-cn"], ["codex"]);
    });
    expect(toolApiMocks.setHandledNewToolIds).toHaveBeenCalledWith(["trae-cn"]);
    expect(screen.queryByText("New Agents Detected")).not.toBeInTheDocument();
  });

  it("does not prompt handled detected tools after onboarding", async () => {
    toolApiMocks.getManagedTools.mockResolvedValue(["codex"]);
    toolApiMocks.getHandledNewToolIds.mockResolvedValue(["trae-cn"]);
    tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/Users/leon/.codex",
        primary_config_dir: "/Users/leon/.codex",
      },
      {
        id: "trae-cn",
        name: "TRAE CN",
        detected: true,
        config_dir: "/Users/leon/.trae-cn",
        primary_config_dir: "/Users/leon/.trae-cn",
      },
    ]);

    render(AppShell);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Home" })).toBeInTheDocument();
    });
    expect(screen.queryByText("New Agents Detected")).not.toBeInTheDocument();
    expect(screen.queryByText("TRAE CN")).not.toBeInTheDocument();
  });
});
