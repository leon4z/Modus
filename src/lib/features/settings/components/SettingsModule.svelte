<script>
  // SettingsModule owns the Settings page behavior while the main page remains the section shell.
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import OnlineTranslationSettings from "./OnlineTranslationSettings.svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import ContentEditor from "$lib/shared/components/ContentEditor.svelte";
  import FileViewerShell from "$lib/shared/components/FileViewerShell.svelte";
  import ModulePerformanceBar from "$lib/shared/diagnostics/ModulePerformanceBar.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { holdUnsavedChanges } from "$lib/shared/unsavedChanges.js";
  import ConfirmDialog from "$lib/shared/components/ConfirmDialog.svelte";
  import { onMount, tick } from "svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { spotlight } from "$lib/shared/utils/spotlight.js";
  import {
    ALargeSmall, House,
    AlertTriangle,
    ChevronDown,
    ChevronRight,
    ChevronUp,
    Check,
    Download,
    Eye,
    EyeOff,
    FileText,
    Folder,
    Languages,
    LoaderCircle,
    Pencil,
    Plus,
    RotateCcw,
    Settings2,
    Wrench,
    X,
  } from "lucide-svelte";
  import { detectedTools, managedToolIds, managedTools, theme } from "$lib/features/tools/index.js";
  import { UI_SCALES, changeUiScale, uiScale } from "$lib/features/settings/stores/uiScale.js";
  import { HOME_VIEWS, changeHomeView, homeView } from "$lib/features/settings/stores/homeView.js";
  import { activeSettingsTab, focusedSettingsToolId } from "$lib/features/settings/stores/settingsPage.js";
  import {
    appUpdateFailureKey,
    appUpdateState,
    loadAppUpdateState,
    restartIntoAppUpdate,
    runAppUpdateCheck,
    skipAvailableAppUpdate,
    updateAndRestart,
  } from "$lib/features/appUpdates/index.js";
  import { applicationName, applyLanguagePreference, languagePreference, t } from "$lib/shared/i18n/index.js";
  import {
    defaultTranslationProviderState as defaultTranslationProviderConfig,
    normalizeTranslationProviderState as normalizeTranslationProviderConfig,
    setTranslationProviderState,
    translationErrorKey,
  } from "$lib/features/settings/stores/translationProvider.js";
  import { getVisualVerificationState, isVisualVerificationMode } from "$lib/dev/visualVerification/fixtures.js";
  import { logAppEvent } from "$lib/shared/logging/appLogger.js";
  import {
    getRuntimeInfo,
    getModulePerformanceDiagnosticsEnabled,
    getTranslationProviderConfig,
    getSystemTranslationStatus,
    setTranslationProviderConfig,
    setTranslationApiKey,
    testTranslationProvider,
    checkOnlineTranslationServices,
    setModulePerformanceDiagnosticsEnabled,
    setLanguage,
    setTheme,
  } from "$lib/features/settings/api/settings.js";
  import {
    exportApplicationLogs,
    exportModulePerformanceLogs,
    listApplicationLogs,
    listModulePerformanceLogs,
    readApplicationLog,
    readModulePerformanceLog,
  } from "$lib/shared/logging/api.js";
  import { readableLog } from "$lib/shared/logging/readableLog.js";
  import {
    beginModulePerformanceRun,
    finishAndRecordModulePerformanceRun,
    markModulePerformance,
    MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE,
    MODULE_PERFORMANCE_ROLE_INTERACTIVE,
    MODULE_PERFORMANCE_ROLE_VISIBLE,
    setModulePerformanceCounters,
    setModulePerformanceDiagnosticsEnabledState,
    trackModulePerformanceRequest,
    updateModulePerformanceSummary,
  } from "$lib/shared/diagnostics/modulePerformance.js";
  import {
    addCustomTool,
    findFolderSources,
    getCustomTools,
    getManagedTools,
    loadTools,
    removeCustomTool,
    setManagedTools,
    setToolFolder,
  } from "$lib/features/tools/index.js";
  import { invalidateSkillInventory } from "$lib/features/skills/index.js";

  const PROJECT_GITHUB_URL = "https://github.com/leon4z/Modus";
  const FEEDBACK_URL = `${PROJECT_GITHUB_URL}/issues/new/choose`;

  let settingsMsg = $state("");
  let settingsSaving = $state(false);
  /** @type {{ toolId: string, folder: string, value: string, error: string } | null} */
  let folderEdit = $state(null);
  /** @type {{ toolId: string, folder: string, text: string } | null} */
  let folderResult = $state(null);
  /** @type {string | null} 工具配置同一时间仅一行处于编辑态 */
  let settingsEditingId = $state(/** @type {string | null} */ (null));
  /** @type {any[]} 与 customTools 同步，用于取消编辑时还原 rule_file 等 */
  let customToolsBaseline = $state(/** @type {any[]} */ []);
  /** @type {any[]} */
  let customTools = $state([]);
  let modulePerformanceDiagnosticsEnabled = $state(false);
  let modulePerformancePreferenceVersion = 0;
  let translationProviderConfig = $state(defaultTranslationProviderConfig());
  let translationProviderOriginal = $state(defaultTranslationProviderConfig());
  let translationProviderLoaded = $state(false);
  let translationApiKeyDraft = $state("");
  let translationApiKeyVisible = $state(false);
  let translationConfigSaving = $state(false);
  let translationConfigTesting = $state(false);
  let checkingService = $state(/** @type {string | null} */ (null));
  let translationConfigMsg = $state(/** @type {{ key: string, vars?: Record<string, any> } | null} */ (null));
  let translationSettingsExpanded = $state(false);
  /** @type {any} */
  let confirmDialog = $state(null);
  let systemPackStatus = $state("checking");
  let systemTestStage = $state("preparing");
  let systemProbe = 0;
  let showSystemPacks = $derived(translationSettingsExpanded && $activeSettingsTab === "general"
    && translationProviderConfig.mode === "system");
  /** @type {null | "application" | "modulePerformance"} */
  let activeLogViewer = $state(null);
  /** @type {any[]} */
  let logFiles = $state([]);
  let selectedLogId = $state("");
  let logContent = $state("");
  let logLoading = $state(false);
  let logTruncated = $state(false);
  let logExporting = $state(false);
  let showAddTool = $state(false);
  let newTool = $state(createEmptyCustomToolDraft());
  let expandedSettingsToolIds = $state(new Set());
  /** Set once the folder in the dialog has been looked at. @type {{ folder: string, found: Record<string, string>, error: string } | null} */
  let newToolLookup = $state(null);
  /** The latest lookup, so that saving waits for it. */
  let newToolLooking = Promise.resolve();
  let runtimeInfo = $state(defaultRuntimeInfo());
  let runtimeInfoLoadFailed = $state(false);
  let runtimeInfoReady = $state(false);

  if (isVisualVerificationMode() && getVisualVerificationState() === "settings-tools") {
    activeSettingsTab.set("tools");
  }

  let settingsDirty = $derived(JSON.stringify(customTools) !== JSON.stringify(customToolsBaseline));
  let customToolIds = $derived(new Set(customTools.map((/** @type {any} */ tool) => tool.id)));
  let builtInSettingsTools = $derived($detectedTools.filter((/** @type {any} */ tool) => !customToolIds.has(tool.id)));
  let settingsDiagnosticsModule = $derived($activeSettingsTab === "tools" ? "tools" : "settings");
  let runtimeShape = $derived(String(runtimeInfo?.shape || "release"));
  let showRuntimeMarker = $derived(runtimeShape === "development-sandbox" || runtimeShape === "pre-release");
  let showRuntimeDiagnostic = $derived(runtimeInfoLoadFailed && (isFrontendDevBuild() || applicationName() !== "Modus"));
  let updateEligible = $derived(runtimeInfoReady && !runtimeInfoLoadFailed && runtimeInfo.canCheckForUpdates
    && $appUpdateState.canCheck && runtimeInfo.updateChannel === $appUpdateState.channel);
  let hasCurrentCandidate = $derived(updateEligible && $appUpdateState.availableUpdate?.channel === runtimeInfo.updateChannel);
  let appUpdateBusy = $derived($appUpdateState.status === "checking" || $appUpdateState.status === "downloading" || $appUpdateState.status === "installing");
  let showInstallUpdateAction = $derived(hasCurrentCandidate && Boolean($appUpdateState.availableUpdate?.version) && !appUpdateBusy && !["failed", "restart_needed"].includes($appUpdateState.status));
  let showSkipUpdateAction = $derived(showInstallUpdateAction);
  let showRestartUpdateAction = $derived(updateEligible && $appUpdateState.status === "restart_needed");
  // A saved key never reaches the page. The dots only show that one exists.
  let savedApiKeyMask = $derived(translationProviderConfig.apiKeyConfigured ? "••••••••••••" : "");
  let translationKeyMovesToNewAddress = $derived(translationProviderConfig.apiKeyConfigured && !translationApiKeyDraft &&
    trimAddress(translationProviderConfig.baseUrl) !== trimAddress(translationProviderOriginal.baseUrl));
  let translationAiDirty = $derived(
    translationApiKeyDraft.trim().length > 0 ||
    translationProviderConfig.provider !== translationProviderOriginal.provider ||
    translationProviderConfig.baseUrl !== translationProviderOriginal.baseUrl ||
    translationProviderConfig.model !== translationProviderOriginal.model
  );
  $effect(() => (translationAiDirty ? holdUnsavedChanges() : undefined));
  // AI stays a preview until its form is complete and saved. The saved mode keeps working meanwhile.
  let translationAiPending = $derived(translationProviderConfig.mode === "ai" && translationProviderOriginal.mode !== "ai");
  let translationAiComplete = $derived(Boolean(translationProviderConfig.model.trim()) &&
    (translationProviderConfig.apiKeyConfigured || translationApiKeyDraft.trim().length > 0));
  let translationAiUnsaved = $derived(translationProviderConfig.mode === "ai" && (translationAiDirty || translationAiPending));
  let translationTestLabel = $derived($t(translationAiUnsaved ? "settings.translation.save_and_test" : "settings.translation.test"));
  let translationConfigMessageText = $derived(translationConfigTesting
    ? $t(showSystemPacks ? "settings.translation.stage." + systemTestStage : "settings.translation.testing")
    : translationConfigMsg ? $t(translationConfigMsg.key, translationConfigMsg.vars ?? {}) : "");

  // Cancelled or still-downloading packs are normal states, not errors.
  let translationMessageFailed = $derived(!translationConfigTesting && Boolean(translationConfigMsg) && ![
    "saved", "test_ok", "online.checked", "system_cancelled", "system_not_ready", "system_busy",
  ].some((key) => translationConfigMsg?.key === "settings.translation." + key));
  let translationJustSaved = $derived(!translationConfigTesting && translationConfigMsg?.key === "settings.translation.saved");

  onMount(() => {
    void loadSettingsData({ reason: "entry" });
    void loadAppUpdateState().catch(() => {});
  });

  /** @param {any} event */
  function logSettingsEvent(event) {
    void logAppEvent({ category: "settings", ...event }).catch(() => {});
  }

  $effect(() => {
    if ($activeSettingsTab === "project") {
      activeSettingsTab.set("general");
    }
  });

  $effect(() => {
    const toolId = $focusedSettingsToolId;
    const visibleToolCount = $detectedTools.length + customTools.length;
    if ($activeSettingsTab !== "tools" || !toolId || visibleToolCount === 0) return;
    void focusSettingsToolRow(toolId);
  });

  /** @param {string} toolId */
  async function focusSettingsToolRow(toolId) {
    // Outside the effect that calls this, which must not follow the open rows.
    await tick();
    expandSettingsTool(toolId);
    await tick();
    if (typeof document === "undefined") return;
    const row = Array.from(document.querySelectorAll("[data-settings-tool-id]"))
      .find((element) => /** @type {HTMLElement} */ (element).dataset.settingsToolId === toolId);
    if (!row) return;
    spotlight([/** @type {HTMLElement} */ (row)]);
    focusedSettingsToolId.set(null);
  }

  /** @param {string} tab @returns {"general" | "tools"} */
  function normalizeSettingsDiagnosticsTab(tab) {
    return tab === "tools" ? "tools" : "general";
  }

  function defaultRuntimeInfo() {
    return {
      shape: "release",
      updateChannel: "stable",
      canCheckForUpdates: false,
      usesSandboxTools: false,
      usesRealTools: true,
    };
  }

  /** @param {any} info */
  function normalizeRuntimeInfo(info) {
    return {
      ...defaultRuntimeInfo(),
      ...(info || {}),
      shape: String(info?.shape || "release"),
    };
  }

  function isFrontendDevBuild() {
    return Boolean(import.meta.env?.DEV);
  }

  async function loadRuntimeInfo() {
    try {
      const info = await getRuntimeInfo();
      if (!info?.shape || !info?.updateChannel || typeof info.canCheckForUpdates !== "boolean") {
        return { failed: true, info: defaultRuntimeInfo() };
      }
      return { failed: false, info };
    } catch {
      return { failed: true, info: defaultRuntimeInfo() };
    }
  }

  function runtimeMarkerLabel() {
    if (showRuntimeDiagnostic) return $t("settings.runtime.unavailable.label");
    if (runtimeShape === "pre-release") return $t("settings.runtime.pre_release.label");
    return $t("settings.runtime.development_sandbox.label");
  }

  function runtimeMarkerDescription() {
    if (showRuntimeDiagnostic) return $t("settings.runtime.unavailable.desc");
    if (runtimeShape === "pre-release") return $t("settings.runtime.pre_release.desc");
    return $t("settings.runtime.development_sandbox.desc");
  }

  function appUpdateVersionLabel() {
    const version = String($appUpdateState.currentVersion || "0.1.0");
    return version.startsWith("v") ? version : `v${version}`;
  }

  /** @param {string} channel */
  function appUpdateChannelLabel(channel) {
    if (channel === "test") return $t("settings.update.channel.test");
    if (channel === "stable") return $t("settings.update.channel.stable");
    return $t("settings.update.channel.disabled");
  }

  function appUpdateStatusText() {
    const state = $appUpdateState;
    const update = hasCurrentCandidate ? state.availableUpdate : null;
    if (runtimeInfoLoadFailed) return $t("settings.update.failure_unknown");
    if (!updateEligible || state.status === "disabled") return $t("settings.update.status_disabled");
    if (state.status === "checking") return $t("settings.update.status_checking");
    if (state.status === "current") return $t("settings.update.status_current");
    if (state.status === "skipped") return $t("settings.update.status_skipped");
    if (state.status === "downloading") return $t("settings.update.status_downloading");
    if (state.status === "installing") return $t("settings.update.status_installing");
    if (state.status === "restart_needed") {
      return $t(state.lastFailureSummary === "restart" ? "settings.update.restart_failed" : "settings.update.status_restart_needed");
    }
    if (state.status === "changed" && update?.version) {
      return $t("settings.update.status_changed", { version: update.version, channel: appUpdateChannelLabel(state.channel) });
    }
    if (state.status === "failed") return $t(appUpdateFailureKey(state));
    if (update?.version) {
      return $t("settings.update.status_available", {
        version: update.version,
        channel: appUpdateChannelLabel(update.channel || state.channel),
      });
    }
    return "";
  }

  function appUpdateStatusTone() {
    const status = $appUpdateState.status;
    if (!$appUpdateState.canCheck || status === "disabled") return "muted";
    if (status === "failed") return "failed";
    if (status === "restart_needed") return "restart";
    if (status === "available" || $appUpdateState.availableUpdate?.version) return "available";
    return "muted";
  }

  async function manualAppUpdateCheck() {
    if (!updateEligible || appUpdateBusy) return;
    await runAppUpdateCheck("manual");
  }

  /** @param {string} url @param {string} action */
  async function openProjectPage(url, action) {
    try {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(url);
      logSettingsEvent({ action, result: "ok" });
    } catch (/** @type {any} */ e) {
      logSettingsEvent({ action, result: "failed", error: e });
      settingsMsg = $t("settings.github.open_failed", { err: e });
      setTimeout(() => {
        settingsMsg = "";
      }, 4000);
    }
  }

  async function installAppUpdateFromSettings() {
    if (!showInstallUpdateAction) return;
    await updateAndRestart();
  }

  async function restartForAppUpdate() {
    if (!showRestartUpdateAction) return;
    await restartIntoAppUpdate();
  }

  /** @param {any[]} tools */
  function customToolSkillSnapshot(tools) {
    return Object.fromEntries(
      (tools || [])
        .map((tool) => [String(tool?.id || ""), String(tool?.skills_dir || tool?.skillsDir || "")])
        .filter(([toolId]) => toolId)
        .sort(([a], [b]) => a.localeCompare(b))
    );
  }

  function skillAffectingSettingsChanged() {
    return JSON.stringify(customToolSkillSnapshot(customToolsBaseline)) !== JSON.stringify(customToolSkillSnapshot(customTools));
  }

  /** @param {string} reason @param {"general" | "tools"} [tab] */
  function startSettingsRun(reason, tab = normalizeSettingsDiagnosticsTab($activeSettingsTab)) {
    const moduleId = tab === "tools" ? "tools" : "settings";
    const run = beginModulePerformanceRun({
      module: moduleId,
      view: tab,
      reason,
      counters: {
        detectedTools: $detectedTools.length,
        managedTools: $managedToolIds.length,
        customTools: customTools.length,
      },
    });
    markModulePerformance(run, "settings-visible", { role: MODULE_PERFORMANCE_ROLE_VISIBLE });
    updateModulePerformanceSummary(run);
    return run;
  }

  /** @param {{ reason?: string }} [options] */
  async function loadSettingsData(options = {}) {
    const run = startSettingsRun(options.reason || "entry");
    const preferenceVersion = modulePerformancePreferenceVersion;
    try {
      const [
        nextCustomTools,
        nextModulePerformanceDiagnosticsEnabled,
        nextRuntimeInfo,
        nextTranslationProviderConfig,
      ] = await Promise.all([
        trackModulePerformanceRequest(run, "custom-tools", () => getCustomTools()),
        trackModulePerformanceRequest(run, "diagnostics-preference", () => getModulePerformanceDiagnosticsEnabled().catch(() => false)),
        trackModulePerformanceRequest(run, "runtime-info", () => loadRuntimeInfo()),
        trackModulePerformanceRequest(run, "translation-provider", () => getTranslationProviderConfig().catch(() => defaultTranslationProviderConfig())),
        trackModulePerformanceRequest(run, "tool-list", () => loadTools().catch(() => [])),
      ]);
      customTools = (nextCustomTools || []).map(normalizeCustomTool);
      customToolsBaseline = JSON.parse(JSON.stringify(customTools));
      runtimeInfo = normalizeRuntimeInfo(nextRuntimeInfo?.info);
      runtimeInfoLoadFailed = nextRuntimeInfo?.failed === true;
      runtimeInfoReady = true;
      translationProviderConfig = normalizeTranslationProviderConfig(nextTranslationProviderConfig);
      translationProviderOriginal = translationProviderConfig;
      translationProviderLoaded = true;
      setTranslationProviderState(translationProviderConfig);
      clearTranslationApiKeyDraft();
      if (preferenceVersion === modulePerformancePreferenceVersion) {
        modulePerformanceDiagnosticsEnabled = nextModulePerformanceDiagnosticsEnabled === true;
        setModulePerformanceDiagnosticsEnabledState(modulePerformanceDiagnosticsEnabled);
      }
      setModulePerformanceCounters(run, {
        detectedTools: $detectedTools.length,
        managedTools: $managedToolIds.length,
        customTools: customTools.length,
      });
      markModulePerformance(run, "settings-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      markModulePerformance(run, "settings-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "success");
    } catch (_) {
      markModulePerformance(run, "settings-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "failed");
    }
  }

  /** @param {"general" | "tools"} tab */
  function setSettingsTab(tab) {
    if ($activeSettingsTab === tab) return;
    const run = startSettingsRun("tab-switch", tab);
    activeSettingsTab.set(tab);
    markModulePerformance(run, "settings-tab-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
    markModulePerformance(run, "settings-tab-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
    finishAndRecordModulePerformanceRun(run, "success");
  }

  function closeLogViewer() {
    activeLogViewer = null;
    logFiles = [];
    selectedLogId = "";
    logContent = "";
    logTruncated = false;
  }

  /** @returns {"application" | "modulePerformance"} */
  function currentLogViewerKind() {
    return activeLogViewer === "modulePerformance" ? "modulePerformance" : "application";
  }

  /** @param {"application" | "modulePerformance"} kind */
  async function openLogViewer(kind) {
    activeLogViewer = kind;
    logFiles = [];
    selectedLogId = "";
    logContent = "";
    logTruncated = false;
    logLoading = true;
    try {
      const files = kind === "application" ? await listApplicationLogs() : await listModulePerformanceLogs();
      logFiles = files || [];
      const firstId = logFiles[0]?.id || "";
      selectedLogId = firstId;
      if (firstId) await loadSelectedLog(kind, firstId);
      logSettingsEvent({
        action: kind === "application" ? "settings_logs_open" : "settings_module_performance_log_open",
        result: "ok",
      });
    } catch (/** @type {any} */ e) {
      logSettingsEvent({
        action: kind === "application" ? "settings_logs_open" : "settings_module_performance_log_open",
        result: "failed",
        error: e,
      });
      settingsMsg = kind === "application"
        ? $t("settings.logs.open_failed", { err: e })
        : $t("settings.skill_perf.open_failed", { err: e });
      setTimeout(() => {
        settingsMsg = "";
      }, 4000);
    } finally {
      logLoading = false;
    }
  }

  /** @param {"application" | "modulePerformance"} kind @param {string} id */
  async function loadSelectedLog(kind, id) {
    selectedLogId = id;
    logLoading = true;
    try {
      const result = kind === "application" ? await readApplicationLog(id) : await readModulePerformanceLog(id);
      logTruncated = result?.truncated === true;
      logContent = readableLog(result?.content || "", logTruncated);
    } catch (/** @type {any} */ e) {
      logContent = "";
      logTruncated = false;
      settingsMsg = $t("settings.log_viewer.read_failed", { err: e });
      setTimeout(() => {
        settingsMsg = "";
      }, 4000);
    } finally {
      logLoading = false;
    }
  }

  /** @param {"application" | "modulePerformance"} kind */
  async function exportSelectedLog(kind) {
    if (!selectedLogId || logExporting) return;
    logExporting = true;
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const defaultName = `${kind === "application" ? "application-log" : "module-performance-log"}-${selectedLogId}`;
      const destination = await save({ title: $t("settings.log_viewer.export"), defaultPath: defaultName });
      if (!destination) return;
      if (kind === "application") {
        await exportApplicationLogs([selectedLogId], destination);
      } else {
        await exportModulePerformanceLogs([selectedLogId], destination);
      }
      settingsMsg = $t("settings.log_viewer.export_ok");
      setTimeout(() => {
        settingsMsg = "";
      }, 2000);
    } catch (/** @type {any} */ e) {
      settingsMsg = $t("settings.log_viewer.export_failed", { err: e });
      setTimeout(() => {
        settingsMsg = "";
      }, 4000);
    } finally {
      logExporting = false;
    }
  }

  /** @param {boolean} enabled */
  async function toggleModulePerformanceDiagnostics(enabled) {
    const previous = modulePerformanceDiagnosticsEnabled;
    modulePerformancePreferenceVersion += 1;
    modulePerformanceDiagnosticsEnabled = enabled;
    setModulePerformanceDiagnosticsEnabledState(enabled);
    const run = enabled ? startSettingsRun("diagnostics-toggle") : null;
    try {
      await trackModulePerformanceRequest(run, "diagnostics-preference-save", () =>
        setModulePerformanceDiagnosticsEnabled(enabled)
      );
      if (run) {
        markModulePerformance(run, "settings-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
        markModulePerformance(run, "settings-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
        finishAndRecordModulePerformanceRun(run, "success");
      }
      logSettingsEvent({
        action: "settings_module_performance_diagnostics_update",
        result: "ok",
        targetRole: "module-performance-diagnostics",
        message: enabled ? "enabled" : "disabled",
      });
    } catch (/** @type {any} */ e) {
      if (run) {
        markModulePerformance(run, "settings-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
        finishAndRecordModulePerformanceRun(run, "failed");
      }
      modulePerformancePreferenceVersion += 1;
      modulePerformanceDiagnosticsEnabled = previous;
      setModulePerformanceDiagnosticsEnabledState(previous);
      logSettingsEvent({
        action: "settings_module_performance_diagnostics_update",
        result: "failed",
        targetRole: "module-performance-diagnostics",
        error: e,
      });
      settingsMsg = $t("settings.skill_perf.update_failed", { err: e });
      setTimeout(() => {
        settingsMsg = "";
      }, 4000);
    }
  }

  /** @param {string} toolId */
  function revertCustomTool(toolId) {
    const saved = customToolsBaseline.find((tool) => tool.id === toolId);
    if (saved) customTools = customTools.map((tool) => (tool.id === toolId ? { ...saved } : tool));
  }

  /** @param {string} toolId */
  function openSettingsEdit(toolId) {
    if (settingsSaving || settingsEditingId === toolId) return;
    if (settingsEditingId) revertCustomTool(settingsEditingId);
    folderEdit = null;
    expandSettingsTool(toolId);
    settingsEditingId = toolId;
  }

  /** @param {string} toolId */
  function expandSettingsTool(toolId) {
    expandedSettingsToolIds.add(toolId);
    expandedSettingsToolIds = new Set(expandedSettingsToolIds);
  }

  /** @param {string} toolId */
  function settingsToolExpanded(toolId) {
    return expandedSettingsToolIds.has(toolId);
  }

  /** @param {string} toolId */
  function toggleSettingsToolDetails(toolId) {
    // Unsaved changes stay, and so do the buttons in the row that save or drop them.
    if (settingsEditingId === toolId && !settingsDirty) cancelSettingsEdit();
    const edited = folderEdit?.toolId === toolId ? $detectedTools.find((tool) => tool.id === toolId) : null;
    if (edited?.folders?.some((/** @type {any} */ folder) => folder.path === folderEdit?.value)) folderEdit = null;
    if (expandedSettingsToolIds.has(toolId)) expandedSettingsToolIds.delete(toolId);
    else expandedSettingsToolIds.add(toolId);
    expandedSettingsToolIds = new Set(expandedSettingsToolIds);
  }

  function cancelSettingsEdit() {
    if (settingsSaving) return;
    folderEdit = null;
    if (settingsEditingId) revertCustomTool(settingsEditingId);
    settingsEditingId = null;
  }

  /** @param {any} tool @param {any} folder */
  function openFolderEdit(tool, folder) {
    if (settingsSaving) return;
    cancelSettingsEdit();
    folderResult = null;
    folderEdit = { toolId: tool.id, folder: folder.default_path, value: folder.path, error: "" };
  }

  /** @param {string} toolId @param {any} folder */
  function isFolderEdited(toolId, folder) {
    return folderEdit?.toolId === toolId && folderEdit.folder === folder.default_path;
  }

  async function pickToolFolder() {
    const edit = folderEdit;
    const selected = await pickPath(true, edit?.value);
    if (selected && edit && folderEdit === edit) folderEdit = { ...edit, value: selected, error: "" };
  }

  /** @param {any} tool @param {any} folder @param {string} value Empty for the built-in location. */
  async function saveToolFolder(tool, folder, value) {
    if (settingsSaving) return;
    const chosen = value.trim();
    if (chosen === folder.path) {
      folderEdit = null;
      return;
    }
    settingsSaving = true;
    folderResult = null;
    try {
      const found = await setToolFolder(tool.id, folder.default_path, chosen);
      folderEdit = null;
      folderResult = { toolId: tool.id, folder: folder.default_path, text: foundInFolder(found) };
      logSettingsEvent({ action: "settings_tool_configuration_update", result: "ok", toolId: tool.id });
      await loadTools();
      invalidateSkillInventory();
    } catch (/** @type {any} */ error) {
      logSettingsEvent({ action: "settings_tool_configuration_update", result: "failed", toolId: tool.id, error });
      folderEdit = { toolId: tool.id, folder: folder.default_path, value: chosen || folder.path, error: folderError(error, tool.name) };
    } finally {
      settingsSaving = false;
    }
  }

  /** @param {any} error @param {string} name */
  function folderError(error, name) {
    const reason = String(error?.message || error || "");
    return ["folder_missing", "folder_in_use", "folder_nothing_found"].includes(reason)
      ? $t(`settings.tools.error_${reason}`, { name })
      : $t("global.msg.save_failed", { err: reason });
  }

  /** @param {{ rules: number, skills: number, servers: number, configs: number }} found */
  function foundInFolder(found) {
    const items = /** @type {const} */ (["rules", "skills", "servers"])
      .filter((kind) => found[kind] > 0)
      .map((kind) => $t(`settings.tools.found_${kind}`, { count: found[kind] }));
    if (!items.length && found.configs > 0) items.push($t("settings.tools.found_configs", { count: found.configs }));
    return items.length
      ? $t("settings.tools.found", { items: items.join($t("settings.tools.found_separator")) })
      : $t("global.msg.saved");
  }

  /** @param {KeyboardEvent} event */
  function handleSettingsKeydown(event) {
    if (event.key !== "Escape" || settingsSaving || (!settingsEditingId && !folderEdit)) return;
    if (event.target instanceof Element && event.target.closest('[role="dialog"]')) return;
    event.preventDefault();
    cancelSettingsEdit();
  }

  async function confirmSettingsEdit() {
    if (settingsSaving || !settingsEditingId || !settingsDirty) return;
    await saveSettings();
  }

  /** @param {string} scale */
  function selectUiScale(scale) {
    void changeUiScale(scale)
      .then(() => logSettingsEvent({ action: "settings_ui_scale_update", result: "ok", targetRole: "ui_scale" }))
      .catch((error) => logSettingsEvent({ action: "settings_ui_scale_update", result: "failed", targetRole: "ui_scale", error }));
  }

  /** @param {string} nextTheme */
  function changeTheme(nextTheme) {
    theme.set(nextTheme);
    void setTheme(nextTheme)
      .then(() => {
        logSettingsEvent({ action: "settings_theme_update", result: "ok", targetRole: "theme" });
      })
      .catch((/** @type {any} */ error) => {
        logSettingsEvent({ action: "settings_theme_update", result: "failed", targetRole: "theme", error });
      });
  }


  /** @param {string} toolId */
  async function toggleManaged(toolId) {
    let nextIds = [...$managedToolIds];
    if (nextIds.includes(toolId)) {
      nextIds = nextIds.filter((id) => id !== toolId);
    } else {
      nextIds.push(toolId);
    }
    managedToolIds.set(nextIds);
    invalidateSkillInventory();
    try {
      await setManagedTools(nextIds);
      invalidateSkillInventory();
      logSettingsEvent({ action: "settings_tool_management_update", result: "ok", toolId });
    } catch (/** @type {any} */ error) {
      logSettingsEvent({ action: "settings_tool_management_update", result: "failed", toolId, error });
      throw error;
    }
  }

  /** @param {boolean} directory @param {string} [startAt] */
  async function pickPath(directory, startAt) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    return open({
      directory,
      multiple: false,
      title: $t(directory ? "settings.tools.pick_folder" : "settings.tools.pick_file"),
      ...(startAt ? { defaultPath: startAt } : {}),
    });
  }

  /** @param {string} field @param {boolean} directory */
  async function pickNewToolPath(field, directory) {
    const selected = await pickPath(directory);
    if (selected) newTool = { ...newTool, [field]: selected };
  }

  async function pickNewToolConfigFolder() {
    const selected = await pickPath(true);
    if (!selected) return;
    newTool = { ...newTool, config_dir: selected };
    await lookIntoNewToolFolder();
  }

  /** Fills in what Modus recognizes, and leaves the rest to the user. */
  function lookIntoNewToolFolder() {
    const folder = newTool.config_dir.trim();
    if (folder !== (newToolLookup?.folder ?? "")) newToolLooking = fillFromFolder(folder);
    return newToolLooking;
  }

  /** @param {string} folder */
  async function fillFromFolder(folder) {
    // What the user changed after it was filled in stays.
    const untouched = Object.entries(newToolLookup?.found || {})
      .filter(([field, path]) => newTool[/** @type {keyof typeof newTool} */ (field)] === path);
    newTool = { ...newTool, ...Object.fromEntries(untouched.map(([field]) => [field, ""])) };
    if (!folder) {
      newToolLookup = null;
      return;
    }
    newToolLookup = { folder, found: {}, error: "" };
    try {
      const sources = await findFolderSources(folder);
      if (newToolLookup?.folder !== folder) return;
      const found = Object.fromEntries(Object.entries(sources)
        .filter(([field, path]) => path && !newTool[/** @type {keyof typeof newTool} */ (field)]));
      newTool = { ...newTool, ...found };
      newToolLookup = { folder, found, error: "" };
    } catch (error) {
      if (newToolLookup?.folder === folder) newToolLookup = { folder, found: {}, error: folderError(error, newTool.name) };
    }
  }

  function closeAddTool() {
    showAddTool = false;
    newTool = createEmptyCustomToolDraft();
    newToolLookup = null;
  }

  /** @param {string} toolId @param {string} field @param {boolean} directory */
  async function pickCustomToolPath(toolId, field, directory) {
    const selected = await pickPath(directory);
    if (selected) setCustomToolField(toolId, field, selected);
  }

  function createEmptyCustomToolDraft() {
    return {
      name: "",
      config_dir: "",
      rule_directory: "",
      global_rule_file: "",
      skills_dir: "",
      shared_skill_direct_read: false,
      mcp_config: "",
      tool_config: "",
      rule_file: "",
    };
  }

  /** @param {any} tool */
  function normalizeCustomTool(tool) {
    const globalRuleFile = String(tool?.global_rule_file ?? tool?.globalRuleFile ?? tool?.rule_file ?? "");
    const sharedSkillDirectRead = tool?.shared_skill_direct_read ?? tool?.sharedSkillDirectRead;
    return {
      id: String(tool?.id || ""),
      name: String(tool?.name || ""),
      icon: String(tool?.icon || "wrench"),
      config_dir: String(tool?.config_dir ?? tool?.configDir ?? ""),
      rule_directory: String(tool?.rule_directory ?? tool?.ruleDirectory ?? ""),
      global_rule_file: globalRuleFile,
      skills_dir: String(tool?.skills_dir ?? tool?.skillsDir ?? ""),
      shared_skill_direct_read: typeof sharedSkillDirectRead === "boolean" ? sharedSkillDirectRead : false,
      mcp_config: String(tool?.mcp_config ?? tool?.mcpConfig ?? ""),
      tool_config: String(tool?.tool_config ?? tool?.toolConfig ?? ""),
      rule_file: String(tool?.rule_file ?? globalRuleFile),
    };
  }

  /** @param {any} value */
  function customToolFeatureValueConfigured(value) {
    const trimmed = String(value ?? "").trim();
    return Boolean(trimmed && !trimmed.includes("*"));
  }

  /** @param {any} tool */
  function customToolHasFeatureSource(tool) {
    return [
      tool?.rule_directory,
      tool?.global_rule_file,
      tool?.rule_file,
      tool?.skills_dir,
      tool?.mcp_config,
      tool?.tool_config,
    ].some(customToolFeatureValueConfigured) || customToolSharedSkillDirectRead(tool);
  }

  /** @param {string[]} a @param {string[]} b */
  function sameStringList(a, b) {
    return a.length === b.length && a.every((item, index) => item === b[index]);
  }

  /** @param {any[]} nextTools @param {any[]} previousTools */
  async function syncManagedCustomToolsForSources(nextTools, previousTools = []) {
    const previousById = new Map(previousTools.map((tool) => [tool.id, tool]));
    const nextManagedIds = [...$managedToolIds];
    for (const tool of nextTools) {
      const hasFeatureSource = customToolHasFeatureSource(tool);
      if (!hasFeatureSource) {
        const index = nextManagedIds.indexOf(tool.id);
        if (index >= 0) nextManagedIds.splice(index, 1);
        continue;
      }
      const previous = previousById.get(tool.id);
      const previouslyHadFeatureSource = previous ? customToolHasFeatureSource(previous) : false;
      if (!previouslyHadFeatureSource && !nextManagedIds.includes(tool.id)) {
        nextManagedIds.push(tool.id);
      }
    }
    if (sameStringList(nextManagedIds, $managedToolIds)) return;
    managedToolIds.set(nextManagedIds);
    invalidateSkillInventory();
    await setManagedTools(nextManagedIds);
    invalidateSkillInventory();
  }

  /** @param {string} toolId @param {string} field @param {any} value */
  function setCustomToolField(toolId, field, value) {
    customTools = customTools.map((tool) => {
      if (tool.id !== toolId) return tool;
      const next = { ...tool, [field]: value };
      if (field === "global_rule_file") next.rule_file = value;
      return normalizeCustomTool(next);
    });
  }

  /** @param {any} tool */
  function customToolSharedSkillDirectRead(tool) {
    return Boolean(tool?.shared_skill_direct_read ?? tool?.sharedSkillDirectRead);
  }

  async function saveSettings() {
    const edited = customTools.find((tool) => tool.id === settingsEditingId);
    if (!edited) return;
    settingsSaving = true;
    settingsMsg = "";
    const shouldInvalidateSkillInventory = skillAffectingSettingsChanged();
    try {
      await addCustomTool(edited);
      await syncManagedCustomToolsForSources([edited], customToolsBaseline);
      logSettingsEvent({ action: "settings_tool_configuration_update", result: "ok", toolId: edited.id });
      await loadTools();
      if (shouldInvalidateSkillInventory) {
        invalidateSkillInventory();
      }
      settingsEditingId = null;
      customToolsBaseline = JSON.parse(JSON.stringify(customTools));
      settingsMsg = $t("global.msg.saved");
      setTimeout(() => {
        settingsMsg = "";
      }, 2000);
    } catch (/** @type {any} */ e) {
      logSettingsEvent({ action: "settings_tool_configuration_update", result: "failed", toolId: edited.id, error: e });
      settingsMsg = $t("global.msg.save_failed", { err: e });
    } finally {
      settingsSaving = false;
    }
  }

  async function doAddCustomTool() {
    if (!newTool.name.trim()) return;
    // The folder can change again while it is read.
    let looking;
    do {
      looking = lookIntoNewToolFolder();
      await looking;
    } while (looking !== lookIntoNewToolFolder());
    if (newToolLookup?.error) return;
    const id = newTool.name.trim().toLowerCase().replace(/\s+/g, "_");
    const tool = normalizeCustomTool({
      id,
      name: newTool.name.trim(),
      icon: "wrench",
      config_dir: "",
      rule_directory: newTool.rule_directory,
      global_rule_file: newTool.global_rule_file,
      skills_dir: newTool.skills_dir,
      shared_skill_direct_read: newTool.shared_skill_direct_read,
      mcp_config: newTool.mcp_config,
      tool_config: newTool.tool_config,
      rule_file: newTool.global_rule_file,
    });
    try {
      await addCustomTool(tool);
      await syncManagedCustomToolsForSources([...customTools, tool], customTools);
      logSettingsEvent({ action: "settings_custom_tool_create", result: "ok", toolId: tool.id });
      customTools = [...customTools, tool];
      customToolsBaseline = JSON.parse(JSON.stringify(customTools));
      await loadTools();
      closeAddTool();
      settingsMsg = $t("global.msg.add_ok", { name: tool.name });
      setTimeout(() => {
        settingsMsg = "";
      }, 2000);
    } catch (/** @type {any} */ e) {
      logSettingsEvent({ action: "settings_custom_tool_create", result: "failed", toolId: tool.id, error: e });
      settingsMsg = $t("global.msg.add_failed", { err: e });
    }
  }

  /** @param {string} toolId */
  async function doRemoveCustomTool(toolId) {
    try {
      await removeCustomTool(toolId);
      const nextManagedIds = $managedToolIds.filter((id) => id !== toolId);
      const removedFromManagedScope = nextManagedIds.length !== $managedToolIds.length;
      managedToolIds.set(nextManagedIds);
      if (removedFromManagedScope) invalidateSkillInventory();
      logSettingsEvent({ action: "settings_custom_tool_delete", result: "ok", toolId });
      customTools = customTools.filter((tool) => tool.id !== toolId);
      customToolsBaseline = JSON.parse(JSON.stringify(customTools));
      await loadTools();
      if (settingsEditingId === toolId) settingsEditingId = null;
      expandedSettingsToolIds.delete(toolId);
      expandedSettingsToolIds = new Set(expandedSettingsToolIds);
      settingsMsg = $t("global.msg.deleted");
      setTimeout(() => {
        settingsMsg = "";
      }, 2000);
    } catch (/** @type {any} */ e) {
      logSettingsEvent({ action: "settings_custom_tool_delete", result: "failed", toolId, error: e });
      settingsMsg = $t("global.msg.delete_failed", { err: e });
    }
  }

  /** @param {string} lang */
  async function switchLanguage(lang) {
    try {
      await setLanguage(lang);
      applyLanguagePreference(lang);
      logSettingsEvent({ action: "settings_language_update", result: "ok", targetRole: "language" });
    } catch (/** @type {any} */ error) {
      logSettingsEvent({ action: "settings_language_update", result: "failed", targetRole: "language", error });
      throw error;
    }
  }

  /** @param {keyof ReturnType<typeof defaultTranslationProviderConfig>} field @param {any} value */
  function setTranslationProviderField(field, value) {
    clearTranslationConfigMsg();
    translationProviderConfig = {
      ...translationProviderConfig,
      [field]: value,
    };
  }

  function clearTranslationConfigMsg() {
    translationConfigMsg = null;
  }

  // A focus check may finish after switching modes or starting a test in the native panel.
  async function refreshSystemPacks() {
    const probe = ++systemProbe;
    const status = await getSystemTranslationStatus().catch(() => "failed");
    if (probe !== systemProbe) return;
    const message = translationConfigMsg?.key;
    if ((status !== "installed" && message === "settings.translation.test_ok") ||
        (status === "installed" && message === "settings.translation.system_not_ready")) {
      clearTranslationConfigMsg();
    }
    systemPackStatus = status;
  }

  $effect(() => {
    // The initial placeholder is System even for a saved AI or online profile.
    if (!showSystemPacks || !translationProviderLoaded) return;
    systemPackStatus = "checking";
    void refreshSystemPacks();
    function onFocus() {
      if (!translationConfigTesting) void refreshSystemPacks();
    }
    window.addEventListener("focus", onFocus);
    return () => {
      systemProbe++;
      window.removeEventListener("focus", onFocus);
    };
  });

  // The system can finish in the background after the sheet closes. Never restart a dismissed test.
  $effect(() => {
    if (!showSystemPacks || systemPackStatus !== "download_required" ||
        translationConfigMsg?.key !== "settings.translation.system_not_ready") return;
    const timer = setInterval(() => {
      if (document.hasFocus()) void refreshSystemPacks();
    }, 15000);
    return () => clearInterval(timer);
  });

  /** @param {string} key @param {Record<string, any>} [vars] */
  function setTranslationConfigMsg(key, vars = {}) {
    translationConfigMsg = { key, vars };
  }

  /** @param {string} address */
  function trimAddress(address) {
    return address.trim().replace(/\/+$/, "");
  }

  function clearTranslationApiKeyDraft() {
    translationApiKeyDraft = "";
    translationApiKeyVisible = false;
  }

  // The dots stay until something is typed, and come back when the draft is emptied: the saved key is kept.
  /** @param {Event & { currentTarget: HTMLInputElement }} event */
  function editTranslationApiKey(event) {
    const input = event.currentTarget;
    const typed = input.value.replaceAll("•", "");
    if (typed.trim()) translationApiKeyDraft = typed;
    else clearTranslationApiKeyDraft();
    clearTranslationConfigMsg();
    const shown = translationApiKeyDraft || savedApiKeyMask;
    if (input.value !== shown) input.value = shown;
  }

  function resetTranslationAiForm() {
    const { provider, baseUrl, model } = translationProviderOriginal;
    translationProviderConfig = { ...translationProviderConfig, provider, baseUrl, model };
    clearTranslationApiKeyDraft();
    clearTranslationConfigMsg();
  }

  async function collapseTranslationSettings() {
    if (translationConfigSaving || translationConfigTesting) return;
    if (translationAiDirty && !(await confirmDialog.show({
      title: $t("settings.translation.discard"),
      confirmLabel: $t("skills.ui.drop"),
      variant: "danger",
    }))) return;
    resetTranslationAiForm();
    translationProviderConfig = translationProviderOriginal;
    translationSettingsExpanded = false;
  }

  /** @param {ReturnType<typeof defaultTranslationProviderConfig>} config */
  function translationProviderSavePayload(config) {
    return {
      enabled: config.enabled,
      mode: config.mode,
      ...(config.mode === "free-online" ? { online: $state.snapshot(config.online) } : {}),
      provider: config.provider,
      baseUrl: config.baseUrl,
      model: config.model,
    };
  }

  function showTranslationSaved() {
    setTranslationConfigMsg("settings.translation.saved");
    const savedMessage = translationConfigMsg;
    setTimeout(() => {
      if (translationConfigMsg === savedMessage) clearTranslationConfigMsg();
    }, 2000);
  }

  /** @param {any} config */
  function acceptSavedTranslationProvider(config) {
    translationProviderOriginal = normalizeTranslationProviderConfig(config);
    setTranslationProviderState(translationProviderOriginal);
  }

  /**
   * Save one switch or choice at once. It builds on the saved profile, so an unfinished AI form is
   * neither sent nor lost.
   * @param {{ enabled?: boolean, mode?: string, online?: any }} change
   */
  async function saveTranslationChoice(change) {
    if (translationConfigSaving || translationConfigTesting) return;
    const previous = translationProviderConfig;
    const keepAiDraft = translationAiDirty;
    const focused = document.activeElement;
    translationProviderConfig = { ...translationProviderConfig, ...change };
    translationConfigSaving = true;
    clearTranslationConfigMsg();
    try {
      acceptSavedTranslationProvider(await setTranslationProviderConfig(
        translationProviderSavePayload({ ...translationProviderOriginal, ...change }),
      ));
      const { provider, baseUrl, model } = previous;
      translationProviderConfig = {
        ...translationProviderOriginal,
        ...(change.mode ? {} : { mode: previous.mode }),
        ...(keepAiDraft ? { provider, baseUrl, model } : {}),
      };
      showTranslationSaved();
    } catch (/** @type {any} */ e) {
      const key = translationErrorKey(e);
      // Keep the online panel open for an unreadable list, because the repair button lives there.
      if (key !== "settings.translation.online_invalid") translationProviderConfig = previous;
      setTranslationConfigMsg(key || "settings.translation.save_failed", { err: e });
    } finally {
      translationConfigSaving = false;
    }
    // Disabling the controls during the save drops keyboard focus.
    await tick();
    if (focused instanceof HTMLElement && focused.isConnected && document.activeElement === document.body) focused.focus();
  }

  /** @param {string} mode */
  function chooseTranslationMode(mode) {
    if (mode === translationProviderConfig.mode) return;
    const aiReady = translationProviderOriginal.model.trim() && translationProviderOriginal.apiKeyConfigured;
    if (mode === translationProviderOriginal.mode || (mode === "ai" && !aiReady)) {
      setTranslationProviderField("mode", mode);
      return;
    }
    void saveTranslationChoice({ mode });
  }

  // The address and key take effect together, so the AI form needs an explicit save.
  async function saveTranslationAiSettings() {
    if (translationConfigSaving) return false;
    if (!translationAiUnsaved) return true;
    translationConfigSaving = true;
    clearTranslationConfigMsg();
    try {
      acceptSavedTranslationProvider(await setTranslationProviderConfig(translationProviderSavePayload(translationProviderConfig)));
      if (translationApiKeyDraft.trim()) {
        acceptSavedTranslationProvider(await setTranslationApiKey(translationApiKeyDraft));
      }
      translationProviderConfig = translationProviderOriginal;
      clearTranslationApiKeyDraft();
      showTranslationSaved();
      return true;
    } catch (/** @type {any} */ e) {
      setTranslationConfigMsg("settings.translation.save_failed", { err: e });
      return false;
    } finally {
      translationConfigSaving = false;
    }
  }

  /** @param {string | null} [service] */
  async function testTranslationProviderSettings(service = null) {
    if (translationConfigSaving || translationConfigTesting) return;
    const mode = translationProviderConfig.mode;
    if (mode === "ai" ? !translationAiComplete : mode !== translationProviderOriginal.mode) return;
    if (mode === "system") {
      if (!["installed", "download_required"].includes(systemPackStatus)) return;
      systemProbe++;
      systemTestStage = "preparing";
    }
    translationConfigTesting = true;
    checkingService = service;
    clearTranslationConfigMsg();
    try {
      if (mode === "ai" && !(await saveTranslationAiSettings())) return;
      if (mode === "free-online") {
        const online = $state.snapshot(translationProviderConfig.online);
        const states = await checkOnlineTranslationServices(online, service);
        const selected = service ? [service] : online.services;
        const ready = states.filter(/** @param {any} row */ (row) => selected.includes(row.service) && row.status === "ready");
        setTranslationConfigMsg("settings.translation.online.checked", { ready: ready.length, count: selected.length });
      } else if (mode === "system") {
        let listening = true;
        try {
          await testTranslationProvider(mode, (stage) => {
            if (!listening) return;
            systemTestStage = stage;
            systemPackStatus = stage === "translating" ? "installed" : "download_required";
          });
        } finally {
          listening = false;
        }
        systemPackStatus = "installed";
        setTranslationConfigMsg("settings.translation.test_ok");
      } else {
        await testTranslationProvider(mode);
        setTranslationConfigMsg("settings.translation.test_ok");
      }
    } catch (/** @type {any} */ e) {
      setTranslationConfigMsg(translationErrorKey(e) || "settings.translation.test_failed", { err: e });
      if (mode === "system") void refreshSystemPacks();
    } finally {
      translationConfigTesting = false;
      checkingService = null;
    }
  }
</script>

<svelte:window onkeydown={handleSettingsKeydown} />

{#snippet toolFolder(/** @type {any} */ tool, /** @type {any} */ folder)}
  {@const edit = isFolderEdited(tool.id, folder) ? folderEdit : null}
  {@const result = folderResult?.toolId === tool.id && folderResult?.folder === folder.default_path ? folderResult : null}
  {@const moved = folder.path !== folder.default_path}
  {@const label = [$t("settings.tools.label_folder"), ...folder.clients].join(" ")}
  <div class="st-field-row" data-tool-folder={folder.default_path}>
    <span class="st-field-label st-field-label--clients">{$t("settings.tools.label_folder")}{#each folder.clients as client}<span class="st-presence-badge">{client}</span>{/each}</span>
    {#if edit}
      <input class="text-field mono" aria-label={label} aria-invalid={Boolean(edit.error)} value={edit.value} disabled={settingsSaving} oninput={(e) => { folderEdit = { ...edit, value: e.currentTarget.value, error: "" }; }} onkeydown={(e) => { if (e.key === "Enter" && !e.isComposing) void saveToolFolder(tool, folder, edit.value); }} />
      <div class="st-field-actions">
        <Tooltip label={$t("settings.tools.pick_folder")} placement="bottom">
          <button type="button" class="icon-btn st-picker-btn" disabled={settingsSaving} onclick={pickToolFolder} aria-label={$t("settings.tools.pick_folder")}><Folder size={13} /></button>
        </Tooltip>
        <Tooltip label={$t("settings.tools.cancel")} placement="bottom">
          <button type="button" class="icon-btn st-picker-btn" disabled={settingsSaving} onclick={cancelSettingsEdit} aria-label={$t("settings.tools.cancel")}><X size={13} /></button>
        </Tooltip>
        <Tooltip label={$t("settings.tools.confirm")} placement="bottom">
          <button type="button" class="icon-btn st-picker-btn" disabled={settingsSaving} onclick={() => saveToolFolder(tool, folder, edit.value)} aria-label={$t("settings.tools.confirm")}><Check size={13} /></button>
        </Tooltip>
      </div>
      <span class="st-field-note" class:st-field-note--error={edit.error} role={edit.error ? "alert" : undefined}>{edit.error || $t("settings.tools.folder_hint")}</span>
    {:else}
      <span class="st-field-value">{formatPath(folder.path)}</span>
      <div class="st-field-actions">
        {#if folder.missing}<span class="st-field-attention">{$t("settings.tools.folder_missing")}</span>{/if}
        {#if moved}
          <span class="st-source-badge st-source-badge--override">{$t("settings.tools.source_user_override")}</span>
          <Tooltip label={$t("settings.tools.reset")} placement="bottom">
            <button type="button" class="icon-btn st-picker-btn" disabled={settingsSaving} onclick={() => saveToolFolder(tool, folder, "")} aria-label={$t("settings.tools.reset")}><RotateCcw size={13} /></button>
          </Tooltip>
        {/if}
        <Tooltip label={$t("settings.tools.change_folder")} placement="bottom">
          <button type="button" class="icon-btn st-picker-btn" disabled={settingsSaving} onclick={() => openFolderEdit(tool, folder)} aria-label={[$t("settings.tools.change_folder"), ...folder.clients].join(" ")}><Pencil size={13} /></button>
        </Tooltip>
      </div>
      {#if result}
        <span class="st-field-note" role="status">{result.text}</span>
      {/if}
    {/if}
  </div>
{/snippet}

<div class="view-panel">
  <div class="view-fixed-header">
    <div class="view-header management-header-row" data-tauri-drag-region>
      <h2 class="management-header-title" data-tauri-drag-region>{$t("sidebar.settings")}</h2>
      {#if !activeLogViewer}
        <div use:slidingPill class="content-tabs" aria-label={$t("sidebar.settings")}>
          <button type="button" class="content-tab" class:active={$activeSettingsTab === "general"} onclick={() => setSettingsTab("general")}>
            <Settings2 size={14} />
            {$t("settings.tab.general")}
          </button>
          <button type="button" class="content-tab" class:active={$activeSettingsTab === "tools"} onclick={() => setSettingsTab("tools")}>
            <Wrench size={14} />
            {$t("settings.tab.tools")}
          </button>
        </div>
      {/if}

      <div class="header-actions management-header-actions">
        {#if !activeLogViewer && $activeSettingsTab === "tools"}
          <Tooltip label={$t("settings.tools.add_title")} placement="bottom-end" maxWidth="240px">
            <button
              type="button"
              class="refresh-btn"
              onclick={() => {
                showAddTool = true;
              }}
              aria-label={$t("settings.tools.add_title")}
            >
              <Plus size={14} strokeWidth={2} />
            </button>
          </Tooltip>
        {/if}
      </div>
    </div>
  </div>

  <div class="view-scroll-content" class:settings-log-scroll={activeLogViewer}>
    <ModulePerformanceBar moduleId={settingsDiagnosticsModule} />

    {#if settingsMsg}<div class="inject-msg">{settingsMsg}</div>{/if}

    {#if activeLogViewer}
      <div class="settings-log-viewer-wrap">
        <div class="settings-log-days" aria-label={$t("settings.log_viewer.days")}>
          {#if logFiles.length}
            {#each logFiles as file}
              <button
                type="button"
                class="settings-log-day"
                class:active={selectedLogId === file.id}
                onclick={() => loadSelectedLog(currentLogViewerKind(), file.id)}
              >
                {file.label}
              </button>
            {/each}
          {:else}
            <span class="settings-log-empty">{logLoading ? $t("common.loading") : $t("settings.log_viewer.empty")}</span>
          {/if}
          {#if logTruncated}
            <span class="settings-log-truncated">{$t("settings.log_viewer.truncated")}</span>
          {/if}
        </div>

        <FileViewerShell
          variant="collection-detail"
          title={activeLogViewer === "application" ? $t("settings.log_viewer.application_title") : $t("settings.log_viewer.performance_title")}
          subtitle={logFiles.find((file) => file.id === selectedLogId)?.label || $t("settings.log_viewer.no_file")}
          subtitleMonospace={false}
          backLabel={$t("settings.log_viewer.back")}
          onBack={closeLogViewer}
        >
          {#snippet actions()}
            <button
              type="button"
              class="settings-action-btn"
              disabled={!selectedLogId || logExporting}
              onclick={() => exportSelectedLog(currentLogViewerKind())}
            >
              <Download size={14} /> {logExporting ? $t("settings.log_viewer.exporting") : $t("settings.log_viewer.export")}
            </button>
          {/snippet}

          <ContentEditor
            value={logLoading ? $t("common.loading") : logContent}
            originalValue={logLoading ? $t("common.loading") : logContent}
            editing={false}
            filename={selectedLogId || "log.jsonl"}
            language="text"
            ariaLabel={activeLogViewer === "application" ? $t("settings.log_viewer.application_title") : $t("settings.log_viewer.performance_title")}
            placeholder={$t("settings.log_viewer.empty")}
            showActions={false}
            showFooter={false}
            showModeToggle={false}
            fill={true}
            framed={false}
            minHeight="0"
            emptyPreviewLabel={$t("settings.log_viewer.empty")}
          />
        </FileViewerShell>
      </div>
    {:else if $activeSettingsTab === "general"}
      <div class="st-section">
        <div class="settings-group-card">
          <div class="settings-list-row">
            <div class="settings-row-left">
              <div class="settings-icon">
                <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><path d="M12 16v-4"></path><path d="M12 8h.01"></path></svg>
              </div>
              <div class="settings-info">
                <div class="settings-title">{$t("settings.title.about")}</div>
                <div class="settings-desc settings-version-line">
                  <span>{$t("settings.desc.version", { version: appUpdateVersionLabel() })}</span>
                  {#if showRuntimeMarker || showRuntimeDiagnostic}
                    <span class="settings-runtime-badge">{runtimeMarkerLabel()}</span>
                  {/if}
                </div>
                {#if showRuntimeMarker || showRuntimeDiagnostic}
                  <div class="settings-runtime-desc" data-testid="settings-runtime-marker">{runtimeMarkerDescription()}</div>
                {/if}
                {#if appUpdateStatusText()}
                  <div class={`settings-update-status settings-update-status--${appUpdateStatusTone()}`} data-testid="settings-update-status">
                    {appUpdateStatusText()}
                  </div>
                {/if}
              </div>
            </div>
            <div class="settings-row-right">
              <button type="button" class="settings-action-btn" onclick={() => openProjectPage(PROJECT_GITHUB_URL, "settings_project_github_open")}>GitHub</button>
              <button type="button" class="settings-action-btn" onclick={() => openProjectPage(FEEDBACK_URL, "settings_feedback_open")}>{$t("settings.action.feedback")}</button>
              <button
                type="button"
                class="settings-action-btn"
                disabled={!updateEligible || appUpdateBusy}
                onclick={manualAppUpdateCheck}
              >
                {$appUpdateState.status === "checking" ? $t("settings.update.checking") : $t("settings.action.check_update")}
              </button>
              {#if showSkipUpdateAction}
                <button
                  type="button"
                  class="settings-action-btn"
                  onclick={skipAvailableAppUpdate}
                >
                  {$t("settings.update.skip")}
                </button>
              {/if}
              {#if showInstallUpdateAction}
                <button
                  type="button"
                  class="settings-action-btn primary"
                  onclick={installAppUpdateFromSettings}
                >
                  {$appUpdateState.status === "downloading" || $appUpdateState.status === "installing" ? $t("settings.update.installing") : $t("settings.update.install")}
                </button>
              {/if}
              {#if showRestartUpdateAction}
                <button
                  type="button"
                  class="settings-action-btn primary"
                  onclick={restartForAppUpdate}
                >
                  {$t("settings.update.restart")}
                </button>
              {/if}
            </div>
          </div>
          <div class="settings-divider"></div>

          <div class="settings-list-row">
            <div class="settings-row-left">
              <div class="settings-icon">
                <FileText size={18} />
              </div>
              <div class="settings-info">
                <div class="settings-title">{$t("settings.logs.title")}</div>
                <div class="settings-desc">{$t("settings.logs.desc")}</div>
              </div>
            </div>
            <div class="settings-row-right">
              <button class="settings-action-btn" onclick={() => openLogViewer("application")}>{$t("settings.logs.open")}</button>
            </div>
          </div>
          <div class="settings-divider"></div>

          <div class="settings-list-row">
            <div class="settings-row-left">
              <div class="settings-icon">
                <Settings2 size={18} />
              </div>
              <div class="settings-info">
                <div class="settings-title">{$t("settings.skill_perf.title")}</div>
                <div class="settings-desc">{$t("settings.skill_perf.desc")}</div>
              </div>
            </div>
            <div class="settings-row-right">
              <label class="settings-switch">
                <span class="st-toggle">
                  <input
                    type="checkbox"
                    checked={modulePerformanceDiagnosticsEnabled}
                    aria-label={$t("settings.skill_perf.enable")}
                    onchange={(event) => toggleModulePerformanceDiagnostics(/** @type {HTMLInputElement} */ (event.currentTarget).checked)}
                  />
                  <span class="st-toggle-slider"></span>
                </span>
              </label>
              <button class="settings-action-btn" onclick={() => openLogViewer("modulePerformance")}>{$t("settings.skill_perf.open")}</button>
            </div>
          </div>
          <div class="settings-divider"></div>

          <div class="settings-list-row">
            <div class="settings-row-left">
              <div class="settings-icon">
                <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r=".5"></circle><circle cx="17.5" cy="10.5" r=".5"></circle><circle cx="8.5" cy="7.5" r=".5"></circle><circle cx="6.5" cy="12.5" r=".5"></circle><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"></path></svg>
              </div>
              <div class="settings-info">
                <div class="settings-title">{$t("settings.title.appearance")}</div>
                <div class="settings-desc">{$t("settings.desc.appearance")}</div>
              </div>
            </div>
            <div class="settings-row-right">
              <div use:slidingPill class="segmented-control">
                <button class="segmented-btn" class:active={$theme === "system"} onclick={() => changeTheme("system")}>{$t("settings.appearance.system")}</button>
                <button class="segmented-btn" class:active={$theme === "light"} onclick={() => changeTheme("light")}>{$t("settings.appearance.light")}</button>
                <button class="segmented-btn" class:active={$theme === "dark"} onclick={() => changeTheme("dark")}>{$t("settings.appearance.dark")}</button>
              </div>
            </div>
          </div>
          <div class="settings-divider"></div>

          <div class="settings-list-row">
            <div class="settings-row-left">
              <div class="settings-icon"><ALargeSmall size={18} /></div>
              <div class="settings-info">
                <div class="settings-title">{$t("settings.title.ui_scale")}</div>
                <div class="settings-desc">{$t("settings.desc.ui_scale")}</div>
              </div>
            </div>
            <div class="settings-row-right">
              <div use:slidingPill class="segmented-control">
                {#each UI_SCALES as scale}
                  <button class="segmented-btn" class:active={$uiScale === scale} onclick={() => selectUiScale(scale)}>{$t("settings.ui_scale." + scale)}</button>
                {/each}
              </div>
            </div>
          </div>
          <div class="settings-divider"></div>

          <div class="settings-list-row">
            <div class="settings-row-left">
              <div class="settings-icon"><House size={18} /></div>
              <div class="settings-info">
                <div class="settings-title">{$t("settings.title.home_view")}</div>
                <div class="settings-desc">{$t("settings.desc.home_view")}</div>
              </div>
            </div>
            <div class="settings-row-right">
              <div use:slidingPill class="segmented-control">
                {#each HOME_VIEWS as view}
                  <button class="segmented-btn" class:active={$homeView === view} onclick={() => changeHomeView(view)}>{$t("settings.home_view." + view)}</button>
                {/each}
              </div>
            </div>
          </div>
          <div class="settings-divider"></div>

          <div class="settings-list-row">
            <div class="settings-row-left">
              <div class="settings-icon">
                <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"></path><path d="M2 12h20"></path></svg>
              </div>
              <div class="settings-info">
                <div class="settings-title">{$t("settings.language_title")}</div>
                <div class="settings-desc">{$t("settings.language_desc")}</div>
              </div>
            </div>
            <div class="settings-row-right">
              <div use:slidingPill class="segmented-control">
                <button class="segmented-btn" class:active={$languagePreference === "system"} onclick={() => switchLanguage("system")}>{$t("settings.language.system")}</button>
                <button class="segmented-btn" class:active={$languagePreference === "zh"} onclick={() => switchLanguage("zh")}>{$t("settings.language.zh")}</button>
                <button class="segmented-btn" class:active={$languagePreference === "en"} onclick={() => switchLanguage("en")}>English</button>
              </div>
            </div>
          </div>
          <div class="settings-divider"></div>

          <div class="settings-list-row settings-list-row--translation">
            <div class="settings-translation-header">
              <div class="settings-row-left">
                <div class="settings-icon">
                  <Languages size={18} />
                </div>
                <div class="settings-info">
                  <div class="settings-title">{$t("settings.translation.title")}</div>
                  <!-- A brief confirmation replaces this line, so quick changes do not move the panel. -->
                  <div class="settings-desc" class:settings-desc--saved={translationJustSaved} role="status">{translationJustSaved
                    ? translationConfigMessageText
                    : $t("settings.translation.mode." + translationProviderOriginal.mode) + " · " + $t("settings.translation.desc")}</div>
                  {#if !translationSettingsExpanded}{@render translationMessage()}{/if}
                </div>
              </div>
              <div class="settings-row-right">
                {#if translationSettingsExpanded}
                  <button
                    type="button"
                    class="icon-btn st-row-action-btn"
                    aria-label={$t("settings.translation.collapse")}
                    disabled={translationConfigSaving || translationConfigTesting}
                    onclick={collapseTranslationSettings}
                  >
                    <ChevronUp size={14} />
                  </button>
                {:else}
                  <button
                    type="button"
                    class="icon-btn st-row-action-btn"
                    aria-label={$t("settings.translation.edit")}
                    disabled={translationConfigSaving || translationConfigTesting}
                    onclick={() => (translationSettingsExpanded = true)}
                  >
                    <Pencil size={13} />
                  </button>
                {/if}
                <label class="settings-translation-header-toggle">
                  <span class="st-toggle">
                    <input
                      type="checkbox"
                      checked={translationProviderConfig.enabled}
                      aria-label={$t("settings.translation.enabled")}
                      disabled={translationConfigSaving || translationConfigTesting}
                      onchange={(event) => saveTranslationChoice({ enabled: /** @type {HTMLInputElement} */ (event.currentTarget).checked })}
                    />
                    <span class="st-toggle-slider"></span>
                  </span>
                </label>
              </div>
            </div>

            {#if translationSettingsExpanded}
              <div class="settings-row-right settings-row-right--translation">
                <div class="settings-translation-grid">
                  <div class="settings-translation-field">
                    <span>{$t("settings.translation.mode")}</span>
                    <div use:slidingPill class="segmented-control settings-translation-provider-control" role="group" aria-label={$t("settings.translation.mode")}>
                      {#each ["system", "free-online", "ai"] as mode}
                        <button
                          type="button"
                          class="segmented-btn"
                          class:active={translationProviderConfig.mode === mode}
                          aria-pressed={translationProviderConfig.mode === mode}
                          disabled={translationConfigSaving || translationConfigTesting}
                          onclick={() => chooseTranslationMode(mode)}
                        >{$t("settings.translation.mode." + mode)}</button>
                      {/each}
                    </div>
                  </div>
                  {#if showSystemPacks}
                    <div class="settings-translation-hint settings-language-packs" role="status">
                      {#if systemPackStatus === "installed"}
                        <Check size={14} aria-hidden="true" />
                      {:else if systemPackStatus === "checking"}
                        <LoaderCircle class="spin" size={13} aria-hidden="true" />
                      {/if}
                      <span>{$t("settings.translation.packs." + systemPackStatus)}</span>
                      {#if systemPackStatus === "installed" || translationConfigTesting}
                        {@render translationTestButton()}
                      {:else if systemPackStatus === "download_required"}
                        <button type="button" class="settings-action-btn" disabled={translationConfigSaving}
                          onclick={() => testTranslationProviderSettings()}>
                          <Download size={13} />{$t("settings.translation.packs.download")}
                        </button>
                      {:else if systemPackStatus === "failed"}
                        <button type="button" class="settings-action-btn" disabled={translationConfigSaving}
                          onclick={() => { systemPackStatus = "checking"; void refreshSystemPacks(); }}>
                          <RotateCcw size={13} />{$t("settings.translation.packs.retry")}
                        </button>
                      {/if}
                    </div>
                    {@render translationMessage()}
                  {:else}
                    <div class="settings-translation-hint">{$t("settings.translation.hint." + translationProviderConfig.mode)}</div>
                  {/if}
                  {#if translationProviderConfig.mode === "free-online"}
                    <OnlineTranslationSettings
                      online={translationProviderConfig.online}
                      disabled={translationConfigSaving || translationConfigTesting}
                      checking={translationConfigTesting}
                      {checkingService}
                      message={translationJustSaved ? "" : translationConfigMessageText}
                      messageFailed={translationMessageFailed}
                      onchange={(online) => saveTranslationChoice({ mode: "free-online", online })}
                      oncheck={testTranslationProviderSettings}
                    />
                  {:else if translationProviderConfig.mode === "ai"}
                    <label class="settings-translation-field">
                      <span>{$t("settings.translation.provider")}</span>
                      <div use:slidingPill class="segmented-control settings-translation-provider-control">
                        <button
                          type="button"
                          class="segmented-btn"
                          class:active={translationProviderConfig.provider === "openai-compatible"}
                          onclick={() => setTranslationProviderField("provider", "openai-compatible")}
                        >
                          {$t("settings.translation.provider_openai")}
                        </button>
                        <button
                          type="button"
                          class="segmented-btn"
                          class:active={translationProviderConfig.provider === "anthropic-messages"}
                          onclick={() => setTranslationProviderField("provider", "anthropic-messages")}
                        >
                          {$t("settings.translation.provider_anthropic")}
                        </button>
                      </div>
                    </label>
                    <label class="settings-translation-field">
                      <span>{$t("settings.translation.base_url")}</span>
                      <input
                        class="text-field mono"
                        value={translationProviderConfig.baseUrl}
                        placeholder="https://api.openai.com/v1"
                        oninput={(event) => setTranslationProviderField("baseUrl", /** @type {HTMLInputElement} */ (event.currentTarget).value)}
                      />
                    </label>
                    <label class="settings-translation-field">
                      <span>{$t("settings.translation.model")}</span>
                      <input
                        class="text-field"
                        value={translationProviderConfig.model}
                        placeholder={$t("settings.translation.model_placeholder")}
                        oninput={(event) => setTranslationProviderField("model", /** @type {HTMLInputElement} */ (event.currentTarget).value)}
                      />
                    </label>
                    <div class="settings-translation-field">
                      <label for="translation-api-key"><span>{$t("settings.translation.api_key")}</span></label>
                      <div class="text-field-group mono">
                        <input
                          id="translation-api-key"
                          type={translationApiKeyVisible ? "text" : "password"}
                          value={translationApiKeyDraft || savedApiKeyMask}
                          placeholder={$t("settings.translation.api_key_placeholder")}
                          autocomplete="off"
                          autocapitalize="off"
                          spellcheck="false"
                          oninput={editTranslationApiKey}
                        />
                        {#if translationApiKeyDraft}
                          {@const label = $t(translationApiKeyVisible ? "settings.translation.api_key_hide" : "settings.translation.api_key_show")}
                          <Tooltip {label} placement="bottom">
                            <button type="button" class="icon-btn settings-key-toggle" aria-label={label}
                              onclick={() => (translationApiKeyVisible = !translationApiKeyVisible)}>
                              {#if translationApiKeyVisible}<EyeOff size={15} />{:else}<Eye size={15} />{/if}
                            </button>
                          </Tooltip>
                        {/if}
                      </div>
                    </div>
                    {#if translationKeyMovesToNewAddress}
                      <div class="settings-translation-hint settings-translation-hint--warning" role="status">{$t("settings.translation.api_key_new_address")}</div>
                    {/if}
                    <div class="settings-translation-actions">
                      {#if translationAiUnsaved}
                        <button type="button" class="settings-action-btn primary"
                          disabled={!translationAiComplete || translationConfigSaving || translationConfigTesting}
                          onclick={saveTranslationAiSettings}>{$t("settings.translation.save")}</button>
                      {/if}
                      {@render translationTestButton()}
                      {#if translationAiDirty}
                        <button type="button" class="settings-action-btn" disabled={translationConfigSaving || translationConfigTesting}
                          onclick={resetTranslationAiForm}>{$t("skills.viewer.cancel")}</button>
                      {/if}
                    </div>
                    {#if translationAiPending}
                      <div class="settings-translation-hint">{$t("settings.translation.ai_pending", { mode: $t("settings.translation.mode." + translationProviderOriginal.mode) })}</div>
                    {/if}
                    {@render translationMessage()}
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        </div>
      </div>
    {/if}

    {#if $activeSettingsTab === "tools"}
      <div class="st-section">
        <div class="st-card">
          {#each builtInSettingsTools as tool, index (tool.id)}
            {#if index > 0}<div class="st-divider"></div>{/if}
            <div
              class="st-row-block"
              data-settings-tool-id={tool.id}
            >
              <div class="st-row">
                <div class="st-row-left st-row-left--tool">
                  <button
                    type="button"
                    class="icon-btn st-row-expand-btn"
                    aria-label={settingsToolExpanded(tool.id) ? $t("settings.tools.collapse_details") : $t("settings.tools.expand_details")}
                    aria-expanded={settingsToolExpanded(tool.id)}
                    onclick={() => toggleSettingsToolDetails(tool.id)}
                  >
                    {#if settingsToolExpanded(tool.id)}
                      <ChevronDown size={13} strokeWidth={2} />
                    {:else}
                      <ChevronRight size={13} strokeWidth={2} />
                    {/if}
                  </button>
                  <div class="st-row-main">
                    <div class="st-row-title">
                      <ToolIcon toolId={tool.id} size={20} style="margin-right:8px;" />
                      <span class="st-row-tool-name">{tool.name}</span>
                      {#if tool.presence_app_detected}
                        <span class="st-presence-badge">APP</span>
                      {/if}
                      {#if tool.presence_ide_detected}
                        <span class="st-presence-badge">IDE</span>
                      {/if}
                      {#if tool.presence_cli_detected}
                        {#if tool.id === "trae" || tool.id === "trae-cn"}
                          <Tooltip label={$t("settings.tools.trae_shared_cli")} placement="bottom">
                            <span class="st-presence-badge">CLI</span>
                          </Tooltip>
                        {:else}
                          <span class="st-presence-badge">CLI</span>
                        {/if}
                      {/if}
                    </div>
                  </div>
                </div>
                <div class="st-row-right">
                  <label class="st-toggle">
                    <input type="checkbox" checked={$managedToolIds.includes(tool.id)} onchange={() => toggleManaged(tool.id)} />
                  <span class="st-toggle-slider"></span>
                </label>
              </div>
              </div>
              {#if settingsToolExpanded(tool.id)}
              <div class="st-fields">
                {#each tool.folders || [] as folder (folder.default_path)}
                  {@render toolFolder(tool, folder)}
                {/each}
              </div>
              {/if}
            </div>
          {/each}

          {#each customTools as customTool (customTool.id)}
            <div class="st-divider"></div>
            <div class="st-row-block" data-settings-tool-id={customTool.id}>
              <div class="st-row">
                <div class="st-row-left st-row-left--tool">
                  <button
                    type="button"
                    class="icon-btn st-row-expand-btn"
                    aria-label={settingsToolExpanded(customTool.id) ? $t("settings.tools.collapse_details") : $t("settings.tools.expand_details")}
                    aria-expanded={settingsToolExpanded(customTool.id)}
                    onclick={() => toggleSettingsToolDetails(customTool.id)}
                  >
                    {#if settingsToolExpanded(customTool.id)}
                      <ChevronDown size={13} strokeWidth={2} />
                    {:else}
                      <ChevronRight size={13} strokeWidth={2} />
                    {/if}
                  </button>
                  <div class="st-row-main">
                    <div class="st-row-title"><ToolIcon toolId={customTool.id} size={20} style="margin-right:8px;" /> {customTool.name} <span class="st-badge-custom">{$t("settings.tools.badge_custom")}</span></div>
                  </div>
                </div>
                <div class="st-row-right">
                  {#if settingsEditingId !== customTool.id}
                    <Tooltip label={$t("settings.tools.edit")} placement="bottom">
                      <button
                        type="button"
                        class="icon-btn st-row-action-btn"
                        aria-label={$t("settings.tools.edit")}
                        disabled={settingsSaving}
                        onclick={() => openSettingsEdit(customTool.id)}
                      >
                        <Pencil size={13} />
                      </button>
                    </Tooltip>
                  {:else}
                    <div class="st-edit-actions">
                      <Tooltip label={$t("settings.tools.cancel")} placement="bottom">
                        <button
                          type="button"
                          class="icon-btn st-row-action-btn"
                          aria-label={$t("settings.tools.cancel")}
                          disabled={settingsSaving}
                          onclick={cancelSettingsEdit}
                        >
                          <X size={13} />
                      </button>
                    </Tooltip>
                    {#if settingsDirty}
                      <Tooltip label={$t("settings.tools.confirm")} placement="bottom">
                        <button
                          type="button"
                          class="icon-btn st-row-action-btn"
                          aria-label={$t("settings.tools.confirm")}
                          disabled={settingsSaving}
                          onclick={confirmSettingsEdit}
                        >
                          <Check size={13} />
                        </button>
                      </Tooltip>
                    {/if}
                    </div>
                  {/if}
                  <label class="st-toggle">
                    <input type="checkbox" checked={$managedToolIds.includes(customTool.id)} onchange={() => toggleManaged(customTool.id)} />
                    <span class="st-toggle-slider"></span>
                  </label>
                  <button class="btn-delete" onclick={() => doRemoveCustomTool(customTool.id)}>{$t("settings.tools.delete")}</button>
                </div>
              </div>
              {#if settingsToolExpanded(customTool.id)}
              <div class="st-fields" class:st-fields--editing={settingsEditingId === customTool.id}>
                <div class="st-field-row">
                  <span class="st-field-label">{$t("settings.tools.label_rule_directory")}</span>
                  {#if settingsEditingId === customTool.id}
                    <input class="text-field mono" value={customTool.rule_directory || ""} oninput={(e) => { if (e.target) setCustomToolField(customTool.id, "rule_directory", /** @type {HTMLInputElement} */ (e.target).value); }} />
                    <div class="st-field-actions">
                      <Tooltip label={$t("settings.tools.pick_folder")} placement="bottom">
                        <button class="icon-btn st-picker-btn" onclick={() => pickCustomToolPath(customTool.id, "rule_directory", true)} aria-label={$t("settings.tools.pick_folder")}><Folder size={13} /></button>
                      </Tooltip>
                    </div>
                  {:else}
                    <span class="st-field-value">{customTool.rule_directory || $t("settings.tools.value_missing")}</span>
                  {/if}
                </div>
                <div class="st-field-row">
                  <span class="st-field-label">{$t("settings.tools.label_global_rule_file")}</span>
                  {#if settingsEditingId === customTool.id}
                    <input class="text-field mono" value={customTool.global_rule_file || ""} oninput={(e) => { if (e.target) setCustomToolField(customTool.id, "global_rule_file", /** @type {HTMLInputElement} */ (e.target).value); }} />
                    <div class="st-field-actions">
                      <Tooltip label={$t("settings.tools.pick_file")} placement="bottom">
                        <button class="icon-btn st-picker-btn" onclick={() => pickCustomToolPath(customTool.id, "global_rule_file", false)} aria-label={$t("settings.tools.pick_file")}><FileText size={13} /></button>
                      </Tooltip>
                    </div>
                  {:else}
                    <span class="st-field-value">{customTool.global_rule_file || $t("settings.tools.value_missing")}</span>
                  {/if}
                </div>
                <div class="st-field-row">
                  <span class="st-field-label">{$t("settings.tools.label_skills")}</span>
                  {#if settingsEditingId === customTool.id}
                    <input class="text-field mono" value={customTool.skills_dir || ""} oninput={(e) => { if (e.target) setCustomToolField(customTool.id, "skills_dir", /** @type {HTMLInputElement} */ (e.target).value); }} />
                    <div class="st-field-actions">
                      <Tooltip label={$t("settings.tools.pick_folder")} placement="bottom">
                        <button class="icon-btn st-picker-btn" onclick={() => pickCustomToolPath(customTool.id, "skills_dir", true)} aria-label={$t("settings.tools.pick_folder")}><Folder size={13} /></button>
                      </Tooltip>
                    </div>
                  {:else}
                    <span class="st-field-value">{customTool.skills_dir || $t("settings.tools.value_missing")}</span>
                  {/if}
                </div>
                <div class="st-field-row">
                  <span class="st-field-label">{$t("settings.tools.label_mcp_config")}</span>
                  {#if settingsEditingId === customTool.id}
                    <input class="text-field mono" value={customTool.mcp_config || ""} oninput={(e) => { if (e.target) setCustomToolField(customTool.id, "mcp_config", /** @type {HTMLInputElement} */ (e.target).value); }} />
                    <div class="st-field-actions">
                      <Tooltip label={$t("settings.tools.pick_file")} placement="bottom">
                        <button class="icon-btn st-picker-btn" onclick={() => pickCustomToolPath(customTool.id, "mcp_config", false)} aria-label={$t("settings.tools.pick_file")}><FileText size={13} /></button>
                      </Tooltip>
                    </div>
                  {:else}
                    <span class="st-field-value">{customTool.mcp_config || $t("settings.tools.value_missing")}</span>
                  {/if}
                </div>
                <div class="st-field-row">
                  <span class="st-field-label">{$t("settings.tools.label_tool_config_files")}</span>
                  {#if settingsEditingId === customTool.id}
                    <input class="text-field mono" value={customTool.tool_config || ""} oninput={(e) => { if (e.target) setCustomToolField(customTool.id, "tool_config", /** @type {HTMLInputElement} */ (e.target).value); }} />
                    <div class="st-field-actions">
                      <Tooltip label={$t("settings.tools.pick_file")} placement="bottom">
                        <button class="icon-btn st-picker-btn" onclick={() => pickCustomToolPath(customTool.id, "tool_config", false)} aria-label={$t("settings.tools.pick_file")}><FileText size={13} /></button>
                      </Tooltip>
                    </div>
                  {:else}
                    <span class="st-field-value">{customTool.tool_config || $t("settings.tools.value_missing")}</span>
                  {/if}
                </div>
              </div>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {/if}

  </div>
</div>

{#if showAddTool}
  <div
    class="modal-overlay"
    role="presentation"
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) closeAddTool();
    }}
    onkeydown={(e) => {
      if (e.target !== e.currentTarget) return;
      if (e.key === "Escape" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        closeAddTool();
      }
    }}
  >
    <div class="modal add-tool-modal" role="dialog" aria-modal="true" tabindex="0">
      <div class="modal-header add-tool-modal-header">
        <div class="add-tool-title-block">
          <h3 class="modal-title">{$t("settings.tools.add_title")}</h3>
          <p class="add-tool-intro">{$t("settings.tools.add_intro")}</p>
        </div>
        <Tooltip label={$t("settings.tools.add_close")} placement="bottom">
          <button class="btn-close" onclick={closeAddTool} aria-label={$t("settings.tools.add_close")}><X size={16} /></button>
        </Tooltip>
      </div>
      <div class="modal-body add-tool-modal-body">
        <div class="add-tool-field">
          <label for="add-tool-name" class="add-tool-required-label">
            <span>{$t("settings.tools.add_name")}</span>
            <span class="required-mark" aria-hidden="true">*</span>
          </label>
          <input id="add-tool-name" class="text-field" bind:value={newTool.name} required aria-required="true" aria-label={$t("settings.tools.add_name")} />
        </div>
        <div class="add-tool-field">
          <label for="add-tool-folder">{$t("settings.tools.label_folder")}</label>
          <div class="add-tool-path-row">
            <input id="add-tool-folder" class="text-field mono" bind:value={newTool.config_dir} placeholder="~/.my-agent" onchange={lookIntoNewToolFolder} />
            <Tooltip label={$t("settings.tools.pick_folder")} placement="bottom">
              <button type="button" class="icon-btn st-picker-btn" onclick={pickNewToolConfigFolder} aria-label={$t("settings.tools.pick_folder")}><Folder size={13} /></button>
            </Tooltip>
          </div>
          {#if newToolLookup?.error}<span class="st-field-note st-field-note--error" role="alert">{newToolLookup.error}</span>{/if}
        </div>
        {#if newToolLookup && !newToolLookup.error}
          <p class="add-tool-intro" role="status">{$t(Object.keys(newToolLookup.found).length ? "settings.tools.add_found" : "settings.tools.add_nothing_found")}</p>
          <div class="add-tool-field">
            <label for="add-tool-rule-directory">{$t("settings.tools.label_rule_directory")}</label>
            <div class="add-tool-path-row">
              <input id="add-tool-rule-directory" class="text-field mono" bind:value={newTool.rule_directory} />
              <Tooltip label={$t("settings.tools.pick_folder")} placement="bottom">
                <button type="button" class="icon-btn st-picker-btn" onclick={() => pickNewToolPath("rule_directory", true)} aria-label={$t("settings.tools.pick_folder")}><Folder size={13} /></button>
              </Tooltip>
            </div>
          </div>
          <div class="add-tool-field">
            <label for="add-tool-global-rule-file">{$t("settings.tools.label_global_rule_file")}</label>
            <div class="add-tool-path-row">
              <input id="add-tool-global-rule-file" class="text-field mono" bind:value={newTool.global_rule_file} />
              <Tooltip label={$t("settings.tools.pick_file")} placement="bottom">
                <button type="button" class="icon-btn st-picker-btn" onclick={() => pickNewToolPath("global_rule_file", false)} aria-label={$t("settings.tools.pick_file")}><FileText size={13} /></button>
              </Tooltip>
            </div>
          </div>
          <div class="add-tool-field">
            <label for="add-tool-skills">{$t("settings.tools.label_skills")}</label>
            <div class="add-tool-path-row">
              <input id="add-tool-skills" class="text-field mono" bind:value={newTool.skills_dir} />
              <Tooltip label={$t("settings.tools.pick_folder")} placement="bottom">
                <button type="button" class="icon-btn st-picker-btn" onclick={() => pickNewToolPath("skills_dir", true)} aria-label={$t("settings.tools.pick_folder")}><Folder size={13} /></button>
              </Tooltip>
            </div>
          </div>
          <div class="add-tool-field">
            <label for="add-tool-mcp-config">{$t("settings.tools.label_mcp_config")}</label>
            <div class="add-tool-path-row">
              <input id="add-tool-mcp-config" class="text-field mono" bind:value={newTool.mcp_config} />
              <Tooltip label={$t("settings.tools.pick_file")} placement="bottom">
                <button type="button" class="icon-btn st-picker-btn" onclick={() => pickNewToolPath("mcp_config", false)} aria-label={$t("settings.tools.pick_file")}><FileText size={13} /></button>
              </Tooltip>
            </div>
          </div>
          <div class="add-tool-field">
            <label for="add-tool-tool-config">{$t("settings.tools.label_tool_config_files")}</label>
            <div class="add-tool-path-row">
              <input id="add-tool-tool-config" class="text-field mono" bind:value={newTool.tool_config} />
              <Tooltip label={$t("settings.tools.pick_file")} placement="bottom">
                <button type="button" class="icon-btn st-picker-btn" onclick={() => pickNewToolPath("tool_config", false)} aria-label={$t("settings.tools.pick_file")}><FileText size={13} /></button>
              </Tooltip>
            </div>
          </div>
        {/if}
      </div>
      <div class="modal-footer add-tool-modal-footer">
        <button class="btn btn-cancel" onclick={closeAddTool}>{$t("settings.tools.cancel")}</button>
        <button type="button" class="btn btn-primary" disabled={!newTool.name.trim()} onclick={doAddCustomTool}><Check size={14} /> {$t("settings.tools.add_confirm")}</button>
      </div>
    </div>
  </div>
{/if}

{#snippet translationTestButton()}
  <button type="button" class="settings-action-btn"
    disabled={translationConfigSaving || translationConfigTesting
      || (translationProviderConfig.mode === "ai" && !translationAiComplete)}
    onclick={() => testTranslationProviderSettings()}>
    {#if translationConfigTesting}<LoaderCircle class="spin" size={13} />{/if}{translationTestLabel}
  </button>
{/snippet}

{#snippet translationMessage()}
  {#if translationConfigMessageText && !translationJustSaved}
    <div class="settings-translation-message" class:failed={translationMessageFailed} role="status">{translationConfigMessageText}</div>
  {/if}
{/snippet}

<ConfirmDialog bind:this={confirmDialog} />

<style>
  .settings-group-card { background: var(--bg-group); border-radius: var(--radius-panel); overflow: hidden; display: flex; flex-direction: column; }
  .settings-list-row { display: flex; justify-content: space-between; align-items: center; padding: 12px 16px; }
  .settings-list-row--translation { flex-direction: column; align-items: stretch; gap: 12px; }
  .settings-translation-header { display: flex; align-items: center; justify-content: space-between; gap: 16px; min-width: 0; }
  .settings-row-left { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .settings-icon { display: flex; align-items: center; justify-content: center; width: 32px; height: 32px; font-size: 15px; background: var(--bg-hover); border-radius: 8px; flex-shrink: 0; }
  .settings-info { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .settings-title { font-size: 13px; font-weight: 500; color: var(--color-text-main); }
  .settings-desc { font-size: 11px; color: var(--color-text-muted); }
  .settings-version-line { display: flex; align-items: center; gap: 8px; }
  .settings-runtime-badge { max-width: 140px; padding: 2px 7px; border-radius: 999px; background: color-mix(in srgb, var(--accent) 8%, transparent); color: var(--accent); font-size: 11px; line-height: 1.4; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .settings-runtime-desc { color: var(--color-text-muted); font-size: 11px; line-height: 1.4; overflow-wrap: anywhere; }
  .settings-update-status { max-width: 560px; color: var(--color-text-muted); font-size: 11px; line-height: 1.45; overflow-wrap: anywhere; }
  .settings-update-status--available { color: var(--color-warning); }
  .settings-update-status--failed { color: var(--color-danger); }
  .settings-update-status--restart { color: var(--color-success); }
  .settings-row-right { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
  .settings-row-right--translation { width: 100%; justify-content: flex-start; padding-left: 44px; box-sizing: border-box; }
  .settings-translation-grid { display: flex; flex-direction: column; gap: 10px; width: min(100%, 640px); }
  .settings-translation-field { min-width: 0; display: grid; grid-template-columns: 96px minmax(0, 1fr); align-items: center; gap: 12px; }
  .settings-translation-header-toggle { display: inline-flex; align-items: center; gap: 10px; min-height: 28px; cursor: pointer; }
  .settings-translation-field span { font-size: 11px; color: var(--color-text-muted); line-height: 1.4; }
  .settings-translation-hint { padding-left: 108px; color: var(--color-text-muted); font-size: 12px; line-height: 1.6; }
  .settings-translation-hint--warning { margin-top: -4px; color: var(--color-warning); }
  .settings-key-toggle { width: 24px; height: 24px; margin-right: -4px; border-radius: 6px; }
  .settings-translation-actions { display: flex; align-items: center; gap: 8px; padding-left: 108px; }
  .settings-translation-message.failed { color: var(--color-danger); }
  .settings-translation-grid > .settings-translation-message { margin-top: 0; padding-left: 108px; font-size: 12px; }
  .settings-language-packs button { margin-left: auto; flex-shrink: 0; }
  .settings-desc--saved { color: var(--accent); }
  .settings-language-packs { display: flex; align-items: center; gap: 5px; }
  .settings-translation-provider-control { height: var(--control-height); min-height: var(--control-height); justify-content: stretch; }
  .settings-translation-provider-control .segmented-btn { flex: 1 1 0; min-width: 0; min-height: 0; height: 100%; padding: 0 8px; }
  .settings-translation-message { margin-top: 2px; color: var(--accent); font-size: 11px; line-height: 1.45; }
  .settings-switch { display: inline-flex; align-items: center; gap: 8px; color: var(--color-text-muted); font-size: 11px; white-space: nowrap; cursor: pointer; }
  .settings-divider { height: 1px; background: var(--border-color); margin: 0 16px; }
  .inject-msg { font-size: 11px; color: var(--accent); padding: 6px 10px; background: color-mix(in srgb, var(--accent) 8%, transparent); border-radius: 8px; margin-bottom: 10px; }
  .settings-log-scroll { display: flex; flex-direction: column; min-height: 0; overflow: hidden; }
  .settings-log-viewer-wrap { flex: 1 1 0; min-height: 0; display: flex; flex-direction: column; gap: 12px; }
  .settings-log-viewer-wrap :global(.file-viewer-shell) { flex: 1 1 0; min-height: 0; }
  .settings-log-viewer-wrap :global(.file-viewer-titlebar) { padding-left: calc((var(--file-viewer-header-height) - 30px) / 2); }
  .settings-log-viewer-wrap :global(.file-viewer-content) { background: var(--bg-card); }
  .settings-log-viewer-wrap :global(.cm-content),
  .settings-log-viewer-wrap :global(.cm-line) {
    overflow-wrap: anywhere;
    word-break: break-all;
  }
  .settings-log-days { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; min-width: 0; padding: 0 2px; }
  .settings-log-day { min-height: 28px; padding: 0 10px; border-radius: 999px; border: 0; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; cursor: pointer; }
  .settings-log-day.active { color: var(--color-text-main); background: var(--toolbar-pill-selected); }
  .settings-log-empty,
  .settings-log-truncated { color: var(--color-text-muted); font-size: 11px; }
  .settings-log-truncated { padding: 3px 8px; border-radius: 999px; color: var(--color-warning); background: color-mix(in srgb, var(--color-warning) 8%, transparent); }

  .st-section { margin-bottom: 28px; }
  .st-card { background: var(--bg-group); border-radius: var(--radius-panel); padding: 0; overflow: hidden; }
  .st-divider { height: 1px; background: var(--border-color); margin: 0 16px; }
  .st-row { display: flex; align-items: center; justify-content: space-between; padding: 14px 18px; }
  .st-row-block { padding: 4px 16px; }
  .st-row-block .st-row { position: relative; padding: 6px 0; }
  /* The expand button covers its whole row. What has its own action or tooltip stays above it. */
  .st-row-expand-btn::after { content: ""; position: absolute; inset: 0; }
  .st-row-block .st-row-right, .st-row-title :global(.tooltip-host) { position: relative; z-index: 1; }
  .st-row-left { flex: 1; min-width: 0; }
  .st-row-left--tool { display: flex; align-items: center; gap: 8px; }
  .st-row-main { min-width: 0; }
  .st-row-title { display: flex; align-items: center; min-width: 0; font-size: 13px; font-weight: 500; color: var(--color-text-main); }
  .st-row-tool-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .st-row-right { display: flex; align-items: center; gap: 12px; flex-shrink: 0; margin-left: 16px; }
  .st-row-expand-btn,
  .st-row-action-btn { width: 28px; height: 28px; border-radius: 8px; }
  .st-edit-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }

  .st-edit-actions :global(.btn) {
    height: var(--control-height);
    min-height: var(--control-height);
    transition: none;
  }
  .st-toggle { position: relative; display: inline-block; width: 36px; height: 16px; cursor: pointer; }
  .st-toggle input { opacity: 0; width: 0; height: 0; }
  .st-toggle-slider { position: absolute; inset: 0; background: var(--switch-off); border-radius: 999px; transition: background 0.25s; }
  .st-toggle-slider::before { content: ""; position: absolute; width: 22px; height: 13px; left: 1.5px; top: 1.5px; background: #fff; border-radius: 999px; transition: transform 0.25s; }
  .st-toggle input:checked + .st-toggle-slider { background: var(--accent); }
  .st-toggle input:checked + .st-toggle-slider::before { transform: translateX(11px); }

  .st-fields { display: flex; flex-direction: column; gap: 8px; margin-top: 0; padding: 4px 0 10px; }
  .st-field-row { display: grid; grid-template-columns: 150px minmax(0, 1fr) auto auto; align-items: center; gap: 10px; min-height: 22px; }
  .st-fields--editing .st-field-row { grid-template-columns: 150px minmax(0, 1fr) auto; }
  .st-field-label { font-size: 11px; color: var(--color-text-muted); white-space: nowrap; }
  .st-field-label--clients { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 6px; }
  .st-field-label--clients .st-presence-badge { margin-left: 0; }
  .st-field-value { min-width: 0; font-size: 11px; color: var(--color-text-muted); font-family: var(--font-mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .st-field-attention { max-width: 160px; padding: 2px 7px; border-radius: 999px; color: var(--color-warning); background: color-mix(in srgb, var(--color-warning) 8%, transparent); font-size: 11px; line-height: 1.4; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .st-source-badge { max-width: 140px; justify-self: end; padding: 2px 7px; border-radius: 999px; color: var(--color-text-muted); font-size: 11px; line-height: 1.4; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; background: var(--bg-subtle); }
  .st-source-badge--override { color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .st-field-note { grid-column: 2 / -1; font-size: 11px; line-height: 1.5; color: var(--color-text-muted); }
  .st-field-note--error { color: var(--color-danger); }
  .st-field-actions { display: inline-flex; align-items: center; justify-content: flex-end; gap: 10px; }
  .st-inline-segmented { min-width: 0; justify-self: start; }
  .st-presence-badge { flex-shrink: 0; margin-left: 8px; padding: 1px 6px; border-radius: 4px; color: var(--color-text-muted); background: var(--bg-subtle); font-size: 10px; line-height: 1.4; font-weight: 500; }
  .st-badge-custom { font-size: 10px; padding: 1px 6px; background: color-mix(in srgb, var(--color-warning) 12%, transparent); color: var(--color-warning); border-radius: 4px; margin-left: 6px; font-weight: 400; }

  .btn-delete { display: inline-flex; align-items: center; justify-content: center; font-size: 12px; font-weight: 500; min-height: var(--control-height); padding: 0 12px; background: var(--bg-danger); color: var(--color-danger); border: none; border-radius: 8px; cursor: pointer; transition: background 0.15s, color 0.15s; box-sizing: border-box; }
  .btn-delete:hover { background: color-mix(in srgb, var(--color-danger) 16%, transparent); color: var(--color-danger); }
  .st-picker-btn { width: 28px; height: 28px; border-radius: 8px; align-self: center; }

  .modal-overlay { position: fixed; inset: 0; background: var(--overlay-bg); display: flex; align-items: center; justify-content: center; z-index: 1000; }
  .add-tool-modal { max-width: 680px; width: min(94vw, 680px); }
  .add-tool-modal-header { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .add-tool-title-block { display: flex; flex: 1; min-width: 0; flex-direction: column; gap: 6px; }
  .add-tool-modal-header h3 { font-size: 15px; font-weight: 600; color: var(--color-text-main); margin: 0; }
  .add-tool-intro { margin: 0; max-width: none; font-size: 12px; line-height: 1.5; color: var(--color-text-muted); }
  .add-tool-modal-body { display: flex; flex-direction: column; gap: 12px; max-height: min(64vh, 540px); overflow-x: hidden; overflow-y: auto; }
  .add-tool-field { display: flex; min-width: 0; flex-direction: column; gap: 4px; }
  .add-tool-field label,
  .add-tool-label { font-size: 11px; font-weight: 500; color: var(--color-text-muted); }
  .add-tool-required-label { display: inline-flex; align-items: center; gap: 3px; width: fit-content; }
  .required-mark { color: var(--color-danger); font-weight: 600; }
  .add-tool-path-row { display: grid; min-width: 0; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 8px; }
  .add-tool-modal-footer { display: flex; justify-content: flex-end; gap: 12px; }

</style>
