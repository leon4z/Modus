// @ts-nocheck
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const loggerMocks = vi.hoisted(() => ({
  logAppEvent: vi.fn(),
}));

const dialogMocks = vi.hoisted(() => ({
  open: vi.fn(),
  save: vi.fn(),
}));

const openerMocks = vi.hoisted(() => ({
  openUrl: vi.fn(),
}));

const skillInventoryMocks = vi.hoisted(() => ({
  invalidateSkillInventory: vi.fn(),
}));

const appUpdateMocks = vi.hoisted(() => ({
  updateAndRestart: vi.fn(),
  loadAppUpdateState: vi.fn(),
  restartIntoAppUpdate: vi.fn(),
  runAppUpdateCheck: vi.fn(),
  changeAutoUpdateCheck: vi.fn(),
  skipAvailableAppUpdate: vi.fn(),
}));

const apiMocks = vi.hoisted(() => ({
  addCustomTool: vi.fn(),
  exportApplicationLogs: vi.fn(),
  exportModulePerformanceLogs: vi.fn(),
  findFolderSources: vi.fn(),
  getCustomTools: vi.fn(),
  getManagedTools: vi.fn(),
  getModulePerformanceDiagnosticsEnabled: vi.fn(),
  getCommandLine: vi.fn(),
  installCommandLine: vi.fn(),
  uninstallCommandLine: vi.fn(),
  getUsageCountEnabled: vi.fn(),
  setUsageCountEnabled: vi.fn(),
  getRuntimeInfo: vi.fn(),
  getSkillPerformanceDiagnosticsEnabled: vi.fn(),
  getTranslationProviderConfig: vi.fn(),
  listApplicationLogs: vi.fn(),
  listModulePerformanceLogs: vi.fn(),
  readApplicationLog: vi.fn(),
  readModulePerformanceLog: vi.fn(),
  removeCustomTool: vi.fn(),
  setLanguage: vi.fn(),
  setManagedTools: vi.fn(),
  setModulePerformanceDiagnosticsEnabled: vi.fn(),
  setSkillPerformanceDiagnosticsEnabled: vi.fn(),
  setTheme: vi.fn(),
  setToolFolder: vi.fn(),
  setTranslationProviderConfig: vi.fn(),
  setTranslationApiKey: vi.fn(),
  testTranslationProvider: vi.fn(),
  getSystemTranslationStatus: vi.fn(),
  getOnlineTranslationStatus: vi.fn(),
  checkOnlineTranslationServices: vi.fn(),
  writeModulePerformanceLog: vi.fn(),
}));

vi.mock("$lib/shared/logging/api.js", () => apiMocks);
vi.mock("$lib/features/settings/api/settings.js", () => apiMocks);
vi.mock("$lib/shared/logging/appLogger.js", () => loggerMocks);
vi.mock("@tauri-apps/plugin-dialog", () => dialogMocks);
vi.mock("@tauri-apps/plugin-opener", () => openerMocks);
vi.mock("$lib/features/skills/index.js", () => skillInventoryMocks);
vi.mock("$lib/features/appUpdates/index.js", async () => {
  const { derived, get, writable } = await import("svelte/store");
  const defaultState = {
    status: "idle",
    channel: "stable",
    canCheck: true,
    autoCheck: true,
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
  appUpdateMocks.runAppUpdateCheck.mockImplementation(async () => {
    const next = { ...get(appUpdateState), status: "current", availableUpdate: null };
    appUpdateState.set(next);
    return next;
  });
  appUpdateMocks.updateAndRestart.mockImplementation(async () => {
    const next = { ...get(appUpdateState), status: "restart_needed" };
    appUpdateState.set(next);
    return next;
  });
  appUpdateMocks.skipAvailableAppUpdate.mockImplementation(async () => {
    const next = { ...get(appUpdateState), status: "skipped", availableUpdate: null };
    appUpdateState.set(next);
    return next;
  });
  appUpdateMocks.restartIntoAppUpdate.mockResolvedValue(undefined);

  return {
    appUpdateAvailable,
    appUpdateFailureKey: (state) => "settings.update.failure_" + state.lastFailureSummary,
    appUpdateState,
    changeAutoUpdateCheck: appUpdateMocks.changeAutoUpdateCheck,
    updateAndRestart: appUpdateMocks.updateAndRestart,
    loadAppUpdateState: appUpdateMocks.loadAppUpdateState,
    restartIntoAppUpdate: appUpdateMocks.restartIntoAppUpdate,
    runAppUpdateCheck: appUpdateMocks.runAppUpdateCheck,
    skipAvailableAppUpdate: appUpdateMocks.skipAvailableAppUpdate,
  };
});
vi.mock("$lib/features/tools/index.js", async (importOriginal) => {
  const { derived, writable } = await import("svelte/store");
  const toolFeature = await importOriginal();
  const tools = writable([]);
  const managedToolIds = writable([]);
  const detectedTools = derived(tools, ($tools) => $tools.filter((tool) => tool.detected));
  const managedTools = derived(
    [detectedTools, managedToolIds],
    ([$detectedTools, $managedToolIds]) => $detectedTools.filter((tool) => $managedToolIds.includes(tool.id))
  );
  const theme = writable("system");
  const loadTools = vi.fn();

  return {
    ...toolFeature,
    ...apiMocks,
    tools,
    detectedTools,
    managedToolIds,
    managedTools,
    theme,
    loadTools,
    getToolName(toolId, toolsList = []) {
      const tool = toolsList.find((entry) => entry.id === toolId);
      return tool ? tool.name : toolId;
    },
  };
});
vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});
import SettingsModule from "$lib/features/settings/components/SettingsModule.svelte";
import * as toolStores from "$lib/features/tools/index.js";
import { appUpdateState } from "$lib/features/appUpdates/index.js";
import { activeSettingsTab, focusedSettingsToolId } from "$lib/features/settings/stores/settingsPage.js";
import { modulePerformanceSummaries, setModulePerformanceDiagnosticsEnabledState } from "$lib/shared/diagnostics/modulePerformance.js";
import { languagePreference, locale } from "$lib/shared/i18n/index.js";

describe("SettingsModule", () => {
  function createDeferred() {
    let resolve;
    let reject;
    const promise = new Promise((res, rej) => {
      resolve = res;
      reject = rej;
    });
    return { promise, resolve, reject };
  }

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

  function settingsToolRow(toolId) {
    return /** @type {HTMLElement} */ (document.querySelector(`[data-settings-tool-id="${toolId}"]`));
  }

  async function expandSettingsToolRow(toolId) {
    await waitFor(() => {
      expect(settingsToolRow(toolId)).toBeTruthy();
    });
    const row = settingsToolRow(toolId);
    const expandButton = within(row).queryByRole("button", { name: "Expand settings" });
    if (expandButton) await fireEvent.click(expandButton);
    return row;
  }

  function folder(path, more = {}) {
    return { default_path: path, path, clients: [], missing: false, ...more };
  }

  async function changeFolder(toolId, value, name = "Change") {
    const row = await expandSettingsToolRow(toolId);
    await fireEvent.click(within(row).getByRole("button", { name }));
    await fireEvent.input(within(row).getByRole("textbox"), { target: { value } });
    return row;
  }

  beforeEach(() => {
    locale.set("en");
    languagePreference.set("en");
    activeSettingsTab.set("general");
    focusedSettingsToolId.set(null);
    toolStores.tools.set([
      { id: "cursor", name: "Cursor", detected: true, folders: [folder("/cursor")] },
      { id: "codex", name: "Codex", detected: true, folders: [folder("/codex")] },
    ]);
    toolStores.managedToolIds.set(["cursor", "codex"]);
    toolStores.theme.set("system");
    toolStores.loadTools.mockResolvedValue([]);
    apiMocks.getCustomTools.mockResolvedValue([]);
    apiMocks.getManagedTools.mockResolvedValue(["cursor", "codex"]);
    apiMocks.getModulePerformanceDiagnosticsEnabled.mockResolvedValue(false);
    apiMocks.getCommandLine.mockResolvedValue({ available: false, name: "modus", path: null, found: false, skill: false });
    apiMocks.getUsageCountEnabled.mockResolvedValue(true);
    apiMocks.setUsageCountEnabled.mockResolvedValue(undefined);
    apiMocks.getRuntimeInfo.mockResolvedValue({
      shape: "release",
      updateChannel: "stable",
      canCheckForUpdates: true,
      usesSandboxTools: false,
      usesRealTools: true,
    });
    apiMocks.getTranslationProviderConfig.mockResolvedValue({
      enabled: false,
      provider: "openai-compatible",
      baseUrl: "https://api.openai.com/v1",
      model: "",
      apiKeyConfigured: false,
    });
    apiMocks.getSkillPerformanceDiagnosticsEnabled.mockResolvedValue(false);
    apiMocks.setManagedTools.mockResolvedValue(undefined);
    apiMocks.setModulePerformanceDiagnosticsEnabled.mockResolvedValue(undefined);
    apiMocks.setSkillPerformanceDiagnosticsEnabled.mockResolvedValue(undefined);
    apiMocks.setToolFolder.mockResolvedValue({ rules: 0, skills: 0, servers: 0, configs: 0 });
    apiMocks.setTheme.mockResolvedValue(undefined);
    apiMocks.setLanguage.mockResolvedValue(undefined);
    apiMocks.setTranslationProviderConfig.mockResolvedValue({
      enabled: true,
      provider: "openai-compatible",
      baseUrl: "https://api.openai.com/v1",
      model: "model-a",
      apiKeyConfigured: false,
    });
    apiMocks.setTranslationApiKey.mockResolvedValue({
      enabled: true,
      provider: "openai-compatible",
      baseUrl: "https://api.openai.com/v1",
      model: "model-a",
      apiKeyConfigured: true,
    });
    const services = ["microsoft", "bilibili", "volcengine", "google", "youdao", "lara", "mymemory"];
    const checked = new Set();
    const states = () => services.map((service) => ({
      service, weight: 14.3, status: checked.has(service) ? "ready" : "unchecked",
      latencyMs: checked.has(service) ? 75 : null, retrySeconds: 0,
    }));
    apiMocks.getOnlineTranslationStatus.mockImplementation(async () => states());
    apiMocks.checkOnlineTranslationServices.mockImplementation(async (prefs, id) => {
      for (const service of id ? [id] : prefs.services) checked.add(service);
      return states();
    });
    apiMocks.getSystemTranslationStatus.mockResolvedValue("installed");
    apiMocks.testTranslationProvider.mockResolvedValue({ content: "你好", targetLanguage: "zh-CN" });
    apiMocks.listApplicationLogs.mockResolvedValue([{ id: "app-2026-05-27.log", label: "2026-05-27" }]);
    apiMocks.readApplicationLog.mockResolvedValue({ id: "app-2026-05-27.log", label: "2026-05-27", content: "{\"level\":\"info\"}\n", truncated: false });
    apiMocks.listModulePerformanceLogs.mockResolvedValue([{ id: "module-performance-2026-05-27.log", label: "2026-05-27" }]);
    apiMocks.readModulePerformanceLog.mockResolvedValue({ id: "module-performance-2026-05-27.log", label: "2026-05-27", content: "{\"module\":\"settings\"}\n", truncated: false });
    apiMocks.exportApplicationLogs.mockResolvedValue("/tmp/app-log.txt");
    apiMocks.exportModulePerformanceLogs.mockResolvedValue("/tmp/perf-log.txt");
    apiMocks.writeModulePerformanceLog.mockResolvedValue(undefined);
    dialogMocks.save.mockResolvedValue("/tmp/log-export.txt");
    dialogMocks.open.mockResolvedValue(null);
    openerMocks.openUrl.mockResolvedValue(undefined);
    appUpdateState.set(defaultAppUpdateState());
    setModulePerformanceDiagnosticsEnabledState(false);
    loggerMocks.logAppEvent.mockResolvedValue(undefined);
  });

  afterEach(() => {
    cleanup();
    vi.clearAllMocks();
    vi.unstubAllEnvs();
    focusedSettingsToolId.set(null);
  });

  function renderAbout() {
    activeSettingsTab.set("about");
    return render(SettingsModule);
  }

  it("turns the usage count off, and keeps the switch where it was when saving fails", async () => {
    renderAbout();
    const toggle = await screen.findByRole("checkbox", { name: "Help Improve Modus" });
    await waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).toBeChecked();
    await fireEvent.click(toggle);
    expect(apiMocks.setUsageCountEnabled).toHaveBeenCalledWith(false);
    await waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).not.toBeChecked();

    apiMocks.setUsageCountEnabled.mockRejectedValue("disk full");
    await fireEvent.click(toggle);
    expect(await screen.findByText("Not saved: disk full")).toBeInTheDocument();
    expect(toggle).not.toBeChecked();
  });

  it("installs and uninstalls the command together with its Skill", async () => {
    const off = { available: true, name: "modus", path: null, found: false, skill: false };
    const on = { ...off, path: "/opt/homebrew/bin/modus", found: true, skill: true };
    const button = (/** @type {string} */ name) => screen.queryByRole("button", { name: `${name} the command line tool` });
    apiMocks.getCommandLine.mockResolvedValue(off);
    apiMocks.installCommandLine.mockRejectedValueOnce("name_taken: /usr/local/bin/modus");
    render(SettingsModule);
    expect(await screen.findByText(/Installs the modus command and a Skill/)).toBeInTheDocument();
    expect(button("Uninstall")).not.toBeInTheDocument();
    await fireEvent.click(/** @type {HTMLElement} */ (button("Install")));
    expect(await screen.findByText(/another modus command: \/usr\/local\/bin\/modus/)).toBeInTheDocument();
    await waitFor(() => expect(button("Install")).toBeEnabled());

    apiMocks.installCommandLine.mockResolvedValue({ state: on, not_linked: ["Codex"] });
    await fireEvent.click(/** @type {HTMLElement} */ (button("Install")));
    expect(await screen.findByText(/did not get the Skill: Codex/)).toBeInTheDocument();
    expect(screen.getByText(/^Installed\. .*\/opt\/homebrew\/bin\/modus$/)).toBeInTheDocument();
    expect(button("Install")).not.toBeInTheDocument();

    apiMocks.uninstallCommandLine.mockResolvedValue(off);
    await waitFor(() => expect(button("Uninstall")).toBeEnabled());
    await fireEvent.click(/** @type {HTMLElement} */ (button("Uninstall")));
    await waitFor(() => expect(button("Install")).toBeInTheDocument());
    expect(button("Uninstall")).not.toBeInTheDocument();
  });

  it("offers what is missing when only the command is there", async () => {
    apiMocks.getCommandLine.mockResolvedValue({ available: true, name: "modus", path: "/opt/homebrew/bin/modus", found: true, skill: false });
    render(SettingsModule);
    expect(await screen.findByText(/but not the Skill/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Install the command line tool" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Uninstall the command line tool" })).toBeEnabled();
  });

  it("does not offer the command from a build that is not an app", async () => {
    render(SettingsModule);
    await waitFor(() => expect(apiMocks.getCommandLine).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: "Install the command line tool" })).not.toBeInTheDocument();
  });

  it("only shows the add-tool action in the Tools section", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    expect(screen.queryByLabelText("Add Custom Agent")).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));

    expect(screen.getByLabelText("Add Agent")).toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "General" }));
    expect(screen.queryByLabelText("Add Custom Agent")).not.toBeInTheDocument();
  });

  it("invalidates Skill inventory before and after disabling a managed tool is saved", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);

    const codexRow = await expandSettingsToolRow("codex");
    apiMocks.setManagedTools.mockClear();
    skillInventoryMocks.invalidateSkillInventory.mockClear();

    await fireEvent.click(within(codexRow).getByRole("checkbox"));

    await waitFor(() => {
      expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["cursor"], ["cursor", "codex"]);
    });
    expect(get(toolStores.managedToolIds)).toEqual(["cursor"]);
    expect(skillInventoryMocks.invalidateSkillInventory).toHaveBeenCalledTimes(2);
  });

  it("invalidates Skill inventory again after enabling a managed tool is saved", async () => {
    activeSettingsTab.set("tools");
    toolStores.managedToolIds.set(["cursor"]);
    const saveDeferred = createDeferred();
    apiMocks.setManagedTools.mockReturnValueOnce(saveDeferred.promise);
    render(SettingsModule);

    const codexRow = await expandSettingsToolRow("codex");
    apiMocks.setManagedTools.mockClear();
    skillInventoryMocks.invalidateSkillInventory.mockClear();

    await fireEvent.click(within(codexRow).getByRole("checkbox"));

    await waitFor(() => {
      expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["cursor", "codex"], ["cursor"]);
    });
    expect(get(toolStores.managedToolIds)).toEqual(["cursor", "codex"]);
    expect(skillInventoryMocks.invalidateSkillInventory).toHaveBeenCalledTimes(1);

    saveDeferred.resolve();

    await waitFor(() => {
      expect(skillInventoryMocks.invalidateSkillInventory).toHaveBeenCalledTimes(2);
    });
  });

  async function openSystemSettings() {
    apiMocks.getTranslationProviderConfig.mockResolvedValue({ enabled: true, mode: "system" });
    render(SettingsModule);
    const row = await screen.findByText("Markdown Translation");
    const section = within(row.closest(".settings-list-row"));
    expect(apiMocks.getSystemTranslationStatus).not.toHaveBeenCalled();
    await fireEvent.click(section.getByRole("button", { name: "Edit translation settings" }));
    return section;
  }

  it("checks the local language pair before offering a download, then tracks the real sample", async () => {
    const probe = createDeferred();
    const result = createDeferred();
    apiMocks.getSystemTranslationStatus.mockReturnValueOnce(probe.promise);
    apiMocks.testTranslationProvider.mockReturnValueOnce(result.promise);
    const section = await openSystemSettings();
    expect(await section.findByText("Checking language packs…")).toBeInTheDocument();
    expect(section.queryByRole("button", { name: "Test" })).toBeNull();
    probe.resolve("download_required");
    const download = await section.findByRole("button", { name: "Download language packs" });
    expect(section.getByText(/both English and Simplified Chinese/)).toBeInTheDocument();
    expect(apiMocks.testTranslationProvider).not.toHaveBeenCalled();
    expect(apiMocks.setTranslationProviderConfig).not.toHaveBeenCalled();
    await fireEvent.click(download);
    expect(await section.findByText("Preparing system translation…")).toBeInTheDocument();
    expect(apiMocks.testTranslationProvider).toHaveBeenCalledWith("system", expect.any(Function));
    const stage = apiMocks.testTranslationProvider.mock.calls[0][1];
    stage("downloading");
    expect(await section.findByText(/Waiting for confirmation or downloading/)).toBeInTheDocument();
    expect(section.getByRole("button", { name: "Collapse translation settings" })).toBeDisabled();
    stage("translating");
    expect(await section.findByText("Translating the sample…")).toBeInTheDocument();
    expect(section.queryByText("Test passed")).toBeNull();
    result.resolve({ content: "你好", targetLanguage: "zh-CN" });
    expect(await section.findByText("Test passed")).toBeInTheDocument();
    expect(section.getByRole("button", { name: "Test" })).toBeEnabled();
    stage("downloading");
    locale.set("zh");
    expect(await section.findByText("中英文语言包已安装 · 可离线翻译")).toBeInTheDocument();
    expect(section.getByText("测试通过")).toBeInTheDocument();
    expect(apiMocks.checkOnlineTranslationServices).not.toHaveBeenCalled();
  });

  it("keeps a cancelled download retryable and picks up a later background installation", async () => {
    apiMocks.getSystemTranslationStatus.mockResolvedValue("download_required");
    apiMocks.testTranslationProvider.mockRejectedValueOnce("system_cancelled");
    const section = await openSystemSettings();
    await fireEvent.click(await section.findByRole("button", { name: "Download language packs" }));
    expect(await section.findByText(/cancel+ed/i)).toBeInTheDocument();
    expect(section.getByRole("button", { name: "Download language packs" })).toBeEnabled();
    apiMocks.getSystemTranslationStatus.mockResolvedValue("installed");
    await fireEvent(window, new Event("focus"));
    expect(await section.findByRole("button", { name: "Test" })).toBeEnabled();
    expect(section.getByText(/available offline/i)).toBeInTheDocument();
    expect(apiMocks.testTranslationProvider).toHaveBeenCalledTimes(1);
  });

  it("does not offer a test on unsupported systems and ignores stale pack checks", async () => {
    const probe = createDeferred();
    apiMocks.getSystemTranslationStatus.mockReturnValueOnce(probe.promise).mockResolvedValue("unsupported");
    const section = await openSystemSettings();
    await fireEvent.click(section.getByRole("button", { name: "AI translation" }));
    expect(section.getByRole("button", { name: "Save and test" })).toBeDisabled();
    await fireEvent.click(section.getByRole("button", { name: "System (free)" }));
    expect(await section.findByText(/macOS 15/)).toBeInTheDocument();
    probe.resolve("installed");
    await fireEvent.click(section.getByRole("button", { name: "System (free)" }));
    expect(section.queryByRole("button", { name: "Test" })).toBeNull();
    expect(section.queryByRole("button", { name: "Download language packs" })).toBeNull();
    expect(apiMocks.testTranslationProvider).not.toHaveBeenCalled();
  });

  it("retries a failed local probe without saving or translating and respects unavailable pairs", async () => {
    apiMocks.getSystemTranslationStatus.mockRejectedValueOnce("system_failed").mockResolvedValue("unavailable");
    const section = await openSystemSettings();
    await fireEvent.click(await section.findByRole("button", { name: "Check again" }));
    expect(await section.findByText(/This Mac can’t translate/)).toBeInTheDocument();
    expect(section.queryByRole("button", { name: "Test" })).toBeNull();
    expect(apiMocks.setTranslationProviderConfig).not.toHaveBeenCalled();
    expect(apiMocks.testTranslationProvider).not.toHaveBeenCalled();
  });

  it("rechecks a dismissed sheet without starting a second test or reporting success", async () => {
    apiMocks.getSystemTranslationStatus.mockResolvedValue("download_required");
    apiMocks.testTranslationProvider.mockRejectedValueOnce("system_not_ready");
    const section = await openSystemSettings();
    await fireEvent.click(await section.findByRole("button", { name: "Download language packs" }));
    expect(await section.findByText(/Language packs aren’t ready/)).toBeInTheDocument();
    apiMocks.getSystemTranslationStatus.mockResolvedValue("installed");
    await fireEvent(window, new Event("focus"));
    expect(await section.findByRole("button", { name: "Test" })).toBeEnabled();
    expect(section.queryByText(/Language packs aren’t ready|Test passed/)).toBeNull();
    expect(apiMocks.testTranslationProvider).toHaveBeenCalledTimes(1);
  });

  it("saves the selected system mode before preparing packs and never falls back on sample failure", async () => {
    apiMocks.getTranslationProviderConfig.mockResolvedValue({
      enabled: true, mode: "ai", provider: "anthropic-messages", model: "original", apiKeyConfigured: true,
    });
    apiMocks.getSystemTranslationStatus.mockResolvedValueOnce("download_required");
    const saved = createDeferred();
    apiMocks.setTranslationProviderConfig.mockReturnValueOnce(saved.promise);
    apiMocks.testTranslationProvider.mockImplementationOnce(async (_, stage) => {
      stage("translating");
      throw "system_failed";
    });
    render(SettingsModule);
    const row = await screen.findByText("Markdown Translation");
    const section = within(row.closest(".settings-list-row"));
    await fireEvent.click(section.getByRole("button", { name: "Edit translation settings" }));
    await fireEvent.click(section.getByRole("button", { name: "System (free)" }));
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledWith(expect.objectContaining({
      mode: "system", model: "original", provider: "anthropic-messages",
    }));
    expect(await section.findByRole("button", { name: "Download language packs" })).toBeDisabled();
    saved.resolve({ ...apiMocks.setTranslationProviderConfig.mock.calls[0][0], apiKeyConfigured: true });
    await waitFor(() => expect(section.getByRole("button", { name: "Download language packs" })).toBeEnabled());
    expect(apiMocks.testTranslationProvider).not.toHaveBeenCalled();
    await fireEvent.click(section.getByRole("button", { name: "Download language packs" }));
    expect(await section.findByText("System translation failed. Try again.")).toBeInTheDocument();
    expect(section.queryByText("Test passed")).toBeNull();
    expect(section.getByRole("button", { name: "Test" })).toBeEnabled();
    expect(apiMocks.testTranslationProvider).toHaveBeenCalledTimes(1);
    expect(apiMocks.testTranslationProvider).toHaveBeenCalledWith("system", expect.any(Function));
    expect(apiMocks.checkOnlineTranslationServices).not.toHaveBeenCalled();
    expect(apiMocks.setTranslationApiKey).not.toHaveBeenCalled();
  });

  it("offers both free modes without exposing or overwriting saved AI credentials", async () => {
    const existing = {
      enabled: true, mode: "system", provider: "anthropic-messages",
      baseUrl: "https://example.test/v1", model: "custom-ai", apiKeyConfigured: true,
    };
    apiMocks.getTranslationProviderConfig.mockResolvedValue(existing);
    apiMocks.setTranslationProviderConfig.mockImplementation(async (config) => ({ ...config, apiKeyConfigured: true }));
    render(SettingsModule);
    const row = await screen.findByText("Markdown Translation");
    const section = within(row.closest(".settings-list-row"));
    await fireEvent.click(section.getByRole("button", {name: "Edit translation settings"}));
    expect(section.getByRole("button", {name: "System (free)"})).toHaveAttribute("aria-pressed", "true");
    expect(section.queryByLabelText("API key")).not.toBeInTheDocument();
    await fireEvent.click(section.getByRole("button", {name: "Free online"}));
    const online = { strategy: "priority", services: ["google", "mymemory"] };
    expect(await section.findByRole("switch", { name: "Enable Google Translate" })).toBeChecked();
    expect(section.getByRole("switch", { name: "Enable MyMemory" })).toBeChecked();
    expect(section.getByRole("switch", { name: "Enable Bilibili" })).not.toBeChecked();
    expect(section.getByText(/Only enabled services/)).toBeInTheDocument();
    expect(apiMocks.checkOnlineTranslationServices).not.toHaveBeenCalled();
    await waitFor(() => expect(section.getByRole("button", { name: "Check enabled services" })).toBeEnabled());
    await fireEvent.click(section.getByRole("button", { name: "Check enabled services" }));
    expect(await section.findByText("2 of 2 services available")).toBeInTheDocument();
    expect(apiMocks.checkOnlineTranslationServices).toHaveBeenCalledWith(online, null);
    expect(apiMocks.testTranslationProvider).not.toHaveBeenCalled();
    expect(apiMocks.setTranslationApiKey).not.toHaveBeenCalled();
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledWith({
      enabled: true, mode: "free-online", online, provider: existing.provider, baseUrl: existing.baseUrl, model: existing.model,
    });
    await fireEvent.click(section.getByRole("button", {name: "AI translation"}));
    expect(section.getByDisplayValue("custom-ai")).toBeInTheDocument();
    expect(section.getByDisplayValue("••••••••••••")).toBeInTheDocument();
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "ai", model: "custom-ai" }));
  });

  it("keeps the last service enabled and saves each choice at once", async () => {
    const online = { strategy: "priority", services: ["google", "mymemory"] };
    apiMocks.getTranslationProviderConfig.mockResolvedValue({ enabled: true, mode: "free-online", online });
    apiMocks.setTranslationProviderConfig.mockImplementation(async (config) => config);
    render(SettingsModule);
    const row = await screen.findByText("Markdown Translation");
    const section = within(row.closest(".settings-list-row"));
    const button = (name) => section.getByRole("button", { name });
    const toggle = (name) => section.getByRole("switch", { name: "Enable " + name });
    await fireEvent.click(button("Edit translation settings"));
    await section.findByRole("switch", { name: "Enable Bilibili" });
    expect(button("Check Bilibili")).toBeDisabled();
    const savedTimes = (count) => waitFor(() => {
      expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledTimes(count);
      expect(button("Check enabled services")).toBeEnabled();
    });
    await fireEvent.click(toggle("MyMemory"));
    await savedTimes(1);
    expect(toggle("Google Translate")).toBeDisabled();
    await fireEvent.click(toggle("Bilibili"));
    await savedTimes(2);
    await fireEvent.click(button("Move Bilibili up"));
    await savedTimes(3);
    expect(button("Move Bilibili up")).toBeDisabled();
    expect(apiMocks.checkOnlineTranslationServices).not.toHaveBeenCalled();
    await fireEvent.click(button("Check Bilibili"));
    expect(await section.findByText("1 of 1 services available")).toBeInTheDocument();
    const next = { strategy: "priority", services: ["bilibili", "google"] };
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenLastCalledWith(expect.objectContaining({ online: next }));
    expect(apiMocks.checkOnlineTranslationServices).toHaveBeenCalledWith(next, "bilibili");
    expect(await section.findByText(/Available · 75 ms/)).toBeInTheDocument();
    await fireEvent.click(button("Smart routing"));
    expect(section.getAllByText("14.3%")).toHaveLength(2);
    await savedTimes(4);
    await fireEvent.click(button("Collapse translation settings"));
    await fireEvent.click(await section.findByRole("button", { name: "Edit translation settings" }));
    expect(button("Smart routing")).toHaveAttribute("aria-pressed", "true");
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledTimes(4);
    expect(apiMocks.checkOnlineTranslationServices).toHaveBeenCalledTimes(1);
  });

  it("recovers invalid selections only through an explicit choice", async () => {
    apiMocks.getTranslationProviderConfig.mockResolvedValue({
      enabled: false, mode: "free-online", online: { strategy: "unknown", services: [] },
    });
    apiMocks.getOnlineTranslationStatus.mockRejectedValueOnce("online_invalid");
    render(SettingsModule);
    const row = await screen.findByText("Markdown Translation");
    const section = within(row.closest(".settings-list-row"));
    await fireEvent.click(section.getByRole("button", { name: "Edit translation settings" }));
    expect(await section.findByRole("alert")).toHaveTextContent(/Could not load the service list/);
    expect(section.getByRole("button", { name: "Check enabled services" })).toBeDisabled();
    expect(apiMocks.setTranslationProviderConfig).not.toHaveBeenCalled();
    apiMocks.setTranslationProviderConfig.mockImplementation(async (config) => config);
    await fireEvent.click(section.getByRole("button", { name: "Select Google Translate and MyMemory" }));
    expect(await section.findByRole("switch", { name: "Enable Google Translate" })).toBeChecked();
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledWith(expect.objectContaining({
      enabled: false, online: { strategy: "priority", services: ["google", "mymemory"] },
    }));
    expect(apiMocks.checkOnlineTranslationServices).not.toHaveBeenCalled();
  });

  /** @param {any} config */
  async function openTranslationSettings(config) {
    apiMocks.getTranslationProviderConfig.mockResolvedValue({
      enabled: true, provider: "openai-compatible", baseUrl: "https://a.test/v1", model: "", apiKeyConfigured: false, ...config,
    });
    apiMocks.setTranslationProviderConfig.mockImplementation(async (next) => ({ ...next, apiKeyConfigured: config.apiKeyConfigured === true }));
    render(SettingsModule);
    const row = await screen.findByText("Markdown Translation");
    const section = within(/** @type {HTMLElement} */ (row.closest(".settings-list-row")));
    await fireEvent.click(section.getByRole("button", { name: "Edit translation settings" }));
    return section;
  }

  it("applies a clicked mode at once and restores the old one when saving fails", async () => {
    const section = await openTranslationSettings({ mode: "ai", model: "model-a", apiKeyConfigured: true });
    const mode = (name) => section.getByRole("button", { name });
    apiMocks.setTranslationProviderConfig.mockRejectedValueOnce("disk full");
    await fireEvent.click(mode("System (free)"));
    expect(await section.findByText(/disk full/)).toHaveClass("failed");
    expect(mode("AI translation")).toHaveAttribute("aria-pressed", "true");
    expect(section.getByText(/AI translation ·/)).toBeInTheDocument();

    await fireEvent.click(mode("System (free)"));
    expect(await section.findByText("Translation settings saved")).toBeInTheDocument();
    expect(mode("System (free)")).toHaveAttribute("aria-pressed", "true");
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "system", model: "model-a" }));
    expect(section.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
  });

  it("keeps the saved mode until a new AI form is complete and saved", async () => {
    const section = await openTranslationSettings({ mode: "system" });
    await fireEvent.click(section.getByRole("button", { name: "AI translation" }));
    expect(section.getByText(/keeps using System/)).toBeInTheDocument();
    expect(section.getByRole("button", { name: "Save" })).toBeDisabled();
    await fireEvent.input(section.getByPlaceholderText("Enter API key"), { target: { value: "secret-key" } });
    const model = section.getByPlaceholderText(/model/i);
    await fireEvent.input(model, { target: { value: "model-b" } });

    // Turning translation off now must not switch to the unfinished AI profile.
    await fireEvent.click(section.getByRole("checkbox", { name: "Enabled" }));
    await waitFor(() => expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledWith(expect.objectContaining({
      enabled: false, mode: "system", model: "",
    })));
    await waitFor(() => expect(section.getByRole("button", { name: "Save" })).toBeEnabled());
    expect(section.getByDisplayValue("model-b")).toBeInTheDocument();
    expect(apiMocks.setTranslationApiKey).not.toHaveBeenCalled();

    await fireEvent.click(section.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(apiMocks.setTranslationApiKey).toHaveBeenCalledWith("secret-key"));
    expect(apiMocks.setTranslationProviderConfig).toHaveBeenLastCalledWith(expect.objectContaining({ mode: "ai", model: "model-b" }));
  });

  it("cancels AI edits in place and asks before collapsing discards them", async () => {
    const section = await openTranslationSettings({ mode: "ai", model: "model-a", apiKeyConfigured: true });
    expect(section.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    await fireEvent.input(section.getByDisplayValue("model-a"), { target: { value: "model-x" } });
    await fireEvent.click(section.getByRole("button", { name: "Cancel" }));
    expect(section.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    await fireEvent.input(section.getByDisplayValue("model-a"), { target: { value: "model-b" } });
    const collapse = () => fireEvent.click(section.getByRole("button", { name: "Collapse translation settings" }));
    await collapse();
    expect(await screen.findByText("Discard unsaved AI translation settings?")).toBeInTheDocument();
    await fireEvent.click(/** @type {HTMLElement} */ (screen.getAllByRole("button", { name: "Cancel" }).at(-1)));
    expect(section.getByDisplayValue("model-b")).toBeInTheDocument();
    await collapse();
    await fireEvent.click(await screen.findByRole("button", { name: "Discard" }));
    await fireEvent.click(await section.findByRole("button", { name: "Edit translation settings" }));
    expect(section.getByDisplayValue("model-a")).toBeInTheDocument();
    expect(apiMocks.setTranslationProviderConfig).not.toHaveBeenCalled();
  });

  it("keeps the saved API key until something is typed and only reveals the typed text", async () => {
    const section = await openTranslationSettings({ mode: "ai", model: "model-a", apiKeyConfigured: true });
    const mask = "••••••••••••";
    const key = /** @type {HTMLInputElement} */ (section.getByLabelText("API key"));
    await fireEvent.focus(key);
    expect(key).toHaveValue(mask);
    expect(section.queryByRole("button", { name: "Show typed API key" })).not.toBeInTheDocument();
    await fireEvent.input(key, { target: { value: mask.slice(1) } });
    expect(key).toHaveValue(mask);
    expect(section.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();

    await fireEvent.input(key, { target: { value: mask.slice(6) + "new-key" + mask.slice(6) } });
    expect(key).toHaveValue("new-key");
    expect(key).toHaveAttribute("type", "password");
    await fireEvent.click(section.getByRole("button", { name: "Show typed API key" }));
    expect(key).toHaveAttribute("type", "text");
    await fireEvent.input(key, { target: { value: "" } });
    expect(key).toHaveValue(mask);
    expect(key).toHaveAttribute("type", "password");

    await fireEvent.input(key, { target: { value: "new-key" } });
    await fireEvent.click(section.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(apiMocks.setTranslationApiKey).toHaveBeenCalledWith("new-key"));
    await waitFor(() => expect(key).toHaveValue(mask));
  });

  it("warns that the saved API key goes to a changed address without blocking the save", async () => {
    const section = await openTranslationSettings({ mode: "ai", model: "model-a", apiKeyConfigured: true });
    const warning = () => section.queryByText(/saved key will be sent to the new address/);
    const address = section.getByDisplayValue("https://a.test/v1");
    await fireEvent.input(address, { target: { value: "https://a.test/v1/" } });
    expect(warning()).not.toBeInTheDocument();
    await fireEvent.input(address, { target: { value: "https://b.test/v1" } });
    expect(warning()).toBeInTheDocument();
    expect(section.getByRole("button", { name: "Save" })).toBeEnabled();
    await fireEvent.input(section.getByLabelText("API key"), { target: { value: "new-key" } });
    expect(warning()).not.toBeInTheDocument();
  });

  it("saves translation provider settings and stores a new API key separately", async () => {
    apiMocks.getTranslationProviderConfig.mockResolvedValue({
      enabled: true,
      provider: "openai-compatible",
      baseUrl: "https://translation.example/v1",
      model: "model-translate",
      apiKeyConfigured: false,
    });
    apiMocks.setTranslationProviderConfig.mockImplementation(async ({ enabled, provider, baseUrl, model }) => ({
      enabled,
      provider,
      baseUrl,
      model,
      apiKeyConfigured: false,
    }));
    apiMocks.setTranslationApiKey.mockImplementation(async () => ({
      enabled: true,
      provider: "openai-compatible",
      baseUrl: "https://translation.example/v1",
      model: "model-translate",
      apiKeyConfigured: true,
    }));
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getTranslationProviderConfig).toHaveBeenCalled();
    });

    const row = screen.getByText("Markdown Translation").closest(".settings-list-row");
    expect(row).toBeTruthy();
    const section = within(/** @type {HTMLElement} */ (row));

    expect(section.queryByDisplayValue("model-translate")).not.toBeInTheDocument();
    await fireEvent.click(section.getByRole("button", { name: "Edit translation settings" }));

    await waitFor(() => {
      expect(section.getByDisplayValue("model-translate")).toBeInTheDocument();
    });
    const keyInput = section.getByPlaceholderText("Enter API key");
    keyInput.value = "secret-key";
    await fireEvent.input(keyInput);
    expect(section.getByRole("button", { name: "Save and test" })).toBeEnabled();
    await fireEvent.click(section.getByRole("button", { name: "Save" }));

    await waitFor(() => {
      expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledWith({
        mode: "ai",
        enabled: true,
        provider: "openai-compatible",
        baseUrl: "https://translation.example/v1",
        model: "model-translate",
      });
      expect(apiMocks.setTranslationApiKey).toHaveBeenCalledWith("secret-key");
    });
    expect(section.getByDisplayValue("••••••••••••")).toBeInTheDocument();
    expect(section.queryByRole("button", { name: "Clear key" })).not.toBeInTheDocument();
  });

  it("tests translation provider from the icon action after saving dirty settings", async () => {
    const testDeferred = createDeferred();
    apiMocks.testTranslationProvider.mockReturnValueOnce(testDeferred.promise);
    apiMocks.getTranslationProviderConfig.mockResolvedValue({
      enabled: true,
      provider: "openai-compatible",
      baseUrl: "https://translation.example/v1",
      model: "model-translate",
      apiKeyConfigured: true,
    });
    apiMocks.setTranslationProviderConfig.mockImplementation(async ({ enabled, provider, baseUrl, model }) => ({
      enabled,
      provider,
      baseUrl,
      model,
      apiKeyConfigured: true,
    }));
    render(SettingsModule);

    const row = await screen.findByText("Markdown Translation");
    const rowElement = /** @type {HTMLElement} */ (row.closest(".settings-list-row"));
    const section = within(rowElement);
    await fireEvent.click(section.getByRole("button", { name: "Edit translation settings" }));

    const modelInput = await section.findByDisplayValue("model-translate");
    modelInput.value = "model-next";
    await fireEvent.input(modelInput);
    await fireEvent.click(section.getByRole("button", { name: "Save and test" }));

    await waitFor(() => {
      expect(rowElement.querySelector(".settings-translation-message")?.textContent).toBe("Testing...");
    });
    await waitFor(() => {
      expect(apiMocks.setTranslationProviderConfig).toHaveBeenCalledWith({
        mode: "ai",
        enabled: true,
        provider: "openai-compatible",
        baseUrl: "https://translation.example/v1",
        model: "model-next",
      });
      expect(apiMocks.testTranslationProvider).toHaveBeenCalled();
    });
    testDeferred.resolve({ content: "你好", targetLanguage: "zh-CN" });
    expect(await section.findByText("Test passed")).toBeInTheDocument();
  });

  it("re-renders translation provider status messages when the language changes", async () => {
    locale.set("zh");
    languagePreference.set("zh");
    apiMocks.getTranslationProviderConfig.mockResolvedValue({
      enabled: true,
      provider: "openai-compatible",
      baseUrl: "https://translation.example/v1",
      model: "model-translate",
      apiKeyConfigured: true,
    });
    render(SettingsModule);

    const row = await screen.findByText("Markdown 翻译");
    const rowElement = /** @type {HTMLElement} */ (row.closest(".settings-list-row"));
    const section = within(rowElement);
    await fireEvent.click(section.getByRole("button", { name: "编辑翻译设置" }));
    await fireEvent.click(await section.findByRole("button", { name: "测试" }));

    expect(await section.findByText("测试通过")).toBeInTheDocument();
    expect(apiMocks.testTranslationProvider).toHaveBeenCalledWith("ai");
    expect(apiMocks.getSystemTranslationStatus).not.toHaveBeenCalled();
    locale.set("en");
    languagePreference.set("en");

    await waitFor(() => {
      expect(section.getByText("Test passed")).toBeInTheDocument();
    });
    expect(section.queryByText("测试通过")).not.toBeInTheDocument();
  });

  it("shows backend-provided presence badges for built-in tools only", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        presence_app_detected: true,
        presence_cli_detected: true,
        presence_label: "APP+CLI",
      },
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        config_dir: "/cursor/config",
        skills_dir: "/cursor/skills",
        presence_app_detected: true,
        presence_cli_detected: false,
        presence_label: "APP",
      },
      {
        id: "claude-code",
        name: "Claude Code",
        detected: true,
        config_dir: "/claude/config",
        skills_dir: "/claude/skills",
        presence_app_detected: false,
        presence_cli_detected: true,
        presence_label: "CLI",
      },
    ]);
    toolStores.managedToolIds.set(["codex", "cursor", "claude-code"]);
    apiMocks.getCustomTools.mockResolvedValue([
      {
        id: "custom-surface",
        name: "Custom Surface",
        icon: "wrench",
        config_dir: "",
        rule_directory: "/custom/rules",
        global_rule_file: "",
        skills_dir: "",
        shared_skill_direct_read: false,
        mcp_config: "",
        tool_config: "",
        rule_file: "",
        presence_app_detected: true,
        presence_cli_detected: true,
        presence_label: "APP+CLI",
      },
    ]);

    render(SettingsModule);

    await waitFor(() => {
      expect(settingsToolRow("codex")).toBeTruthy();
      expect(settingsToolRow("custom-surface")).toBeTruthy();
    });
    expect(settingsToolRow("codex")).not.toHaveTextContent("APP+CLI");
    expect(within(settingsToolRow("codex")).getByText("APP")).toBeInTheDocument();
    expect(within(settingsToolRow("codex")).getByText("CLI")).toBeInTheDocument();
    expect(within(settingsToolRow("cursor")).getByText("APP")).toBeInTheDocument();
    expect(within(settingsToolRow("cursor")).queryByText("CLI")).not.toBeInTheDocument();
    expect(within(settingsToolRow("claude-code")).queryByText("APP")).not.toBeInTheDocument();
    expect(within(settingsToolRow("claude-code")).getByText("CLI")).toBeInTheDocument();
    expect(settingsToolRow("custom-surface")).toHaveTextContent("Custom");
    expect(settingsToolRow("custom-surface")).not.toHaveTextContent("APP+CLI");
    expect(within(settingsToolRow("custom-surface")).queryByText("APP")).not.toBeInTheDocument();
    expect(within(settingsToolRow("custom-surface")).queryByText("CLI")).not.toBeInTheDocument();
  });

  it("distinguishes the two Qoder installations and labels both TRAE desktops with the shared CLI", async () => {
    activeSettingsTab.set("tools");
    const rows = [
      ["antigravity-2", "Antigravity", true, true, true],
      ["qoder", "Qoder", true, true, true],
      ["qoder-cn", "Qoder CN", false, true, false],
      ["trae", "TRAE", true, false, true],
      ["trae-cn", "TRAE CN", true, false, true],
      ["workbuddy-ai", "WorkBuddy AI", true, false, false],
    ].map(([id, name, app, ide, cli]) => ({
      id, name, detected: true, config_dir: "/" + id, skills_dir: "/" + id + "/skills",
      presence_app_detected: app, presence_ide_detected: ide, presence_cli_detected: cli,
    }));
    toolStores.tools.set(rows);
    toolStores.managedToolIds.set(rows.map(row => row.id));
    render(SettingsModule);
    await waitFor(() => expect(settingsToolRow("qoder-cn")).toBeTruthy());
    for (const tool of rows) {
      const badges = within(settingsToolRow(tool.id)).getAllByText(/^(APP|IDE|CLI)$/);
      expect(badges.map(node => node.textContent)).toEqual([
        tool.presence_app_detected && "APP",
        tool.presence_ide_detected && "IDE",
        tool.presence_cli_detected && "CLI",
      ].filter(Boolean));
    }
  });

  it("adds an agent from its folder and leaves what was not found to the user", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);
    await waitFor(() => expect(apiMocks.getCustomTools).toHaveBeenCalled());
    toolStores.loadTools.mockClear();
    apiMocks.setManagedTools.mockClear();

    await fireEvent.click(screen.getByLabelText("Add Agent"));
    const dialog = screen.getByRole("dialog");
    const field = (name) => within(dialog).getByLabelText(name);
    const confirm = within(dialog).getByRole("button", { name: "Confirm" });
    expect(within(dialog).getAllByRole("textbox")).toHaveLength(2);
    expect(field("Name")).toBeRequired();
    expect(confirm).toBeDisabled();
    await fireEvent.input(field("Name"), { target: { value: "Nova Tool" } });

    apiMocks.findFolderSources.mockRejectedValueOnce("folder_missing");
    await fireEvent.input(field("Config Folder"), { target: { value: "/none" } });
    await fireEvent.click(confirm);
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("This folder does not exist.");
    expect(apiMocks.addCustomTool).not.toHaveBeenCalled();

    const sources = { rule_directory: "", global_rule_file: "/nova/AGENTS.md", skills_dir: "/nova/skills", mcp_config: "", tool_config: "/nova/settings.json" };
    apiMocks.findFolderSources.mockResolvedValue(sources);
    dialogMocks.open.mockResolvedValueOnce("/nova");
    await fireEvent.click(within(dialog).getByRole("button", { name: "Pick Folder" }));
    await waitFor(() => expect(field("Global Rule File")).toHaveValue("/nova/AGENTS.md"));
    expect(field("Skills Directory")).toHaveValue("/nova/skills");
    expect(field("MCP Configuration")).toHaveValue("");
    await fireEvent.input(field("MCP Configuration"), { target: { value: "/nova/servers.json" } });
    await fireEvent.click(confirm);

    await waitFor(() => expect(apiMocks.addCustomTool).toHaveBeenCalledWith({
      id: "nova_tool", name: "Nova Tool", icon: "wrench", config_dir: "", ...sources,
      shared_skill_direct_read: false, mcp_config: "/nova/servers.json", rule_file: "/nova/AGENTS.md",
    }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(get(toolStores.managedToolIds)).toEqual(["cursor", "codex", "nova_tool"]);
    expect(toolStores.loadTools).toHaveBeenCalledTimes(1);
  });

  it("waits for the folder to be read before adding the agent", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);
    await fireEvent.click(await screen.findByLabelText("Add Agent"));
    const dialog = screen.getByRole("dialog");
    let answer = (/** @type {any} */ _) => {};
    apiMocks.findFolderSources.mockReturnValueOnce(new Promise((resolve) => { answer = resolve; }));
    await fireEvent.input(within(dialog).getByLabelText("Name"), { target: { value: "Slow" } });
    await fireEvent.input(within(dialog).getByLabelText("Config Folder"), { target: { value: "/slow" } });
    await fireEvent.change(within(dialog).getByLabelText("Config Folder"));
    await fireEvent.click(within(dialog).getByRole("button", { name: "Confirm" }));
    expect(apiMocks.addCustomTool).not.toHaveBeenCalled();
    answer({ skills_dir: "/slow/skills" });
    await waitFor(() => expect(apiMocks.addCustomTool).toHaveBeenCalledWith(expect.objectContaining({ skills_dir: "/slow/skills" })));
  });

  it("replaces what an earlier folder filled in, but not what was typed", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);
    await fireEvent.click(await screen.findByLabelText("Add Agent"));
    const dialog = screen.getByRole("dialog");
    const field = (name) => within(dialog).getByLabelText(name);
    const look = async (folder) => {
      apiMocks.findFolderSources.mockResolvedValueOnce({ skills_dir: folder + "/skills", mcp_config: folder + "/mcp.json" });
      await fireEvent.input(field("Config Folder"), { target: { value: folder } });
      await fireEvent.change(field("Config Folder"));
      await waitFor(() => expect(field("Skills Directory")).toHaveValue(folder + "/skills"));
    };
    await look("/one");
    await fireEvent.input(field("Agent Configuration"), { target: { value: "/mine.json" } });
    await look("/two");
    expect(field("MCP Configuration")).toHaveValue("/two/mcp.json");
    await fireEvent.input(field("MCP Configuration"), { target: { value: "/corrected.json" } });
    await look("/three");
    expect(field("MCP Configuration")).toHaveValue("/corrected.json");
    expect(field("Agent Configuration")).toHaveValue("/mine.json");
  });

  it("keeps empty custom tool definitions outside managed scope", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });
    toolStores.loadTools.mockClear();
    apiMocks.setManagedTools.mockClear();

    await fireEvent.click(screen.getByLabelText("Add Agent"));
    const dialog = screen.getByRole("dialog");
    await fireEvent.input(within(dialog).getByLabelText("Name"), { target: { value: "Draft Tool" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.addCustomTool).toHaveBeenCalledWith({
        id: "draft_tool",
        name: "Draft Tool",
        icon: "wrench",
        config_dir: "",
        rule_directory: "",
        global_rule_file: "",
        skills_dir: "",
        shared_skill_direct_read: false,
        mcp_config: "",
        tool_config: "",
        rule_file: "",
      });
    });
    expect(apiMocks.setManagedTools).not.toHaveBeenCalled();
    expect(get(toolStores.managedToolIds)).toEqual(["cursor", "codex"]);
    expect(toolStores.loadTools).toHaveBeenCalledTimes(1);
  });

  it("omits withheld Settings surfaces and redirects stale Project state", async () => {
    activeSettingsTab.set("project");
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    await waitFor(() => {
      expect(get(activeSettingsTab)).toBe("general");
    });

    expect(screen.queryByRole("button", { name: "Project" })).not.toBeInTheDocument();
    expect(screen.queryByText("Project Path")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Backup Now" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "View Backups" })).not.toBeInTheDocument();
    expect(screen.queryByText("Editor")).not.toBeInTheDocument();
    expect(screen.queryByText("Skill Source Handling")).not.toBeInTheDocument();
  });

  it("shows Modus About copy without account actions", async () => {
    renderAbout();

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    expect(screen.getByRole("heading", { name: "Modus" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Account/i })).not.toBeInTheDocument();
  });

  it("opens the pages of the project from About", async () => {
    appUpdateState.set(defaultAppUpdateState({ currentVersion: "1.0.20" }));
    renderAbout();
    /** @param {string} name @param {string} url */
    const opens = async (name, url) => {
      await fireEvent.click(await screen.findByRole("button", { name }));
      await waitFor(() => expect(openerMocks.openUrl).toHaveBeenLastCalledWith(url));
    };
    await opens("GitHub", "https://github.com/leon4z/Modus");
    await opens("License", "https://github.com/leon4z/Modus/blob/main/LICENSE");
    await opens("Send Feedback", "https://github.com/leon4z/Modus/issues/new/choose");
    await opens("Website", "https://modus.byleon.app/");
    await opens("What's New", "https://github.com/leon4z/Modus/releases/tag/v1.0.20");
    appUpdateState.set(defaultAppUpdateState({ currentVersion: "1.0.21-test.3" }));
    await opens("What's New", "https://github.com/leon4z/Modus/releases/tag/modus-test");
  });

  it("keeps General to preferences, with logs and diagnostics under About", async () => {
    render(SettingsModule);
    expect(screen.queryByRole("button", { name: "Open Logs" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check for Updates" })).not.toBeInTheDocument();
    expect(screen.queryByRole("checkbox", { name: "Help Improve Modus" })).not.toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "About" }));
    expect(screen.getByRole("checkbox", { name: "Help Improve Modus" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Open Logs" }));
    await fireEvent.click(await screen.findByRole("button", { name: "Back to settings" }));
    // Going back leads to where the log was opened.
    expect(screen.getByRole("button", { name: "Open Performance Log" })).toBeInTheDocument();
  });

  it("runs a manual app update check from About", async () => {
    renderAbout();

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    const aboutRow = /** @type {HTMLElement} */ (screen.getByRole("region", { name: "About" }));
    expect(within(aboutRow).getAllByRole("button").map((button) => button.getAttribute("aria-label") || button.textContent.trim())).toEqual([
      "Check for Updates",
      "What's New", "Website", "Send Feedback", "GitHub", "License",
    ]);
    expect(within(aboutRow).getByRole("button", { name: "Check for Updates" }).querySelector("svg")).toBeNull();

    const check = screen.getByRole("button", { name: "Check for Updates" });
    await waitFor(() => expect(check).toBeEnabled());
    await fireEvent.click(check);

    await waitFor(() => {
      expect(appUpdateMocks.runAppUpdateCheck).toHaveBeenCalledWith("manual");
    });
    expect(screen.getByText("Modus is up to date.")).toBeInTheDocument();
  });

  it("waits for a successful recheck before offering cached install actions again", async () => {
    appUpdateState.set(defaultAppUpdateState({
      status: "failed", lastFailureSummary: "source",
      availableUpdate: { version: "1.0.1", channel: "stable" },
    }));
    renderAbout();
    await waitFor(() => expect(screen.getByTestId("settings-update-status")).toHaveTextContent("Check your connection"));
    expect(screen.queryByRole("button", { name: "Update and restart" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Skip" })).toBeNull();
  });

  it("explains a rejected package and only offers a fresh check", async () => {
    appUpdateState.set(defaultAppUpdateState({ status: "failed", lastFailureSummary: "package" }));
    renderAbout();
    await waitFor(() => expect(screen.getByTestId("settings-update-status")).toHaveTextContent("does not match Modus"));
    expect(screen.queryByRole("button", { name: "Update and restart" })).toBeNull();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeEnabled();
  });

  it("shows available app updates with skip, install, and restart actions", async () => {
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
    renderAbout();

    await waitFor(() => {
      expect(screen.getByText("Version 0.2.0 is available on the Release channel.")).toBeInTheDocument();
    });

    const aboutRow = /** @type {HTMLElement} */ (screen.getByRole("region", { name: "About" }));
    expect(screen.getByTestId("settings-update-status")).toHaveClass("settings-update-status--available");
    expect(within(aboutRow).getAllByRole("button").map((button) => button.getAttribute("aria-label") || button.textContent.trim())).toEqual([
      "Skip",
      "Check for Updates",
      "Update and restart",
      "What's New", "Website", "Send Feedback", "GitHub", "License",
    ]);
    expect(within(aboutRow).getByRole("button", { name: "Check for Updates" }).querySelector("svg")).toBeNull();
    expect(within(aboutRow).getByRole("button", { name: "Update and restart" }).querySelector("svg")).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: "Skip" }));
    expect(appUpdateMocks.skipAvailableAppUpdate).toHaveBeenCalled();
    expect(screen.getByText("Skipped this update version.")).toBeInTheDocument();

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
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Update and restart" })).toBeInTheDocument();
    });
    await fireEvent.click(screen.getByRole("button", { name: "Update and restart" }));
    expect(appUpdateMocks.updateAndRestart).toHaveBeenCalled();

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Restart" })).toBeInTheDocument();
    });
    expect(screen.getByTestId("settings-update-status")).toHaveClass("settings-update-status--restart");
    await fireEvent.click(screen.getByRole("button", { name: "Restart" }));
    expect(appUpdateMocks.restartIntoAppUpdate).toHaveBeenCalled();
  });

  it("turns automatic update checks off, and keeps the switch where it was when saving fails", async () => {
    appUpdateState.set(defaultAppUpdateState({ autoCheck: true }));
    appUpdateMocks.changeAutoUpdateCheck.mockImplementation(async (enabled) => {
      appUpdateState.update((state) => ({ ...state, autoCheck: enabled }));
    });
    renderAbout();
    const toggle = await screen.findByRole("checkbox", { name: "Check for Updates Automatically" });
    await waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).toBeChecked();
    await fireEvent.click(toggle);
    expect(appUpdateMocks.changeAutoUpdateCheck).toHaveBeenCalledWith(false);
    await waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeEnabled();

    appUpdateMocks.changeAutoUpdateCheck.mockRejectedValue("disk full");
    await fireEvent.click(toggle);
    expect(await screen.findByText("Not saved: disk full")).toBeInTheDocument();
    expect(toggle).not.toBeChecked();
  });

  it("disables app update checks in development diagnostics", async () => {
    appUpdateState.set(defaultAppUpdateState({
      status: "disabled",
      channel: "disabled",
      canCheck: false,
    }));
    apiMocks.getRuntimeInfo.mockResolvedValue({
      shape: "development-sandbox",
      updateChannel: "disabled",
      canCheckForUpdates: false,
      usesSandboxTools: true,
      usesRealTools: false,
    });

    renderAbout();

    expect(await screen.findByText("This runtime does not check for app updates.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeDisabled();
  });

  it("hides internal runtime labels in release Settings", async () => {
    renderAbout();

    await waitFor(() => {
      expect(apiMocks.getRuntimeInfo).toHaveBeenCalled();
    });

    expect(screen.getByRole("heading", { name: "Modus" })).toBeInTheDocument();
    expect(screen.queryByTestId("settings-runtime-marker")).not.toBeInTheDocument();
    expect(screen.queryByText("Development Sandbox")).not.toBeInTheDocument();
    expect(screen.queryByText("Pre-release Version")).not.toBeInTheDocument();
    expect(screen.queryByText(/stable channel/i)).not.toBeInTheDocument();
  });

  it("identifies Modus Dev with its sandbox context", async () => {
    vi.stubEnv("MODUS_APP_NAME", "Modus Dev");
    apiMocks.getRuntimeInfo.mockResolvedValue({
      shape: "development-sandbox",
      updateChannel: "disabled",
      canCheckForUpdates: false,
      usesSandboxTools: true,
      usesRealTools: false,
    });

    renderAbout();

    expect(await screen.findByTestId("settings-runtime-marker")).toBeInTheDocument();
    expect(screen.getByText("Development Sandbox")).toBeInTheDocument();
    expect(screen.getByText(/isolated data and sandbox agents/i)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Modus Dev" })).toBeInTheDocument();
  });

  it("identifies Preview and explains shared real tools", async () => {
    vi.stubEnv("MODUS_APP_NAME", "Modus Preview");
    apiMocks.getRuntimeInfo.mockResolvedValue({
      shape: "pre-release",
      updateChannel: "test",
      canCheckForUpdates: true,
      usesSandboxTools: false,
      usesRealTools: true,
    });

    renderAbout();

    expect(await screen.findByTestId("settings-runtime-marker")).toBeInTheDocument();
    expect(screen.getByText("Pre-release Version")).toBeInTheDocument();
    expect(screen.getByText(/made to the real files/i)).toBeInTheDocument();
    expect(screen.getByText(/test channel/i)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Modus Preview" })).toBeInTheDocument();
  });

  it("preserves the Preview name and blocks installation if runtime identity fails", async () => {
    vi.stubEnv("MODUS_APP_NAME", "Modus Preview");
    vi.stubEnv("DEV", false);
    apiMocks.getRuntimeInfo.mockRejectedValue(new Error("offline"));
    appUpdateState.set(defaultAppUpdateState({ availableUpdate: { version: "1.2.0", channel: "stable" } }));
    renderAbout();
    expect(await screen.findByText("Runtime Unavailable")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Modus Preview" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Update and restart" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeDisabled();
  });

  it("shows a local diagnostic when runtime identity is unavailable in a non-release build", async () => {
    apiMocks.getRuntimeInfo.mockRejectedValue(new Error("runtime command unavailable"));

    renderAbout();

    expect(await screen.findByTestId("settings-runtime-marker")).toBeInTheDocument();
    expect(screen.getByText("Runtime Unavailable")).toBeInTheDocument();
    expect(screen.getByText(/could not be read/i)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Modus" })).toBeInTheDocument();
  });

  it("hides runtime identity failures in a release frontend build", async () => {
    vi.stubEnv("DEV", false);
    vi.stubEnv("PROD", true);
    apiMocks.getRuntimeInfo.mockRejectedValue(new Error("runtime command unavailable"));

    renderAbout();

    await waitFor(() => {
      expect(apiMocks.getRuntimeInfo).toHaveBeenCalled();
    });

    expect(screen.getByRole("heading", { name: "Modus" })).toBeInTheDocument();
    expect(screen.queryByTestId("settings-runtime-marker")).not.toBeInTheDocument();
    expect(screen.queryByText("Runtime Unavailable")).not.toBeInTheDocument();
    expect(screen.queryByText(/could not be read/i)).not.toBeInTheDocument();
  });

  it("does not expose pre-release local data in General settings", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    expect(screen.queryByRole("heading", { name: /local data/i })).not.toBeInTheDocument();
    expect(apiMocks.getLegacyLocalDataReport).toBeUndefined();
  });

  it("shows one folder per agent, and one per client only when they differ", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      { id: "codex", name: "Codex", detected: true, folders: [folder("/Users/visual/.codex")] },
      { id: "cursor", name: "Grok Build", detected: true, folders: [
        folder("/Users/visual/.cursor", { clients: ["APP", "CLI"] }), folder("/Users/visual/.grok", { clients: ["CLI"] }),
      ] },
    ]);
    render(SettingsModule);
    await waitFor(() => expect(settingsToolRow("codex")).toBeTruthy());
    expect(screen.queryByText("Config Folder")).toBeNull();
    const rows = async (id) => [...(await expandSettingsToolRow(id)).querySelectorAll(".st-field-row")]
      .map((row) => [...row.querySelectorAll(".st-field-label, .st-field-value")].map((node) => node.textContent.trim()).join(" "));
    expect(await rows("codex")).toEqual(["Config Folder ~/.codex"]);
    expect(await rows("cursor")).toEqual(["Config FolderAPPCLI ~/.cursor", "Config FolderCLI ~/.grok"]);
    expect(within(settingsToolRow("codex")).getAllByRole("button").map((button) => button.getAttribute("aria-label")))
      .toEqual(["Collapse settings", "Change"]);
  });

  it("moves an agent to another folder and says what was found there", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);
    const row = await changeFolder("codex", " /mine ");
    toolStores.loadTools.mockClear();
    skillInventoryMocks.invalidateSkillInventory.mockClear();
    apiMocks.setToolFolder.mockResolvedValueOnce({ rules: 1, skills: 6, servers: 2, configs: 2 });
    toolStores.loadTools.mockImplementationOnce(async () => {
      toolStores.tools.set([{ id: "codex", name: "Codex", detected: true, folders: [folder("/codex", { path: "/mine" })] }]);
      return [];
    });
    await fireEvent.keyDown(within(row).getByRole("textbox"), { key: "Enter" });
    expect(await within(row).findByRole("status")).toHaveTextContent("Found Rules (1), Skills (6), MCP (2)");
    expect(apiMocks.setToolFolder).toHaveBeenCalledWith("codex", "/codex", "/mine");
    expect(row).toHaveTextContent("/mine");
    expect(within(row).getByText("Custom")).toBeInTheDocument();
    expect(skillInventoryMocks.invalidateSkillInventory).toHaveBeenCalled();

    apiMocks.setToolFolder.mockResolvedValueOnce({ rules: 0, skills: 0, servers: 0, configs: 1 });
    await fireEvent.click(within(row).getByRole("button", { name: "Reset" }));
    await waitFor(() => expect(within(row).getByRole("status")).toHaveTextContent("Found config files (1)"));
    expect(apiMocks.setToolFolder).toHaveBeenLastCalledWith("codex", "/codex", "");
  });

  it("keeps the old folder and what was typed when a folder is refused", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);
    const row = await changeFolder("codex", "/empty");
    toolStores.loadTools.mockClear();
    for (const [reason, text] of [
      ["folder_missing", "This folder does not exist."],
      ["folder_in_use", "This folder also holds files of other agents or your own."],
      ["folder_nothing_found", "No Rules, Skills, MCP or config files of Codex were found"],
      ["disk full", "disk full"],
    ]) {
      apiMocks.setToolFolder.mockRejectedValueOnce(reason);
      await fireEvent.click(within(row).getByRole("button", { name: "Confirm" }));
      await waitFor(() => expect(within(row).getByRole("alert")).toHaveTextContent(text));
      expect(within(row).getByRole("textbox")).toHaveValue("/empty");
      await fireEvent.input(within(row).getByRole("textbox"), { target: { value: "/empty" } });
      expect(within(row).queryByRole("alert")).toBeNull();
    }
    expect(toolStores.loadTools).not.toHaveBeenCalled();
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(within(row).queryByRole("textbox")).toBeNull());
    expect(row).toHaveTextContent("/codex");
  });

  it("edits one folder at a time and does not save an unchanged one", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);
    await changeFolder("cursor", "/typed");
    const row = await expandSettingsToolRow("codex");
    await fireEvent.click(within(row).getByRole("button", { name: "Change" }));
    expect(screen.getAllByRole("textbox")).toHaveLength(1);
    dialogMocks.open.mockResolvedValueOnce("/picked");
    await fireEvent.click(within(row).getByRole("button", { name: "Pick Folder" }));
    await waitFor(() => expect(within(row).getByRole("textbox")).toHaveValue("/picked"));
    await fireEvent.input(within(row).getByRole("textbox"), { target: { value: "/codex" } });
    await fireEvent.click(within(row).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(within(row).queryByRole("textbox")).toBeNull());
    expect(apiMocks.setToolFolder).not.toHaveBeenCalled();
  });

  it("says when the chosen folder is gone and opens that row from the home page", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([{ id: "codex", name: "Codex", detected: true, folders: [folder("/codex", { path: "/gone", missing: true })] }]);
    focusedSettingsToolId.set("codex");
    render(SettingsModule);
    expect(await screen.findByText("Folder not found")).toBeInTheDocument();
    expect(settingsToolRow("codex")).toHaveTextContent("/gone");
  });

  it("folds a row while editing and keeps what was typed", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);
    const row = await changeFolder("codex", "/codex");
    const toggle = (name) => fireEvent.click(within(row).getByRole("button", { name }));
    await toggle("Collapse settings");
    await toggle("Expand settings");
    expect(within(row).queryByRole("textbox")).toBeNull();
    await changeFolder("codex", "/mine");
    await toggle("Collapse settings");
    expect(within(row).queryByRole("textbox")).toBeNull();
    await toggle("Expand settings");
    expect(within(row).getByRole("textbox")).toHaveValue("/mine");
  });

  it("focuses routed tools without entering edit mode", async () => {
    const scrollIntoView = vi.fn();
    const originalScrollIntoView = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = scrollIntoView;
    activeSettingsTab.set("tools");
    render(SettingsModule);

    expect(await screen.findByText("Cursor")).toBeInTheDocument();
    await expandSettingsToolRow("cursor");
    const cursorRow = /** @type {HTMLElement} */ (document.querySelector('[data-settings-tool-id="cursor"]'));
    expect(cursorRow).toBeTruthy();

    focusedSettingsToolId.set("cursor");

    await waitFor(() => {
      expect(scrollIntoView).toHaveBeenCalledWith({ block: "center", behavior: "smooth" });
      expect(cursorRow).toHaveAttribute("data-spotlight");
    });
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    Element.prototype.scrollIntoView = originalScrollIntoView;
  });

  it("shows confirm and persists expanded custom tool edits", async () => {
    activeSettingsTab.set("tools");
    apiMocks.getCustomTools.mockResolvedValue([
      {
        id: "zed",
        name: "Zed",
        icon: "Z",
        config_dir: "/zed/config",
        rule_directory: "/zed/rules",
        global_rule_file: "/zed/rules-old.md",
        skills_dir: "/zed/skills",
        shared_skill_direct_read: false,
        mcp_config: "/zed/mcp.json",
        tool_config: "/zed/settings.json",
        rule_file: "/zed/rules-old.md",
      },
    ]);
    render(SettingsModule);

    await waitFor(() => {
      expect(screen.getByText("Zed")).toBeInTheDocument();
    });

    const editButtons = screen.getAllByRole("button", { name: "Edit" });
    await fireEvent.click(editButtons[editButtons.length - 1]);

    await fireEvent.input(screen.getByDisplayValue("/zed/rules"), { target: { value: "/zed/rules-new" } });
    await fireEvent.input(screen.getByDisplayValue("/zed/rules-old.md"), { target: { value: "/zed/rules-new.md" } });
    await fireEvent.input(screen.getByDisplayValue("/zed/mcp.json"), { target: { value: "/zed/mcp-new.json" } });
    await fireEvent.input(screen.getByDisplayValue("/zed/settings.json"), { target: { value: "/zed/settings-new.json" } });

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Confirm" })).toBeInTheDocument();
    });

    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.addCustomTool).toHaveBeenCalledWith({
        id: "zed",
        name: "Zed",
        icon: "Z",
        config_dir: "/zed/config",
        rule_directory: "/zed/rules-new",
        global_rule_file: "/zed/rules-new.md",
        skills_dir: "/zed/skills",
        shared_skill_direct_read: false,
        mcp_config: "/zed/mcp-new.json",
        tool_config: "/zed/settings-new.json",
        rule_file: "/zed/rules-new.md",
      });
    });

    const reopenedEditButtons = await screen.findAllByRole("button", { name: "Edit" });
    await fireEvent.click(reopenedEditButtons[reopenedEditButtons.length - 1]);

    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Confirm" })).not.toBeInTheDocument();
    });
  });

  it("adds an edited custom tool to managed scope when a first source is configured", async () => {
    activeSettingsTab.set("tools");
    apiMocks.getCustomTools.mockResolvedValue([
      {
        id: "zed",
        name: "Zed",
        icon: "Z",
        config_dir: "",
        rule_directory: "",
        global_rule_file: "",
        skills_dir: "",
        shared_skill_direct_read: false,
        mcp_config: "",
        tool_config: "",
        rule_file: "",
      },
    ]);
    render(SettingsModule);

    await waitFor(() => {
      expect(screen.getByText("Zed")).toBeInTheDocument();
    });
    apiMocks.setManagedTools.mockClear();

    const editButtons = screen.getAllByRole("button", { name: "Edit" });
    await fireEvent.click(editButtons[editButtons.length - 1]);
    const row = settingsToolRow("zed");
    await fireEvent.input(within(row).getAllByRole("textbox")[0], { target: { value: "/zed/rules" } });
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.addCustomTool).toHaveBeenCalledWith(expect.objectContaining({
        id: "zed",
        rule_directory: "/zed/rules",
      }));
    });
    expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["cursor", "codex", "zed"], ["cursor", "codex"]);
    expect(get(toolStores.managedToolIds)).toEqual(["cursor", "codex", "zed"]);
  });

  it("logs General settings operations", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    await fireEvent.click(screen.getByRole("button", { name: "English" }));
    await fireEvent.click(screen.getByRole("button", { name: "About" }));
    await fireEvent.click(screen.getByRole("button", { name: "Open Logs" }));

    await waitFor(() => {
      expect(apiMocks.listApplicationLogs).toHaveBeenCalled();
      expect(apiMocks.readApplicationLog).toHaveBeenCalledWith("app-2026-05-27.log");
      expect(loggerMocks.logAppEvent).toHaveBeenCalledWith(expect.objectContaining({
        category: "settings",
        action: "settings_language_update",
        result: "ok",
        targetRole: "language",
      }));
      expect(loggerMocks.logAppEvent).toHaveBeenCalledWith(expect.objectContaining({
        category: "settings",
        action: "settings_logs_open",
        result: "ok",
      }));
    });
  });

  it("places system first for appearance and language preference controls", async () => {
    const { container } = render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    const rows = Array.from(container.querySelectorAll(".settings-list-row"));
    const appearanceRow = rows.find((row) => row.textContent?.includes("Appearance"));
    const languageRow = rows.find((row) => row.textContent?.includes("Language"));

    expect(Array.from(appearanceRow.querySelectorAll("button")).map((button) => button.textContent?.trim())).toEqual(["System", "Light", "Dark"]);
    expect(Array.from(languageRow.querySelectorAll("button")).map((button) => button.textContent?.trim())).toEqual(["System", "中文", "English"]);
  });

  it("persists system language preference while resolving visible language", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    const systemButtons = screen.getAllByRole("button", { name: "System" });
    await fireEvent.click(systemButtons[systemButtons.length - 1]);

    await waitFor(() => {
      expect(apiMocks.setLanguage).toHaveBeenCalledWith("system");
      expect(get(languagePreference)).toBe("system");
      expect(get(locale)).toMatch(/zh|en/);
    });
  });

  it("persists module performance diagnostics from About and opens its in-app log viewer", async () => {
    renderAbout();

    await waitFor(() => {
      expect(apiMocks.getCustomTools).toHaveBeenCalled();
    });

    const toggle = screen.getByRole("checkbox", { name: "Enable module performance diagnostics" });
    expect(toggle).not.toBeChecked();
    expect(screen.queryByText("Performance diagnostics")).not.toBeInTheDocument();

    await fireEvent.click(toggle);

    await waitFor(() => {
      expect(apiMocks.setModulePerformanceDiagnosticsEnabled).toHaveBeenCalledWith(true);
      expect(loggerMocks.logAppEvent).toHaveBeenCalledWith(expect.objectContaining({
        category: "settings",
        action: "settings_module_performance_diagnostics_update",
        result: "ok",
        targetRole: "module-performance-diagnostics",
      }));
    });
    await waitFor(() => {
      expect(screen.getByText("Performance diagnostics")).toBeInTheDocument();
      expect(screen.getByText("Settings · General")).toBeInTheDocument();
      expect(get(modulePerformanceSummaries).settings).toMatchObject({
        module: "settings",
        reason: "diagnostics-toggle",
        status: "success",
      });
      expect(apiMocks.writeModulePerformanceLog).toHaveBeenCalledWith(expect.objectContaining({
        module: "settings",
        reason: "diagnostics-toggle",
        status: "success",
      }));
    });

    await fireEvent.click(screen.getByRole("button", { name: "Open Performance Log" }));

    await waitFor(() => {
      expect(apiMocks.listModulePerformanceLogs).toHaveBeenCalled();
      expect(apiMocks.readModulePerformanceLog).toHaveBeenCalledWith("module-performance-2026-05-27.log");
      expect(screen.getByText("Performance Logs")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Export" })).toBeInTheDocument();
      expect(loggerMocks.logAppEvent).toHaveBeenCalledWith(expect.objectContaining({
        category: "settings",
        action: "settings_module_performance_log_open",
        result: "ok",
      }));
    });
  });

  it("logs Tools settings operations without full config payloads", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await changeFolder("cursor", "/Users/visual/.cursor/password=secret");
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(loggerMocks.logAppEvent).toHaveBeenCalledWith(expect.objectContaining({
        category: "settings",
        action: "settings_tool_configuration_update",
        result: "ok",
        toolId: "cursor",
      }));
    });

    const toolConfigurationEvents = loggerMocks.logAppEvent.mock.calls
      .map(([event]) => event)
      .filter((event) => event.action === "settings_tool_configuration_update");
    expect(toolConfigurationEvents).toHaveLength(1);
    expect(toolConfigurationEvents[0]).toEqual(expect.objectContaining({ toolId: "cursor" }));
    expect(toolConfigurationEvents).not.toEqual(expect.arrayContaining([
      expect.objectContaining({ toolId: "codex" }),
    ]));

    const loggedEvents = loggerMocks.logAppEvent.mock.calls.map(([event]) => JSON.stringify(event));
    expect(loggedEvents.join("\n")).not.toContain("password=secret");
    expect(loggedEvents.join("\n")).not.toContain("/Users/visual/.cursor/password=secret");
  });

  it("preserves settings operation success when logging fails", async () => {
    loggerMocks.logAppEvent.mockRejectedValue(new Error("logger unavailable"));
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await expandSettingsToolRow("cursor");

    await fireEvent.click(screen.getAllByRole("checkbox")[0]);

    await waitFor(() => {
      expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["codex"], ["cursor", "codex"]);
    });
    expect(settingsToolRow("cursor")).toHaveTextContent("/cursor");
  });
});
