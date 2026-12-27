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
  skipAvailableAppUpdate: vi.fn(),
}));

const apiMocks = vi.hoisted(() => ({
  addCustomTool: vi.fn(),
  exportApplicationLogs: vi.fn(),
  exportModulePerformanceLogs: vi.fn(),
  getCustomTools: vi.fn(),
  getInjectionTargets: vi.fn(),
  getManagedTools: vi.fn(),
  getModulePerformanceDiagnosticsEnabled: vi.fn(),
  getRuntimeInfo: vi.fn(),
  getSkillPerformanceDiagnosticsEnabled: vi.fn(),
  getToolCapabilityOverrides: vi.fn(),
  getToolPaths: vi.fn(),
  getTranslationProviderConfig: vi.fn(),
  listApplicationLogs: vi.fn(),
  listModulePerformanceLogs: vi.fn(),
  readApplicationLog: vi.fn(),
  readModulePerformanceLog: vi.fn(),
  removeCustomTool: vi.fn(),
  setInjectionTarget: vi.fn(),
  setLanguage: vi.fn(),
  setManagedTools: vi.fn(),
  setModulePerformanceDiagnosticsEnabled: vi.fn(),
  setSkillPerformanceDiagnosticsEnabled: vi.fn(),
  setTheme: vi.fn(),
  setToolCapabilityOverrides: vi.fn(),
  setToolPath: vi.fn(),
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

  async function editSettingsToolRow(toolId) {
    await waitFor(() => {
      expect(settingsToolRow(toolId)).toBeTruthy();
    });
    const row = settingsToolRow(toolId);
    await fireEvent.click(within(row).getByRole("button", { name: "Edit" }));
    return row;
  }

  beforeEach(() => {
    locale.set("en");
    languagePreference.set("en");
    activeSettingsTab.set("general");
    focusedSettingsToolId.set(null);
    toolStores.tools.set([
      { id: "cursor", name: "Cursor", detected: true, config_dir: "/cursor/config", skills_dir: "/cursor/skills" },
      { id: "codex", name: "Codex", detected: true, config_dir: "/codex/config", skills_dir: "/codex/skills" },
    ]);
    toolStores.managedToolIds.set(["cursor", "codex"]);
    toolStores.theme.set("system");
    toolStores.loadTools.mockResolvedValue([]);
    apiMocks.getToolPaths.mockResolvedValue({
      cursor: { config_dir: "/cursor/config", skills_dir: "/cursor/skills" },
      codex: { config_dir: "/codex/config", skills_dir: "/codex/skills" },
    });
    apiMocks.getInjectionTargets.mockResolvedValue({
      cursor: "/cursor/rules.md",
      codex: "/codex/rules.md",
    });
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({});
    apiMocks.getCustomTools.mockResolvedValue([]);
    apiMocks.getManagedTools.mockResolvedValue(["cursor", "codex"]);
    apiMocks.getModulePerformanceDiagnosticsEnabled.mockResolvedValue(false);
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
    apiMocks.setToolPath.mockResolvedValue(undefined);
    apiMocks.setInjectionTarget.mockResolvedValue(undefined);
    apiMocks.setToolCapabilityOverrides.mockResolvedValue(undefined);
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

  it("only shows the add-tool action in the Tools section", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });

    expect(screen.queryByLabelText("Add Custom Agent")).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: "Agents" }));

    expect(screen.getByLabelText("Add Custom Agent")).toBeInTheDocument();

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
      expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["cursor"]);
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
      expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["cursor", "codex"]);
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

  it("creates a custom tool with expanded configuration fields and pickers", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });
    toolStores.loadTools.mockClear();
    apiMocks.setManagedTools.mockClear();

    await fireEvent.click(screen.getByLabelText("Add Custom Agent"));
    const dialog = screen.getByRole("dialog");

    expect(
      within(dialog).getByText(
        "Custom agents use generic sources. Confirm that the target agent actually reads these Rules, Skills, MCP, or configuration files.",
      ),
    ).toBeInTheDocument();
    expect(
      within(dialog).getByText(
        "Fill at least one configuration item to connect Rules, Skills, MCP, or Config modules; you can still save an empty draft.",
      ),
    ).toBeInTheDocument();

    for (const input of within(dialog).getAllByRole("textbox")) {
      expect(input).not.toHaveAttribute("placeholder");
    }

    const nameInput = within(dialog).getByLabelText("Name");
    const confirmButton = within(dialog).getByRole("button", { name: "Confirm" });
    expect(within(dialog).getByText("*")).toBeInTheDocument();
    expect(nameInput).toBeRequired();
    expect(confirmButton).toBeDisabled();

    await fireEvent.input(nameInput, { target: { value: "Nova Tool" } });
    expect(confirmButton).toBeEnabled();

    dialogMocks.open
      .mockResolvedValueOnce("/picked/rules")
      .mockResolvedValueOnce("/picked/global.md");
    await fireEvent.click(within(dialog).getAllByRole("button", { name: "Pick Folder" })[0]);
    await fireEvent.click(within(dialog).getAllByRole("button", { name: "Pick File" })[0]);
    await waitFor(() => {
      expect(
        within(dialog).getByText("At least one configuration item is filled. Saving will connect the matching feature module."),
      ).toBeInTheDocument();
    });

    await fireEvent.input(within(dialog).getByLabelText("Skills Directory"), { target: { value: "/picked/skills" } });
    await fireEvent.input(within(dialog).getByLabelText("MCP Configuration"), { target: { value: "/picked/mcp.json" } });
    await fireEvent.input(within(dialog).getByLabelText("Agent Configuration"), { target: { value: "/picked/settings.json" } });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Direct" }));
    await fireEvent.click(confirmButton);

    await waitFor(() => {
      expect(apiMocks.addCustomTool).toHaveBeenCalledWith({
        id: "nova_tool",
        name: "Nova Tool",
        icon: "wrench",
        config_dir: "",
        rule_directory: "/picked/rules",
        global_rule_file: "/picked/global.md",
        skills_dir: "/picked/skills",
        shared_skill_direct_read: true,
        mcp_config: "/picked/mcp.json",
        tool_config: "/picked/settings.json",
        rule_file: "/picked/global.md",
      });
    });
    expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["cursor", "codex", "nova_tool"]);
    expect(get(toolStores.managedToolIds)).toEqual(["cursor", "codex", "nova_tool"]);
    expect(toolStores.loadTools).toHaveBeenCalledTimes(1);
  });

  it("keeps empty custom tool definitions outside managed scope", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });
    toolStores.loadTools.mockClear();
    apiMocks.setManagedTools.mockClear();

    await fireEvent.click(screen.getByLabelText("Add Custom Agent"));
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
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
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

  it("shows Modus About copy without account or license actions", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });

    expect(screen.getByText("About Modus")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /License|Account/i })).not.toBeInTheDocument();
  });

  it("opens the project GitHub page from About", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });

    await fireEvent.click(screen.getByRole("button", { name: "GitHub" }));

    await waitFor(() => {
      expect(openerMocks.openUrl).toHaveBeenCalledWith("https://github.com/leon4z/Modus");
    });
  });

  it("opens the new issue page from About", async () => {
    render(SettingsModule);

    await fireEvent.click(await screen.findByRole("button", { name: "Send Feedback" }));

    await waitFor(() => {
      expect(openerMocks.openUrl).toHaveBeenCalledWith("https://github.com/leon4z/Modus/issues/new/choose");
    });
  });

  it("runs a manual app update check from About", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });

    const aboutRow = screen.getByText("About Modus").closest(".settings-list-row");
    expect(within(aboutRow).getAllByRole("button").map((button) => button.textContent.trim())).toEqual([
      "GitHub",
      "Send Feedback",
      "Check for Updates",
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
    render(SettingsModule);
    await waitFor(() => expect(screen.getByTestId("settings-update-status")).toHaveTextContent("Check your connection"));
    expect(screen.queryByRole("button", { name: "Update and restart" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Skip" })).toBeNull();
  });

  it("explains a rejected package and only offers a fresh check", async () => {
    appUpdateState.set(defaultAppUpdateState({ status: "failed", lastFailureSummary: "package" }));
    render(SettingsModule);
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
    render(SettingsModule);

    await waitFor(() => {
      expect(screen.getByText("Version 0.2.0 is available on the Release channel.")).toBeInTheDocument();
    });

    const aboutRow = screen.getByText("About Modus").closest(".settings-list-row");
    expect(screen.getByTestId("settings-update-status")).toHaveClass("settings-update-status--available");
    expect(within(aboutRow).getAllByRole("button").map((button) => button.textContent.trim())).toEqual([
      "GitHub",
      "Send Feedback",
      "Check for Updates",
      "Skip",
      "Update and restart",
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

    render(SettingsModule);

    expect(await screen.findByText("This runtime does not check for app updates.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeDisabled();
  });

  it("hides internal runtime labels in release Settings", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getRuntimeInfo).toHaveBeenCalled();
    });

    expect(screen.getByText("About Modus")).toBeInTheDocument();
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

    render(SettingsModule);

    expect(await screen.findByTestId("settings-runtime-marker")).toBeInTheDocument();
    expect(screen.getByText("Development Sandbox")).toBeInTheDocument();
    expect(screen.getByText(/isolated data and sandbox agents/i)).toBeInTheDocument();
    expect(screen.getByText("About Modus Dev")).toBeInTheDocument();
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

    render(SettingsModule);

    expect(await screen.findByTestId("settings-runtime-marker")).toBeInTheDocument();
    expect(screen.getByText("Pre-release Version")).toBeInTheDocument();
    expect(screen.getByText(/made to the real files/i)).toBeInTheDocument();
    expect(screen.getByText(/test channel/i)).toBeInTheDocument();
    expect(screen.getByText("About Modus Preview")).toBeInTheDocument();
  });

  it("preserves the Preview name and blocks installation if runtime identity fails", async () => {
    vi.stubEnv("MODUS_APP_NAME", "Modus Preview");
    vi.stubEnv("DEV", false);
    apiMocks.getRuntimeInfo.mockRejectedValue(new Error("offline"));
    appUpdateState.set(defaultAppUpdateState({ availableUpdate: { version: "1.2.0", channel: "stable" } }));
    render(SettingsModule);
    expect(await screen.findByText("Runtime Unavailable")).toBeInTheDocument();
    expect(screen.getByText("About Modus Preview")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Update and restart" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check for Updates" })).toBeDisabled();
  });

  it("shows a local diagnostic when runtime identity is unavailable in a non-release build", async () => {
    apiMocks.getRuntimeInfo.mockRejectedValue(new Error("runtime command unavailable"));

    render(SettingsModule);

    expect(await screen.findByTestId("settings-runtime-marker")).toBeInTheDocument();
    expect(screen.getByText("Runtime Unavailable")).toBeInTheDocument();
    expect(screen.getByText(/could not be read/i)).toBeInTheDocument();
    expect(screen.getByText("About Modus")).toBeInTheDocument();
  });

  it("hides runtime identity failures in a release frontend build", async () => {
    vi.stubEnv("DEV", false);
    vi.stubEnv("PROD", true);
    apiMocks.getRuntimeInfo.mockRejectedValue(new Error("runtime command unavailable"));

    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getRuntimeInfo).toHaveBeenCalled();
    });

    expect(screen.getByText("About Modus")).toBeInTheDocument();
    expect(screen.queryByTestId("settings-runtime-marker")).not.toBeInTheDocument();
    expect(screen.queryByText("Runtime Unavailable")).not.toBeInTheDocument();
    expect(screen.queryByText(/could not be read/i)).not.toBeInTheDocument();
  });

  it("does not expose pre-release local data in General settings", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });

    expect(screen.queryByRole("heading", { name: /local data/i })).not.toBeInTheDocument();
    expect(apiMocks.getLegacyLocalDataReport).toBeUndefined();
  });

  it("keeps tool editing scoped to a single row at a time", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await editSettingsToolRow("cursor");

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    });
    await fireEvent.input(screen.getByDisplayValue("/cursor/skills"), { target: { value: "/cursor/changed" } });
    const codexRow = settingsToolRow("codex");
    const secondEditButton = within(codexRow).getByRole("button", { name: "Edit" });
    expect(secondEditButton).toBeEnabled();

    await fireEvent.click(secondEditButton);

    await waitFor(() => {
      expect(screen.queryByDisplayValue("/cursor/changed")).not.toBeInTheDocument();
      expect(screen.getByDisplayValue("/codex/skills")).toBeInTheDocument();
    });
  });

  it("keeps tool details collapsed by default and uses icon actions in edit mode", async () => {
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await waitFor(() => {
      expect(settingsToolRow("cursor")).toBeTruthy();
    });
    expect(screen.queryByText("/cursor/skills")).not.toBeInTheDocument();

    await expandSettingsToolRow("cursor");
    expect(screen.getByText("/cursor/skills")).toBeInTheDocument();

    const expandButton = within(settingsToolRow("cursor")).getByRole("button", { name: "Collapse settings" });
    expect(expandButton).toHaveClass("st-row-expand-btn");
    expect(expandButton.querySelector("svg")).toHaveAttribute("width", "13");
    expect(expandButton.querySelector("svg")).toHaveAttribute("height", "13");

    const editButton = within(settingsToolRow("cursor")).getByRole("button", { name: "Edit" });
    expect(editButton).toHaveClass("icon-btn");
    expect(editButton).toHaveClass("st-row-action-btn");
    expect(editButton.textContent?.trim()).toBe("");

    await editSettingsToolRow("cursor");
    const cursorRow = settingsToolRow("cursor");
    const cancelButton = within(cursorRow).getByRole("button", { name: "Cancel" });
    expect(cancelButton).toHaveClass("icon-btn");
    expect(cancelButton).toHaveClass("st-row-action-btn");
    expect(cancelButton.textContent?.trim()).toBe("");

    const picker = within(cursorRow).getAllByRole("button", { name: "Pick Folder" })[0];
    expect(picker).toHaveClass("icon-btn");
    expect(picker).toHaveClass("st-picker-btn");
    expect(picker.querySelector("svg")).toHaveAttribute("width", "13");
    expect(picker.querySelector("svg")).toHaveAttribute("height", "13");

    const fieldRows = Array.from(cursorRow.querySelectorAll(".st-field-row"));
    const skillsRow = /** @type {HTMLElement} */ (fieldRows.find((fieldRow) => fieldRow.textContent?.includes("Skills Directory")));

    await fireEvent.input(within(skillsRow).getByDisplayValue("/cursor/skills"), { target: { value: "/cursor/skills-changed" } });
    const skillsResetButton = within(skillsRow).getByRole("button", { name: "Reset" });
    expect(skillsResetButton).toHaveClass("icon-btn");
    expect(skillsResetButton).toHaveClass("st-picker-btn");
    expect(skillsResetButton.textContent?.trim()).toBe("");
    await fireEvent.click(skillsResetButton);
    expect(within(skillsRow).getByDisplayValue("/cursor/skills")).toBeInTheDocument();

    await fireEvent.input(within(skillsRow).getByDisplayValue("/cursor/skills"), { target: { value: "/cursor/changed" } });
    const confirmButton = within(cursorRow).getByRole("button", { name: "Confirm" });
    expect(confirmButton).toHaveClass("icon-btn");
    expect(confirmButton).toHaveClass("st-row-action-btn");
    expect(confirmButton.textContent?.trim()).toBe("");

    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(within(cursorRow).queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    });
    expect(screen.queryByDisplayValue("/cursor/changed")).not.toBeInTheDocument();
  });

  it("shows directory paths or fixed files for all 16 built-in tools", async () => {
    activeSettingsTab.set("tools");
    const sources = [
      ["antigravity-2", [".gemini/config/rules"], ".gemini/GEMINI.md"],
      ["claude-code", [".claude/rules"], ".claude/CLAUDE.md"],
      ["codebuddy", [".codebuddy/rules"], ".codebuddy/CODEBUDDY.md"],
      ["codex", [], ".codex/AGENTS.md"],
      ["cursor", [".cursor/rules", ".grok/rules"], ".cursor/rules/AGENTS.mdc"],
      ["deepseek-harness", [], ".dsh/AGENTS.md"],
      ["github-copilot", [".copilot/instructions"], ".copilot/copilot-instructions.md"],
      ["hermes-agent", [], ".hermes/SOUL.md"],
      ["kiro", [".kiro/steering"], ".kiro/steering/AGENTS.md"],
      ["openclaw", [".openclaw/workspace", ".openclaw/workspace-mac"], ".openclaw/workspace/AGENTS.md"],
      ["opencode", [], ".config/opencode/AGENTS.md"],
      ["pi-agent", [], ".pi/agent/AGENTS.md"],
      ["qoder", [".qoder/rules"], ".qoder/AGENTS.md"],
      ["trae", [".trae/user_rules"], ".trae/user_rules/AGENTS.md"],
      ["trae-cn", [".trae-cn/user_rules"], ".trae-cn/user_rules/AGENTS.md"],
      ["workbuddy", [], ".workbuddy/user-123-personal/SOUL.md"],
    ];
    const capability = (path, format) => ({
      id: path, kind: "rule", scope: "global", access: "writable", format,
      source_path: "/home/" + path, source_confidence: "official_docs",
    });
    const tools = sources.map(([id, dirs, file]) => ({
      id, name: id, detected: true, config_dir: "/home/." + id,
      capabilities: [
        ...(file ? [capability(file, id === "cursor" ? "mdc" : "markdown")] : []),
        ...[...dirs].reverse().map(dir => capability(dir, dir === ".cursor/rules" ? "mdc" :
          id === "github-copilot" ? "instructions_markdown" : "directory")),
      ],
    }));
    toolStores.tools.set(tools);
    toolStores.managedToolIds.set(tools.map(tool => tool.id));
    apiMocks.getToolPaths.mockResolvedValue({});
    apiMocks.getInjectionTargets.mockResolvedValue({});
    render(SettingsModule);

    for (const [id, dirs, file] of sources) {
      const row = await expandSettingsToolRow(id);
      const field = within(row).getByText("Rule Directory").closest(".st-field-row");
      const expected = dirs.length ? "/home/" + dirs[0]
        : id === "workbuddy" ? "Fixed files (grouped by account)" : "Fixed files";
      expect(field.querySelector(".st-field-value").textContent.trim(), id).toBe(expected);
      if (file) expect(within(row).getByText("/home/" + file)).toBeInTheDocument();
    }
    locale.set("zh");
    expect(await screen.findByText("固定文件（按账户分组）")).toBeInTheDocument();
    expect(within(settingsToolRow("codex")).getByText("固定文件")).toBeInTheDocument();
  });

  it("shows only the default Grok Build directory when resetting a custom directory", async () => {
    activeSettingsTab.set("tools");
    const roots = ["/home/.cursor/rules", "/home/.grok/rules"];
    const custom = "/custom/rules";
    toolStores.tools.set([{
      id: "cursor", name: "Grok Build", detected: true, config_dir: "/home/.cursor",
      capabilities: [...roots, roots[0] + "/", "/project/rules", custom].map((path, i) => ({
        id: String(i), kind: "rule", access: "writable", format: "directory", source_path: path,
        scope: i === 3 ? "project" : "global",
        source_confidence: path === custom ? "user_configured" : "official_docs",
      })),
    }]);
    toolStores.managedToolIds.set(["cursor"]);
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      cursor: { customRuleSourceType: "directory", customRuleSourcePath: custom },
    });
    render(SettingsModule);
    const row = await expandSettingsToolRow("cursor");
    expect(await within(row).findByText(custom)).toBeInTheDocument();
    await fireEvent.click(within(row).getByRole("button", { name: "Reset Defaults" }));
    const dialog = await screen.findByRole("dialog");
    expect(dialog.querySelector(".reset-defaults-row .reset-defaults-value:last-child").textContent).toBe(roots[0]);
    await fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await editSettingsToolRow("cursor");
    const field = within(row).getByText("Rule Directory").closest(".st-field-row");
    await fireEvent.click(within(field).getByRole("button", { name: "Reset" }));
    expect(within(field).getByRole("textbox")).toHaveValue(roots[0]);
    await fireEvent.click(within(row).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith(
      "cursor", expect.objectContaining({ customRuleSourcePath: null })
    ));
  });

  it("shows fixed WorkBuddy files without an active target and keeps labels out of path inputs", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([{
      id: "workbuddy", name: "WorkBuddy", detected: true, config_dir: "/home/.workbuddy",
      capabilities: [{
        id: "identity-rule", kind: "rule", scope: "global", access: "writable", format: "markdown",
        source_path: "/home/.workbuddy/IDENTITY.md", source_confidence: "certified_local_product_behavior",
        action_evidence: [{ action: "read", supported: true }, { action: "edit", supported: true }],
      }],
    }]);
    toolStores.managedToolIds.set(["workbuddy"]);
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      workbuddy: { customRuleSourceType: "directory", customRuleSourcePath: "/custom/rules" },
    });
    render(SettingsModule);
    const row = await expandSettingsToolRow("workbuddy");
    expect(await within(row).findByText("/custom/rules")).toBeInTheDocument();
    await fireEvent.click(within(row).getByRole("button", { name: "Reset Defaults" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("Fixed files (grouped by account)")).toBeInTheDocument();
    await fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await editSettingsToolRow("workbuddy");
    const directory = within(row).getByPlaceholderText("Rule directory path");
    expect(directory).toHaveValue("/custom/rules");
    await fireEvent.input(directory, { target: { value: "" } });
    expect(directory).toHaveValue("");
    expect(within(row).getByPlaceholderText("Global Rule file path")).toHaveValue("");
    expect(apiMocks.setToolCapabilityOverrides).not.toHaveBeenCalled();
  });

  it("shows unsupported rule defaults while keeping local custom controls available", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        config_dir: "/cursor/config",
        skills_dir: "/cursor/skills",
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            source_confidence: "official_docs",
            notes: "Cursor User Rules are app-internal settings and do not expose a stable file-backed sync target.",
          },
        ],
      },
      {
        id: "trae",
        name: "Trae",
        detected: true,
        config_dir: "/trae/config",
        skills_dir: "",
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            source_confidence: "official_community",
            notes: "Trae global rules are not confirmed as a stable external file-backed target.",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["cursor", "trae"]);
    apiMocks.getInjectionTargets.mockResolvedValue({});

    render(SettingsModule);

    await expandSettingsToolRow("cursor");
    await expandSettingsToolRow("trae");
    expect((await screen.findAllByText("Unsupported")).length).toBeGreaterThanOrEqual(4);
    expect(screen.queryByText(/built-in user rules do not support file-form sync/)).not.toBeInTheDocument();

    await editSettingsToolRow("cursor");

    expect(screen.getByPlaceholderText("Rule directory path")).toBeInTheDocument();
    expect(screen.getByPlaceholderText("Global Rule file path")).toBeInTheDocument();
  });

  it("shows missing Global Rule target guidance without creating a target", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "trae",
        name: "Trae",
        detected: true,
        config_dir: "/trae/config",
        skills_dir: "",
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/trae/user_rules",
            source_confidence: "certified_local_product_behavior",
            action_evidence: [
              { action: "create", supported: true, evidence: "verified" },
              { action: "read", supported: true, evidence: "verified" },
            ],
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["trae"]);
    apiMocks.getToolPaths.mockResolvedValue({});
    apiMocks.getInjectionTargets.mockResolvedValue({});

    render(SettingsModule);

    await expandSettingsToolRow("trae");
    expect(await screen.findByText("/trae/user_rules")).toBeInTheDocument();
    expect(screen.getAllByText("Not configured").length).toBeGreaterThanOrEqual(1);
    expect(screen.queryByText("This agent does not support a Global Rule file")).not.toBeInTheDocument();
    expect(screen.queryByText("Missing target")).not.toBeInTheDocument();

    await editSettingsToolRow("trae");

    expect(screen.queryByPlaceholderText("Target file path for generic rule injection")).not.toBeInTheDocument();
    expect(screen.getByPlaceholderText("Global Rule file path")).toBeInTheDocument();
  });

  it("lets unsupported and unconfirmed rule fields be corrected with custom overrides", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "unsupported-rules",
        name: "Unsupported Rules",
        detected: true,
        config_dir: "/unsupported/config",
        skills_dir: "/unsupported/skills",
        capabilities: [
          {
            id: "rules",
            kind: "rule",
            scope: "global",
            access: "unsupported",
            format: "unknown",
            source_path: "",
            source_confidence: "certified_local_product_behavior",
            notes: "Local verification proved this tool does not support Rules management.",
          },
        ],
      },
      {
        id: "unknown-rules",
        name: "Unknown Rules",
        detected: true,
        config_dir: "/unknown/config",
        skills_dir: "/unknown/skills",
        capabilities: [
          {
            id: "rules",
            kind: "rule",
            scope: "global",
            access: "unknown",
            format: "unknown",
            source_path: "",
            source_confidence: "unknown",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["unsupported-rules", "unknown-rules"]);
    apiMocks.getToolPaths.mockResolvedValue({});
    apiMocks.getInjectionTargets.mockResolvedValue({
      "unsupported-rules": "/unsupported/legacy.md",
    });
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      "unsupported-rules": {
        customGlobalRuleTarget: "/unsupported/custom.md",
      },
    });

    render(SettingsModule);

    await expandSettingsToolRow("unsupported-rules");
    expect((await screen.findAllByText("Unsupported")).length).toBeGreaterThanOrEqual(2);
    expect(screen.queryByText("Rule management is not confirmed for this tool")).not.toBeInTheDocument();
    expect(screen.queryByText("Missing target")).not.toBeInTheDocument();
    expect(screen.queryByText("/unsupported/legacy.md")).not.toBeInTheDocument();
    expect(await screen.findByText("/unsupported/custom.md")).toBeInTheDocument();
    expect(screen.getAllByText("Custom").length).toBeGreaterThanOrEqual(1);

    await editSettingsToolRow("unsupported-rules");

    expect(screen.queryByPlaceholderText("Target file path for generic rule injection")).not.toBeInTheDocument();
    await fireEvent.input(screen.getByPlaceholderText("Rule directory path"), {
      target: { value: "/unsupported/rules" },
    });
    await fireEvent.input(screen.getByDisplayValue("/unsupported/custom.md"), {
      target: { value: "/unsupported/new-global.md" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("unsupported-rules", {
        customRuleSourceType: "directory",
        customRuleSourcePath: "/unsupported/rules",
        customGlobalRuleTarget: "/unsupported/new-global.md",
        customFiles: {},
        sharedSkillDirectRead: null,
      });
    });
  });

  it("shows direct shared Skill availability from certified defaults", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        supports_generic_skills: true,
        capabilities: [],
      },
    ]);
    toolStores.managedToolIds.set(["codex"]);

    render(SettingsModule);

    await expandSettingsToolRow("codex");
    expect(await screen.findByText("Direct")).toBeInTheDocument();
    expect(screen.queryByText(/Default:/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Current:/)).not.toBeInTheDocument();
    expect(screen.queryByText("Certified default")).not.toBeInTheDocument();
  });

  it("marks customized primary Skill directories", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "windsurf",
        name: "Windsurf",
        detected: true,
        config_dir: "/Users/visual/.codeium/windsurf1",
        default_config_dir: "/Users/visual/.codeium/windsurf",
        skills_dir: "/Users/visual/.codeium/windsurf/skills1",
        default_skills_dir: "/Users/visual/.codeium/windsurf/skills",
        supports_generic_skills: true,
      },
    ]);
    toolStores.managedToolIds.set(["windsurf"]);
    apiMocks.getToolPaths.mockResolvedValue({
      windsurf: {
        config_dir: "/Users/visual/.codeium/windsurf1",
        skills_dir: "/Users/visual/.codeium/windsurf/skills1",
      },
    });
    apiMocks.getInjectionTargets.mockResolvedValue({});
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({});

    render(SettingsModule);

    await expandSettingsToolRow("windsurf");
    expect(await screen.findByText("/Users/visual/.codeium/windsurf/skills1")).toBeInTheDocument();
    expect(screen.queryByText("/Users/visual/.codeium/windsurf1")).not.toBeInTheDocument();

    const row = /** @type {HTMLElement} */ (document.querySelector('[data-settings-tool-id="windsurf"]'));
    expect(row).toBeTruthy();
    const fieldRows = Array.from(row.querySelectorAll(".st-field-row"));
    const skillsRow = fieldRows.find((fieldRow) => fieldRow.textContent?.includes("Skills Directory"));
    expect(skillsRow).toHaveTextContent("Custom");
  });

  it("confirms and resets custom tool settings back to defaults", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "windsurf",
        name: "Windsurf",
        detected: true,
        config_dir: "/Users/visual/.codeium/windsurf",
        skills_dir: "/Users/visual/.codeium/windsurf/skills",
        supports_generic_skills: true,
        capabilities: [
          {
            id: "mcp-config",
            kind: "mcp",
            scope: "global",
            access: "writable",
            format: "json",
            source_path: "/Users/visual/.codeium/windsurf/mcp_config.json",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["windsurf"]);
    apiMocks.getToolPaths.mockResolvedValue({
      windsurf: {
        config_dir: "/Users/visual/.codeium/windsurf-custom",
        skills_dir: "/Users/visual/.codeium/windsurf/skills-custom",
      },
    });
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      windsurf: {
        customFiles: { "/Users/visual/.codeium/windsurf/mcp_config.json": "/Users/visual/.codeium/windsurf/custom-mcp.json" },
        sharedSkillDirectRead: false,
      },
    });
    apiMocks.getInjectionTargets.mockResolvedValue({});

    render(SettingsModule);

    const windsurfRow = await expandSettingsToolRow("windsurf");
    expect(windsurfRow).toHaveTextContent("Custom");
    const resetButton = within(windsurfRow).getByRole("button", { name: "Reset Defaults" });
    expect(resetButton).toHaveClass("icon-btn");
    expect(resetButton).toHaveClass("st-row-action-btn");
    expect(resetButton.textContent?.trim()).toBe("");

    await fireEvent.click(within(windsurfRow).getByRole("button", { name: "Edit" }));
    expect(within(windsurfRow).queryByRole("button", { name: "Reset Defaults" })).not.toBeInTheDocument();
    await fireEvent.click(within(windsurfRow).getByRole("button", { name: "Cancel" }));

    await fireEvent.click(within(windsurfRow).getByRole("button", { name: "Reset Defaults" }));

    const dialog = await screen.findByRole("dialog", { name: "Reset to Defaults" });
    expect(dialog).not.toHaveTextContent("Config Directory");
    expect(dialog).toHaveTextContent("Skills Directory");
    expect(dialog).toHaveTextContent("Shared Skills Support");
    expect(dialog).toHaveTextContent("MCP Configuration");
    expect(dialog).not.toHaveTextContent("/Users/visual/.codeium/windsurf-custom");
    expect(dialog).toHaveTextContent("/Users/visual/.codeium/windsurf/skills-custom");

    await fireEvent.click(within(dialog).getByRole("button", { name: "Reset" }));

    await waitFor(() => {
      expect(apiMocks.setToolPath).toHaveBeenCalledWith(
        "windsurf",
        "/Users/visual/.codeium/windsurf-custom",
        "/Users/visual/.codeium/windsurf/skills"
      );
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("windsurf", {
        customRuleSourceType: null,
        customRuleSourcePath: null,
        customGlobalRuleTarget: null,
        customFiles: {},
        sharedSkillDirectRead: null,
      });
      expect(skillInventoryMocks.invalidateSkillInventory).toHaveBeenCalledTimes(1);
    });
  });

  it("moves each source of Antigravity, and DeepSeek Harness as one folder", async () => {
    activeSettingsTab.set("tools");
    const mcp = (id, path, access, format) => ({
      id, kind: "mcp", scope: "global", access, format, source_path: path,
    });
    toolStores.tools.set([
      {
        id: "antigravity-2", name: "Antigravity", detected: true,
        capabilities: [mcp("antigravity-mcp", "/test/.gemini/config/mcp_config.json#mcpServers", "writable", "json")],
      },
      {
        id: "deepseek-harness", name: "DeepSeek Harness", detected: true,
        config_dir: "/test/.dsh", default_config_dir: "/test/.dsh", skills_dir: "/test/.dsh/skills", default_skills_dir: "/test/.dsh/skills",
        capabilities: [
          mcp("dsh-mcp-desktop", "/test/.dsh/profiles/desktop/cordis.patch.yml#cordis-desktop-servers", "read_only", "yaml"),
          mcp("dsh-mcp-home", "/test/.dsh/cordis.patch.yml#cordis-user-insert", "read_only", "yaml"),
        ],
      },
    ]);
    toolStores.managedToolIds.set(["antigravity-2", "deepseek-harness"]);
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      "deepseek-harness": { customFiles: { "/test/.dsh/cordis.patch.yml": "/ignored/mcp.json" } },
    });
    render(SettingsModule);
    const antigravity = await expandSettingsToolRow("antigravity-2");
    const dsh = await expandSettingsToolRow("deepseek-harness");
    expect(antigravity).toHaveTextContent("/test/.gemini/config/mcp_config.json");
    expect(dsh).toHaveTextContent("/test/.dsh/profiles/desktop/cordis.patch.yml");
    expect(dsh).toHaveTextContent("/test/.dsh/cordis.patch.yml");
    expect(dsh).not.toHaveTextContent("/ignored/mcp.json");
    await fireEvent.click(within(dsh).getByRole("button", { name: "Edit" }));
    expect(dsh.querySelector('input[placeholder="MCP configuration file path"]')).toBeNull();
    expect(dsh).toHaveTextContent("/test/.dsh/cordis.patch.yml");
    const folder = within(dsh).getByRole("textbox", { name: "Config Folder" });
    expect(folder).toHaveValue("/test/.dsh");
    await fireEvent.input(folder, { target: { value: "/mine/dsh" } });
    apiMocks.setToolPath.mockClear();
    await fireEvent.click(within(dsh).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolPath).toHaveBeenCalledWith("deepseek-harness", "/mine/dsh", ""));
    await waitFor(() => expect(within(dsh).getByRole("button", { name: "Edit" })).toBeInTheDocument());
    expect(dsh).toHaveTextContent("/test/.dsh/skills");


    await fireEvent.click(within(antigravity).getByRole("button", { name: "Edit" }));
    await fireEvent.input(within(antigravity).getByPlaceholderText("MCP configuration file path"), { target: { value: "/mine/mcp.json" } });
    await fireEvent.click(within(antigravity).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith(
      "antigravity-2", expect.objectContaining({ customFiles: { "/test/.gemini/config/mcp_config.json": "/mine/mcp.json" } })
    ));
  });

  it("moves OpenCode as one folder", async () => {
    activeSettingsTab.set("tools");
    const file = (kind, path) => ({ id: `${kind}-${path}`, kind, scope: "global", access: "writable", format: "jsonc", source_path: path });
    const root = "/test/.config/opencode";
    toolStores.tools.set([{
      id: "opencode", name: "OpenCode", detected: true,
      config_dir: root, default_config_dir: root, skills_dir: `${root}/skills`, default_skills_dir: `${root}/skills`,
      capabilities: ["opencode.json", "opencode.jsonc"].flatMap((name) => [
        file("mcp", `${root}/${name}#mcp`), file("ordinary_config", `${root}/${name}`),
      ]),
    }]);
    toolStores.managedToolIds.set(["opencode"]);
    // An earlier reset stored the default Skill folder, which must not stay behind.
    apiMocks.getToolPaths.mockResolvedValue({ opencode: { config_dir: root, skills_dir: `${root}/skills` } });
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({ opencode: { customFiles: { [`${root}/opencode.json`]: "/old/opencode.json" } } });
    render(SettingsModule);
    const row = await expandSettingsToolRow("opencode");
    await fireEvent.click(within(row).getByRole("button", { name: "Edit" }));
    expect(row).not.toHaveTextContent("/old/opencode.json");
    expect(row.querySelector('input[placeholder*="configuration file path"]')).toBeNull();
    await fireEvent.input(within(row).getByRole("textbox", { name: "Config Folder" }), { target: { value: "/mine/opencode" } });
    apiMocks.setToolPath.mockClear();
    await fireEvent.click(within(row).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolPath).toHaveBeenCalledWith("opencode", "/mine/opencode", ""));
    expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("opencode", expect.objectContaining({
      customFiles: {},
    }));
  });

  it("changes MCP and agent configuration together when they are one file", async () => {
    activeSettingsTab.set("tools");
    const file = (kind, path) => ({ id: kind, kind, scope: "global", access: "writable", format: "jsonc", source_path: path });
    toolStores.tools.set([{
      id: "openclaw", name: "OpenClaw", detected: true,
      capabilities: [file("mcp", "/test/openclaw.json#mcp.servers"), file("ordinary_config", "/test/openclaw.json")],
    }]);
    toolStores.managedToolIds.set(["openclaw"]);
    render(SettingsModule);
    const row = await expandSettingsToolRow("openclaw");
    await fireEvent.click(within(row).getByRole("button", { name: "Edit" }));
    expect(row).toHaveTextContent("MCP and agent configuration are in the same file");
    const mcp = within(row).getByPlaceholderText("MCP configuration file path");
    const config = within(row).getByPlaceholderText("Agent configuration file path");
    await fireEvent.input(mcp, { target: { value: "/mine/a.json" } });
    expect(config).toHaveValue("/mine/a.json");
    await fireEvent.input(config, { target: { value: "/test/openclaw.json" } });
    expect(within(row).queryAllByRole("button", { name: "Reset" })).toHaveLength(0);
    await fireEvent.input(config, { target: { value: "/mine/b.json" } });
    expect(mcp).toHaveValue("/mine/b.json");
    await fireEvent.click(within(row).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("openclaw", expect.objectContaining({
      customFiles: { "/test/openclaw.json": "/mine/b.json" },
    })));
  });

  it("moves one of several files and says which client reads it", async () => {
    activeSettingsTab.set("tools");
    const [app, ide] = ["/home/.qoder/settings.json", "/home/.qoder/mcp.json"];
    const file = (id, kind, path) => ({ id, kind, scope: "global", access: "writable", format: "jsonc", source_path: path });
    const agent = {
      id: "qoder", name: "Qoder", detected: true, config_dir: "/home/.qoder",
      capabilities: [
        file("qoder-cli-mcp", "mcp", `${app}#mcpServers`), file("mcp-config", "mcp", `${ide}#mcpServers`),
        file("ordinary-settings", "ordinary_config", app), file("ide-settings", "ordinary_config", "/home/ide/settings.json"),
      ],
    };
    toolStores.tools.set([agent]);
    toolStores.managedToolIds.set(["qoder"]);
    toolStores.loadTools.mockImplementation(async () => {
      toolStores.tools.set([{
        ...agent,
        capabilities: agent.capabilities.map((cap) => cap.id === "mcp-config" ? { ...cap, source_path: "/mine.json#mcpServers" } : cap),
        moved_files: [{ default_path: ide, path: "/mine.json", sources: ["mcp-config"], health: "missing" }],
      }]);
      return [];
    });
    render(SettingsModule);
    toolStores.tools.set([agent]);
    const row = await expandSettingsToolRow("qoder");
    const files = () => Array.from(row.querySelectorAll("[data-tool-file]")).map((el) => el.textContent.replace(/\s+/g, " ").trim());
    await editSettingsToolRow("qoder");
    const field = (name) => within(row).getByRole("textbox", { name });
    expect(field("Agent Configuration IDE")).toHaveValue("/home/ide/settings.json");
    await fireEvent.input(field("MCP Configuration IDE"), { target: { value: "/mine.json" } });
    expect(field("MCP Configuration APP / CLI")).toHaveValue(app);
    expect(within(row).getAllByRole("button", { name: "Reset" })).toHaveLength(1);
    await fireEvent.click(within(row).getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith(
      "qoder", expect.objectContaining({ customFiles: { [ide]: "/mine.json" } })
    ));
    await waitFor(() => expect(files()[1]).toBe("MCP Configuration IDE /mine.json Custom Missing"));
    expect(files()[0]).toBe(`MCP Configuration APP / CLI ${app}`);

    await editSettingsToolRow("qoder");
    await fireEvent.click(within(row).getByRole("button", { name: "Reset" }));
    expect(field("MCP Configuration IDE")).toHaveValue(ide);
  });

  it("folds a row while editing and keeps what was typed", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([{ id: "windsurf", name: "Windsurf", detected: true, config_dir: "/w", skills_dir: "/w/skills", default_skills_dir: "/w/skills", capabilities: [] }]);
    toolStores.managedToolIds.set(["windsurf"]);
    render(SettingsModule);
    const row = await editSettingsToolRow("windsurf");
    const toggle = (name) => fireEvent.click(within(row).getByRole("button", { name }));
    await toggle("Collapse settings");
    expect(within(row).queryByRole("textbox")).toBeNull();
    expect(within(row).getByRole("button", { name: "Edit" })).toBeInTheDocument();

    await toggle("Edit");
    await fireEvent.input(within(row).getByDisplayValue("/w/skills"), { target: { value: "/mine" } });
    await toggle("Collapse settings");
    expect(within(row).queryByRole("textbox")).toBeNull();
    expect(within(row).getByRole("button", { name: "Confirm" })).toBeInTheDocument();
    await toggle("Expand settings");
    expect(within(row).getByDisplayValue("/mine")).toBeInTheDocument();
  });

  it("does not mark redundant MCP defaults as custom", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "windsurf",
        name: "Windsurf",
        detected: true,
        config_dir: "/Users/visual/.codeium/windsurf",
        skills_dir: "/Users/visual/.codeium/windsurf/skills",
        default_skills_dir: "/Users/visual/.codeium/windsurf/skills",
        capabilities: [
          {
            id: "mcp-config",
            kind: "mcp",
            scope: "global",
            access: "writable",
            format: "json",
            source_path: "/Users/visual/.codeium/windsurf/mcp_config.json",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["windsurf"]);
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      windsurf: {
        customFiles: { "/Users/visual/.codeium/windsurf/mcp_config.json": "/Users/visual/.codeium/windsurf/mcp_config.json" },
      },
    });

    render(SettingsModule);

    const windsurfRow = await expandSettingsToolRow("windsurf");
    const fieldRows = Array.from(windsurfRow.querySelectorAll(".st-field-row"));
    const mcpRow = fieldRows.find((fieldRow) => fieldRow.textContent?.includes("MCP Configuration"));
    expect(mcpRow).toBeTruthy();
    expect(mcpRow).toHaveTextContent("/Users/visual/.codeium/windsurf/mcp_config.json");
    expect(mcpRow).not.toHaveTextContent("Custom");
    expect(within(windsurfRow).queryByRole("button", { name: "Reset Defaults" })).not.toBeInTheDocument();

    await editSettingsToolRow("windsurf");
    const mcpFilePicker = within(mcpRow).getByRole("button", { name: "Pick File" });
    expect(mcpFilePicker.closest(".st-field-actions")).toBeTruthy();
    await fireEvent.input(screen.getByDisplayValue("/Users/visual/.codeium/windsurf/skills"), {
      target: { value: "/Users/visual/.codeium/windsurf/skills2" },
    });
    await fireEvent.click(within(windsurfRow).getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("windsurf", {
        customRuleSourceType: null,
        customRuleSourcePath: null,
        customGlobalRuleTarget: null,
        customFiles: {},
        sharedSkillDirectRead: null,
      });
    });
  });

  it("keeps installed tools visible without showing default path health as Settings warnings", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        primary_config_health: "missing",
        primary_skills_health: "missing",
        config_dir: "/cursor/config",
        skills_dir: "/cursor/skills",
      },
      {
        id: "leftover",
        name: "Leftover",
        detected: false,
        primary_config_health: "missing",
        config_dir: "/leftover/config",
        skills_dir: "",
      },
    ]);
    toolStores.managedToolIds.set(["cursor", "leftover"]);

    render(SettingsModule);

    expect(await screen.findByText("Cursor")).toBeInTheDocument();
    expect(screen.queryByText("Installed")).not.toBeInTheDocument();
    await expandSettingsToolRow("cursor");
    expect(screen.queryByText("Config directory missing")).not.toBeInTheDocument();
    expect(screen.queryByText("Skills directory missing")).not.toBeInTheDocument();
    expect(screen.queryByText("Leftover")).not.toBeInTheDocument();
  });

  it("refreshes tool health when opening Tools settings before showing row-level reasons", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "kiro",
        name: "Kiro",
        detected: true,
        primary_config_health: "ok",
        primary_skills_health: "ok",
        config_dir: "/Users/visual/.kiro",
        skills_dir: "/Users/visual/.kiro/skills",
      },
    ]);
    toolStores.managedToolIds.set(["kiro"]);
    toolStores.loadTools.mockImplementationOnce(async () => {
      toolStores.tools.set([
        {
          id: "kiro",
          name: "Kiro",
          detected: true,
          primary_config_health: "missing",
          primary_skills_health: "missing",
          config_dir: "/Users/visual/.kiro",
          skills_dir: "/Users/visual/.kiro/skills",
        },
      ]);
      return [];
    });

    render(SettingsModule);

    expect(await screen.findByText("Kiro")).toBeInTheDocument();
    await expandSettingsToolRow("kiro");
    await waitFor(() => {
      expect(toolStores.loadTools).toHaveBeenCalled();
      expect(screen.queryByText("Skills directory missing")).not.toBeInTheDocument();
    });
  });

  it("focuses routed tools without entering edit mode or surfacing default path health", async () => {
    const scrollIntoView = vi.fn();
    const originalScrollIntoView = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = scrollIntoView;
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "cursor",
        name: "Cursor",
        detected: true,
        primary_config_health: "unreadable",
        primary_skills_health: "unreadable",
        config_dir: "/cursor/config",
        skills_dir: "/cursor/skills",
      },
      {
        id: "codex",
        name: "Codex",
        detected: true,
        primary_config_health: "ok",
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
      },
    ]);
    toolStores.managedToolIds.set(["cursor", "codex"]);

    render(SettingsModule);

    expect(await screen.findByText("Cursor")).toBeInTheDocument();
    await expandSettingsToolRow("cursor");
    const cursorRow = /** @type {HTMLElement} */ (document.querySelector('[data-settings-tool-id="cursor"]'));
    expect(cursorRow).toBeTruthy();
    expect(cursorRow).toHaveTextContent("/cursor/skills");
    expect(cursorRow).not.toHaveTextContent("Skills directory unreadable");

    focusedSettingsToolId.set("cursor");

    await waitFor(() => {
      expect(scrollIntoView).toHaveBeenCalledWith({ block: "center", behavior: "smooth" });
      expect(cursorRow).toHaveAttribute("data-spotlight");
    });
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    Element.prototype.scrollIntoView = originalScrollIntoView;
  });

  it("shows missing diagnostics consistently for custom source paths", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "claude-code",
        name: "Claude Code",
        detected: true,
        config_dir: "/Users/visual/.claude",
        skills_dir: "/Users/visual/.claude/skills1",
        default_skills_dir: "/Users/visual/.claude/skills",
        supports_generic_skills: true,
        rule_directory_health: "missing",
        global_rule_file_health: "missing",
        primary_skills_health: "missing",
        capabilities: [["mcp", ".claude.json"], ["ordinary_config", ".claude/settings.json"]].map(([kind, file]) => ({
          id: kind, kind, scope: "global", access: "writable", format: "json", source_path: `/Users/visual/${file}1`,
        })),
        moved_files: [["mcp", ".claude.json"], ["ordinary_config", ".claude/settings.json"]].map(([kind, file]) => ({
          default_path: `/Users/visual/${file}`, path: `/Users/visual/${file}1`, sources: [kind], health: "missing",
        })),
      },
    ]);
    toolStores.managedToolIds.set(["claude-code"]);
    apiMocks.getManagedTools.mockResolvedValue(["claude-code"]);
    apiMocks.getToolPaths.mockResolvedValue({
      "claude-code": {
        config_dir: "/Users/visual/.claude",
        skills_dir: "/Users/visual/.claude/skills1",
      },
    });
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      "claude-code": {
        customRuleSourcePath: "/Users/visual/.claude/rules1",
        customGlobalRuleTarget: "/Users/visual/.claude/CLAUDE.md1",
        customFiles: {
          "/Users/visual/.claude.json": "/Users/visual/.claude.json1",
          "/Users/visual/.claude/settings.json": "/Users/visual/.claude/settings.json1",
        },
      },
    });

    render(SettingsModule);

    const row = await expandSettingsToolRow("claude-code");

    await waitFor(() => {
      const missingLabels = Array.from(row.querySelectorAll(".st-field-attention")).map((label) =>
        label.textContent?.trim()
      );
      expect(missingLabels).toEqual(["Missing", "Missing", "Missing", "Missing", "Missing"]);
    });
  });

  it("marks user capability overrides and persists them through Settings", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        supports_generic_skills: true,
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["codex"]);
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      codex: {
        customGlobalRuleTarget: "/codex/CUSTOM.md",
        sharedSkillDirectRead: false,
      },
    });

    render(SettingsModule);

    await expandSettingsToolRow("codex");
    expect((await screen.findAllByText("/codex/CUSTOM.md")).length).toBeGreaterThanOrEqual(1);
    expect(screen.getAllByText("Custom").length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("Symlink")).toBeInTheDocument();
    expect(screen.queryByText(/Default:/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Current:/)).not.toBeInTheDocument();

    await editSettingsToolRow("codex");
    expect(screen.queryByRole("button", { name: "Default" })).not.toBeInTheDocument();
    const codexRow = settingsToolRow("codex");
    const fieldRows = Array.from(codexRow.querySelectorAll(".st-field-row"));
    const sharedSkillRow = fieldRows.find((fieldRow) => fieldRow.textContent?.includes("Shared Skills Support"));
    expect(sharedSkillRow).toBeTruthy();
    const sharedResetButton = within(sharedSkillRow).getByRole("button", { name: "Reset" });
    expect(sharedResetButton).toHaveClass("icon-btn");
    expect(sharedResetButton).toHaveClass("st-picker-btn");
    expect(sharedResetButton.closest(".st-field-actions")).toBeTruthy();
    expect(sharedResetButton.textContent?.trim()).toBe("");
    await fireEvent.click(sharedResetButton);
    expect(within(sharedSkillRow).queryByRole("button", { name: "Reset" })).not.toBeInTheDocument();

    const globalRuleRow = fieldRows.find((fieldRow) => fieldRow.textContent?.includes("Global Rule File"));
    expect(globalRuleRow).toBeTruthy();
    const resetButton = within(globalRuleRow).getByRole("button", { name: "Reset" });
    expect(resetButton).toHaveClass("icon-btn");
    expect(resetButton).toHaveClass("st-picker-btn");
    expect(resetButton.textContent?.trim()).toBe("");
    await fireEvent.click(resetButton);
    expect(screen.getByDisplayValue("/codex/AGENTS.md")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("codex", {
        customRuleSourceType: null,
        customRuleSourcePath: null,
        customGlobalRuleTarget: null,
        customFiles: {},
        sharedSkillDirectRead: null,
      });
    });
    expect(apiMocks.setInjectionTarget).not.toHaveBeenCalledWith("codex", "/codex/AGENTS.md");
  });

  it("keeps a TRAE Direct override when its native default is off", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([{
      id: "trae", name: "TRAE", detected: true,
      config_dir: "/home/.trae", skills_dir: "/home/.trae/skills",
      certified_shared_skill_direct_read: false,
      supports_generic_skills: true,
      capabilities: [{ id: "mcp-config", kind: "mcp", scope: "global", access: "writable", format: "json", source_path: "/home/default.json" }],
    }]);
    toolStores.managedToolIds.set(["trae"]);
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      "trae": { sharedSkillDirectRead: true, customFiles: { "/home/default.json": "/home/mcp.json" } },
    });
    render(SettingsModule);
    await editSettingsToolRow("trae");
    expect(within(settingsToolRow("trae")).getByRole("button", { name: "Direct" })).toHaveClass("active");
    await fireEvent.input(screen.getByDisplayValue("/home/mcp.json"), {
      target: { value: "/home/next.json" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith(
      "trae", expect.objectContaining({
        sharedSkillDirectRead: true, customFiles: { "/home/default.json": "/home/next.json" },
      }),
    ));
  });

  it("invalidates Skill inventory after saving shared Skill direct-read override changes", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        supports_generic_skills: true,
        capabilities: [],
      },
    ]);
    toolStores.managedToolIds.set(["codex"]);
    apiMocks.getToolPaths.mockResolvedValue({
      codex: { config_dir: "/codex/config", skills_dir: "/codex/skills" },
    });
    apiMocks.getInjectionTargets.mockResolvedValue({});
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({});

    render(SettingsModule);

    await editSettingsToolRow("codex");
    expect(await screen.findByText("Direct")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Symlink" }));
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("codex", {
        customRuleSourceType: null,
        customRuleSourcePath: null,
        customGlobalRuleTarget: null,
        customFiles: {},
        sharedSkillDirectRead: false,
      });
      expect(skillInventoryMocks.invalidateSkillInventory).toHaveBeenCalledTimes(1);
    });
  });

  it("persists source edits for detected tools that are not enabled for management", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set([]);
    apiMocks.getToolPaths.mockResolvedValue({
      codex: { config_dir: "/codex/config", skills_dir: "/codex/skills" },
    });
    apiMocks.getInjectionTargets.mockResolvedValue({});
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({});

    render(SettingsModule);

    await editSettingsToolRow("codex");
    await fireEvent.input(screen.getByDisplayValue("/codex/AGENTS.md"), {
      target: { value: "/codex/CUSTOM.md" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("codex", {
        customRuleSourceType: null,
        customRuleSourcePath: null,
        customGlobalRuleTarget: "/codex/CUSTOM.md",
        customFiles: {},
        sharedSkillDirectRead: null,
      });
    });
  });

  it("does not invalidate Skill inventory for unrelated Global Rule target changes", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        supports_generic_skills: true,
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["codex"]);
    apiMocks.getToolPaths.mockResolvedValue({
      codex: { config_dir: "/codex/config", skills_dir: "/codex/skills" },
    });
    apiMocks.getInjectionTargets.mockResolvedValue({});
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({});

    render(SettingsModule);

    await editSettingsToolRow("codex");
    expect(screen.getByDisplayValue("/codex/AGENTS.md")).toBeInTheDocument();
    await fireEvent.input(screen.getByDisplayValue("/codex/AGENTS.md"), { target: { value: "/codex/NEW.md" } });
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("codex", {
        customRuleSourceType: null,
        customRuleSourcePath: null,
        customGlobalRuleTarget: "/codex/NEW.md",
        customFiles: {},
        sharedSkillDirectRead: null,
      });
    });
    expect(skillInventoryMocks.invalidateSkillInventory).not.toHaveBeenCalled();
  });

  it("ignores stale configured Global Rule targets when a certified default exists", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["codex"]);
    apiMocks.getInjectionTargets.mockResolvedValue({
      codex: "/codex/legacy.md",
    });

    render(SettingsModule);

    await expandSettingsToolRow("codex");
    expect((await screen.findAllByText("/codex/AGENTS.md")).length).toBeGreaterThanOrEqual(1);
    expect(screen.queryByText("/codex/legacy.md")).not.toBeInTheDocument();
    expect(screen.queryByText("Default")).not.toBeInTheDocument();
  });

  it("keeps a pinned WorkBuddy file even while it matches the current account", async () => {
    activeSettingsTab.set("tools");
    const path = "/home/.workbuddy/user-123-personal/SOUL.md";
    toolStores.tools.set([{
      id: "workbuddy", name: "WorkBuddy", detected: true, config_dir: "/home/.workbuddy",
      skills_dir: "/home/.workbuddy/skills", certified_global_rule_target: path,
    }]);
    toolStores.managedToolIds.set(["workbuddy"]);
    apiMocks.getInjectionTargets.mockResolvedValue({ workbuddy: path });
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({ workbuddy: { customGlobalRuleTarget: path } });
    render(SettingsModule);
    await editSettingsToolRow("workbuddy");
    expect(await screen.findByDisplayValue(path)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Direct" }));
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith(
      "workbuddy", expect.objectContaining({ customGlobalRuleTarget: path })
    ));
  });

  it("does not persist certified default Global Rule targets during unrelated Settings saves", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "codex",
        name: "Codex",
        detected: true,
        config_dir: "/codex/config",
        skills_dir: "/codex/skills",
        supports_generic_skills: true,
        capabilities: [
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/codex/AGENTS.md",
            source_confidence: "official_docs",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["codex"]);
    apiMocks.getInjectionTargets.mockResolvedValue({
      codex: "/codex/AGENTS.md",
    });

    render(SettingsModule);

    await waitFor(() => expect(apiMocks.getInjectionTargets).toHaveBeenCalledTimes(1));
    await editSettingsToolRow("codex");
    expect(screen.getByDisplayValue("/codex/AGENTS.md")).toBeInTheDocument();
    await screen.findByRole("button", { name: "Symlink" });
    await fireEvent.click(screen.getByRole("button", { name: "Symlink" }));
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("codex", {
        customRuleSourceType: null,
        customRuleSourcePath: null,
        customGlobalRuleTarget: null,
        customFiles: {},
        sharedSkillDirectRead: false,
      });
    });
    expect(apiMocks.setInjectionTarget).not.toHaveBeenCalledWith("codex", "/codex/AGENTS.md");
  });

  it("shows capability source rows and persists independent custom paths", async () => {
    activeSettingsTab.set("tools");
    toolStores.tools.set([
      {
        id: "trae-cn",
        name: "Trae CN",
        detected: true,
        config_dir: "/trae/config",
        skills_dir: "/trae/skills",
        capabilities: [
          {
            id: "user-rules",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "directory",
            source_path: "/trae/rules",
            source_confidence: "certified_local_product_behavior",
            action_evidence: [
              { action: "read", supported: true, evidence: "verified" },
              { action: "create", supported: true, evidence: "verified" },
              { action: "save", supported: true, evidence: "verified" },
            ],
          },
          {
            id: "global-rule",
            kind: "rule",
            scope: "global",
            access: "writable",
            format: "markdown",
            source_path: "/trae/AGENTS.md",
            source_confidence: "official_docs",
            action_evidence: [
              { action: "inject", supported: true, evidence: "verified" },
            ],
          },
          {
            id: "mcp-config",
            kind: "mcp",
            scope: "global",
            access: "writable",
            format: "json",
            source_path: "/trae/mcp.json",
          },
          {
            id: "ordinary-config",
            kind: "ordinary_config",
            scope: "global",
            access: "writable",
            format: "json",
            source_path: "/trae/settings.json",
          },
        ],
      },
    ]);
    toolStores.managedToolIds.set(["trae-cn"]);
    apiMocks.getToolPaths.mockResolvedValue({
      "trae-cn": { config_dir: "/trae/config", skills_dir: "/trae/skills" },
    });
    apiMocks.getToolCapabilityOverrides.mockResolvedValue({
      "trae-cn": {
        customRuleSourceType: "directory",
        customRuleSourcePath: "/custom/rules",
        customGlobalRuleTarget: "/custom/rules/AGENTS.md",
        customFiles: { "/trae/mcp.json": "/custom/mcp.json", "/trae/settings.json": "/custom/settings.json" },
      },
    });

    render(SettingsModule);

    await expandSettingsToolRow("trae-cn");
    expect(await screen.findByText("/custom/rules")).toBeInTheDocument();
    expect(screen.getByText("/custom/rules/AGENTS.md")).toBeInTheDocument();
    expect(screen.getByText("/custom/mcp.json")).toBeInTheDocument();
    expect(screen.getByText("/custom/settings.json")).toBeInTheDocument();
    const labels = Array.from(
      document.querySelectorAll('[data-settings-tool-id="trae-cn"] .st-field-label')
    ).map((label) => label.textContent.trim());
    expect(labels.slice(0, 6)).toEqual([
      "Rule Directory",
      "Global Rule File",
      "Skills Directory",
      "Shared Skills Support",
      "MCP Configuration",
      "Agent Configuration",
    ]);
    expect(screen.getAllByText("Custom").length).toBeGreaterThanOrEqual(4);

    await editSettingsToolRow("trae-cn");
    await fireEvent.input(screen.getByDisplayValue("/custom/rules/AGENTS.md"), {
      target: { value: "/outside/AGENTS.md" },
    });
    await fireEvent.input(screen.getByDisplayValue("/custom/mcp.json"), {
      target: { value: "/outside/mcp.json" },
    });
    await fireEvent.input(screen.getByDisplayValue("/custom/settings.json"), {
      target: { value: "/outside/settings.json" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));

    await waitFor(() => {
      expect(apiMocks.setToolCapabilityOverrides).toHaveBeenCalledWith("trae-cn", {
        customRuleSourceType: "directory",
        customRuleSourcePath: "/custom/rules",
        customGlobalRuleTarget: "/outside/AGENTS.md",
        customFiles: { "/trae/mcp.json": "/outside/mcp.json", "/trae/settings.json": "/outside/settings.json" },
        sharedSkillDirectRead: null,
      });
    });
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
    await fireEvent.click(within(settingsToolRow("zed")).getByRole("button", { name: "Direct" }));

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
        shared_skill_direct_read: true,
        mcp_config: "/zed/mcp-new.json",
        tool_config: "/zed/settings-new.json",
        rule_file: "/zed/rules-new.md",
      });
    });

    const reopenedEditButtons = screen.getAllByRole("button", { name: "Edit" });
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
    expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["cursor", "codex", "zed"]);
    expect(get(toolStores.managedToolIds)).toEqual(["cursor", "codex", "zed"]);
  });

  it("logs General settings operations", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });

    await fireEvent.click(screen.getByRole("button", { name: "English" }));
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
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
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
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
    });

    const systemButtons = screen.getAllByRole("button", { name: "System" });
    await fireEvent.click(systemButtons[systemButtons.length - 1]);

    await waitFor(() => {
      expect(apiMocks.setLanguage).toHaveBeenCalledWith("system");
      expect(get(languagePreference)).toBe("system");
      expect(get(locale)).toMatch(/zh|en/);
    });
  });

  it("persists module performance diagnostics from General settings and opens its in-app log viewer", async () => {
    render(SettingsModule);

    await waitFor(() => {
      expect(apiMocks.getToolPaths).toHaveBeenCalled();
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

    await editSettingsToolRow("cursor");
    await fireEvent.input(screen.getByDisplayValue("/cursor/skills"), { target: { value: "/Users/visual/.cursor/password=secret/skills" } });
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
    expect(loggedEvents.join("\n")).not.toContain("/Users/visual/.cursor/password=secret/skills");
  });

  it("preserves settings operation success when logging fails", async () => {
    loggerMocks.logAppEvent.mockRejectedValue(new Error("logger unavailable"));
    activeSettingsTab.set("tools");
    render(SettingsModule);

    await expandSettingsToolRow("cursor");

    await fireEvent.click(screen.getAllByRole("checkbox")[0]);

    await waitFor(() => {
      expect(apiMocks.setManagedTools).toHaveBeenCalledWith(["codex"]);
    });
    expect(screen.getAllByText("/cursor/skills").length).toBeGreaterThanOrEqual(1);
  });
});
