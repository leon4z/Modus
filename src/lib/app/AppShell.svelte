<script>
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { Telescope, Check, PanelLeft } from "lucide-svelte";
  import { onMount, untrack } from "svelte";
  import Sidebar from "$lib/app/components/Sidebar.svelte";
  import RulesModule from "$lib/features/rules/components/RulesModule.svelte";
  import AppContextMenu from "$lib/shared/components/AppContextMenu.svelte";
  import ConfirmDialog from "$lib/shared/components/ConfirmDialog.svelte";

  import Dashboard from "$lib/features/dashboard/components/Dashboard.svelte";
  import AgentsModule from "$lib/features/agents/components/AgentsModule.svelte";
  import SkillDialog from "$lib/features/skills/components/SkillDialog.svelte";
  import SkillsModule from "$lib/features/skills/components/SkillsModule.svelte";
  import { DiscoverModule } from "$lib/features/discover/index.js";
  import McpPanel from "$lib/features/mcp/components/McpPanel.svelte";
  import SettingsModule from "$lib/features/settings/components/SettingsModule.svelte";
  import DesignPreview from "$lib/dev/components/DesignPreview.svelte";
  import { confirmDiscard, hasUnsavedChanges, setDiscardPrompt } from "$lib/shared/unsavedChanges.js";
  import { listenForHeldQuit, quitDiscardingChanges, setUnsavedChanges } from "$lib/app/quitGuard.js";
  import { shortcutAction } from "$lib/app/shortcuts.js";
  import { lastOutsideChange } from "$lib/shared/api/outsideChange.js";
  import { takeOpenedElsewhere } from "$lib/shared/api/openFile.js";
  import { normalizePrimaryView } from "$lib/app/views.js";
  import { loadTools, activeView, activeToolId, detectedTools, managedToolIds, appInitialized, theme } from "$lib/features/tools/index.js";
  import {
    invalidateSkillInventory,
    prewarmSkillInventory,
  } from "$lib/features/skills/queries/skillInventoryQuery.js";
  import { UpdatePrompt, appUpdateState, loadAppUpdateState, runAppUpdateCheck } from "$lib/features/appUpdates/index.js";
  import { applyLanguagePreference, t } from "$lib/shared/i18n/index.js";
  import { changeUiScale, getDamagedConfigCopy, isInitialized, getLanguage, getTheme, getModulePerformanceDiagnosticsEnabled, loadUiScale, sendUsageCount, stepUiScale } from "$lib/features/settings/index.js";
  import { setModulePerformanceDiagnosticsEnabledState } from "$lib/shared/diagnostics/modulePerformance.js";
  import { getHandledNewToolIds, getManagedTools, setHandledNewToolIds, setManagedTools } from "$lib/features/tools/index.js";
  import {
    getVisualVerificationToolId,
    getVisualVerificationView,
    isVisualVerificationMode,
  } from "$lib/dev/visualVerification/fixtures.js";

  /** @type {any} */
  let dashboardRef = $state(null);
  /** @type {any} */
  let agentsModuleRef = $state(null);
  /** @type {any} */
  let rulesModuleRef = $state(null);
  /** @type {any} */
  let skillsModuleRef = $state(null);
  /** @type {any} */
  let mcpModuleRef = $state(null);
  /** @type {any} */
  let discoverModuleRef = $state(null);
  let discoverOpened = $state(false);
  /** @type {any} */
  let skillDialogRef = $state(null);
  let skillDialogOpen = $state(false);
  let confirmDialog = $state(/** @type {any} */ (null));
  let confirmOpen = $state(false);

  $effect(() => {
    void setUnsavedChanges($hasUnsavedChanges).catch(() => {});
  });

  onMount(() => {
    setDiscardPrompt(() => confirmDialog.show({
      title: $t("global.unsaved.discard"),
      confirmLabel: $t("skills.ui.drop"),
      cancelLabel: $t("global.unsaved.keep"),
      variant: "danger",
    }));
    const listening = listenForHeldQuit(async () => {
      if (await confirmDiscard()) await quitDiscardingChanges();
    }).catch(() => null);
    return () => {
      setDiscardPrompt(null);
      void listening.then((stop) => stop?.());
    };
  });

  // First-run onboarding
  let showOnboarding = $state(false);
  let configNotice = $state("");
  /** @type {Record<string,boolean>} */
  let onboardingSelections = $state({});
  /** @type {any[]} */
  let newToolsDetected = $state([]);
  let showNewToolsPrompt = $state(false);
  /** @type {string[]} */
  let handledNewToolIds = $state([]);

  // Shared search state for SkillsModule
  let globalSearchQuery = $state("");
  let searchOpen = $state(false);
  let sidebarCollapsed = $state(false);
  let sidebarWidth = $state(200);
  let windowActive = $state(true);
  let contentScrolled = $state(false);

  // Only the page's own scroller passes under the toolbar; nested panes keep their own edges.
  /** @param {Event} event */
  function trackContentScroll(event) {
    const target = event.target;
    if (target instanceof HTMLElement && target.classList.contains("view-scroll-content")) {
      contentScrolled = target.scrollTop > 0;
    }
  }

  $effect(() => {
    void currentView;
    contentScrolled = false;
  });
  const SIDEBAR_COLLAPSED_KEY = "modus.sidebar.collapsed";
  const FOCUS_DISCOVERY_COOLDOWN_MS = 30000;
  const OUTSIDE_CHANGE_INTERVAL_MS = 2_000;
  const SKILL_INVENTORY_PREWARM_DELAY_MS = 250;
  const APP_UPDATE_STARTUP_DELAY_MS = 800;
  const APP_UPDATE_BACKGROUND_CHECK_COOLDOWN_MS = 30 * 60 * 1000;
  // The backend applies the same limits: once a day, or again after an hour if the last check failed.
  const APP_UPDATE_STARTUP_CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;
  const APP_UPDATE_STARTUP_CHECK_RETRY_MS = 60 * 60 * 1000;
  const APP_UPDATE_KEEPWARM_INTERVAL_MS = 15 * 60 * 1000;
  const APP_UPDATE_AUTOMATIC_BLOCKED_STATUSES = new Set([
    "checking",
    "downloading",
    "installing",
    "restart_needed",
  ]);
  let lastFocusDiscoveryAt = Date.now();
  /** @type {string | null} */
  let seenOutsideChange = null;
  let lastAppUpdateStartupCheckAt = 0;
  let appUpdateStartupCheckInFlight = false;
  let appUpdateStateLoaded = false;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let skillInventoryPrewarmTimer = null;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let appUpdateStartupTimer = null;
  /** @type {ReturnType<typeof setInterval> | null} */
  let appUpdateKeepwarmInterval = null;

  function cancelSkillInventoryPrewarm() {
    if (skillInventoryPrewarmTimer === null) return;
    clearTimeout(skillInventoryPrewarmTimer);
    skillInventoryPrewarmTimer = null;
  }

  function scheduleSkillInventoryPrewarm() {
    cancelSkillInventoryPrewarm();
    skillInventoryPrewarmTimer = setTimeout(() => {
      skillInventoryPrewarmTimer = null;
      void prewarmSkillInventory();
    }, SKILL_INVENTORY_PREWARM_DELAY_MS);
  }

  function cancelAppUpdateStartupCheck() {
    if (appUpdateStartupTimer === null) return;
    clearTimeout(appUpdateStartupTimer);
    appUpdateStartupTimer = null;
  }

  function canRunBackgroundAppUpdateCheck() {
    return appUpdateStateLoaded && $appInitialized && !showOnboarding && !showNewToolsPrompt;
  }

  /** @param {any} state */
  function canRunAutomaticAppUpdateStateCheck(state) {
    return state?.canCheck && state.autoCheck !== false && !APP_UPDATE_AUTOMATIC_BLOCKED_STATUSES.has(String(state.status || ""));
  }

  /** @param {any} state @param {number} now */
  function isAutomaticAppUpdateCheckDue(state, now) {
    /** @param {unknown} value @param {number} interval */
    const passed = (value, interval) => {
      const last = Date.parse(String(value || ""));
      return !Number.isFinite(last) || now - last >= interval;
    };
    return passed(state?.lastStartupCheckAt, APP_UPDATE_STARTUP_CHECK_RETRY_MS)
      && passed(state?.lastSuccessfulCheckAt, APP_UPDATE_STARTUP_CHECK_INTERVAL_MS);
  }

  /**
   * @param {{ requireReadyUi?: boolean, respectCooldown?: boolean }} [options]
   */
  async function requestAppUpdateStartupCheck(options = {}) {
    const requireReadyUi = options.requireReadyUi === true;
    const respectCooldown = options.respectCooldown !== false;
    if (requireReadyUi && !canRunBackgroundAppUpdateCheck()) return;
    if (appUpdateStartupCheckInFlight) return;

    const now = Date.now();
    if (
      respectCooldown &&
      lastAppUpdateStartupCheckAt > 0 &&
      now - lastAppUpdateStartupCheckAt < APP_UPDATE_BACKGROUND_CHECK_COOLDOWN_MS
    ) {
      return;
    }

    const state = $appUpdateState;
    if (!canRunAutomaticAppUpdateStateCheck(state)) return;
    if (respectCooldown && !isAutomaticAppUpdateCheckDue(state, now)) return;

    appUpdateStartupCheckInFlight = true;
    lastAppUpdateStartupCheckAt = now;
    try {
      if (requireReadyUi && !canRunBackgroundAppUpdateCheck()) return;
      await runAppUpdateCheck("startup");
    } catch {
      /* keep automatic update checks best-effort */
    } finally {
      appUpdateStartupCheckInFlight = false;
    }
  }

  function startAppUpdateKeepwarm() {
    if (appUpdateKeepwarmInterval !== null) return;
    appUpdateKeepwarmInterval = setInterval(() => {
      void requestAppUpdateStartupCheck({ requireReadyUi: true });
    }, APP_UPDATE_KEEPWARM_INTERVAL_MS);
  }

  function cancelAppUpdateKeepwarm() {
    if (appUpdateKeepwarmInterval === null) return;
    clearInterval(appUpdateKeepwarmInterval);
    appUpdateKeepwarmInterval = null;
  }

  function countUse() {
    void sendUsageCount().catch(() => {});
  }

  onMount(() => {
    let cancelled = false;

    async function startup() {
      try {
        sidebarCollapsed = localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === "true";
      } catch {
        /* ignore */
      }

      if (isVisualVerificationMode()) {
        activeView.set(normalizePrimaryView(getVisualVerificationView()));
        activeToolId.set(getVisualVerificationToolId());
      }

      await loadUiScale();
      const savedLang = await getLanguage();
      if (cancelled) return;
      applyLanguagePreference(savedLang);
      const savedTheme = await getTheme();
      if (cancelled) return;
      theme.set(savedTheme);
      const diagnosticsEnabled = await getModulePerformanceDiagnosticsEnabled().catch(() => false);
      if (cancelled) return;
      setModulePerformanceDiagnosticsEnabledState(diagnosticsEnabled === true);

      const loadedTools = await loadTools();
      if (cancelled) return;
      if (isVisualVerificationMode()) {
        activeView.set(normalizePrimaryView(getVisualVerificationView()));
        activeToolId.set(getVisualVerificationToolId());
      }
      const initialized = await isInitialized();
      const [managed, handled] = await Promise.all([
        getManagedTools(),
        getHandledNewToolIds(),
      ]);
      if (cancelled) return;
      managedToolIds.set(managed);
      handledNewToolIds = normalizeToolIds(handled);
      appInitialized.set(initialized);
      if (initialized) {
        scheduleSkillInventoryPrewarm();
        startAppUpdateKeepwarm();
        if (document.hasFocus()) countUse();
      }
      void loadAppUpdateState()
        .then((state) => {
          if (cancelled) return;
          appUpdateStateLoaded = true;
          if (!state.canCheck) return;
          cancelAppUpdateStartupCheck();
          appUpdateStartupTimer = setTimeout(() => {
            appUpdateStartupTimer = null;
            if (!cancelled) void requestAppUpdateStartupCheck({ requireReadyUi: true });
          }, APP_UPDATE_STARTUP_DELAY_MS);
        })
        .catch(() => {});

      if (!initialized) {
        const detected = $detectedTools;
        const selections = /** @type {Record<string,boolean>} */ ({});
        detected.forEach((/** @type {any} */ t) => { selections[t.id] = true; });
        onboardingSelections = selections;
        try {
          const path = await getDamagedConfigCopy();
          configNotice = path ? $t("onboarding.damaged_config", { path }) : "";
        } catch (err) {
          configNotice = $t("onboarding.unreadable_config", { err });
        }
        if (cancelled) return;
        showOnboarding = true;
      } else {
        showNewToolPromptForCandidates(loadedTools || $detectedTools);
      }
    }

    async function handleWindowFocus() {
      windowActive = true;
      if (takeOpenedElsewhere()) refreshCurrentModule();
      if (!$appInitialized || showOnboarding || showNewToolsPrompt) return;
      void requestAppUpdateStartupCheck({ requireReadyUi: true });
      countUse();
      const now = Date.now();
      if (now - lastFocusDiscoveryAt < FOCUS_DISCOVERY_COOLDOWN_MS) return;
      lastFocusDiscoveryAt = now;
      try {
        const loadedTools = await loadTools();
        if (!cancelled) {
          showNewToolPromptForCandidates(loadedTools || $detectedTools);
          if ($appInitialized && !showOnboarding && !showNewToolsPrompt
            && currentView === "skills" && !globalRefreshing) {
            await skillsModuleRef?.refreshIfStale();
          }
        }
      } catch {
        /* keep focus refresh best-effort */
      }
    }

    /** An agent often runs the command line while this window stays in front, so focus alone is not enough. */
    async function noticeOutsideChange() {
      if (!windowActive || !$appInitialized || $hasUnsavedChanges || showNewToolsPrompt) return;
      const change = await lastOutsideChange().catch(() => null);
      if (cancelled || typeof change !== "string") return;
      const first = seenOutsideChange === null;
      if (change === seenOutsideChange) return;
      seenOutsideChange = change;
      if (first) return;
      invalidateSkillInventory();
      const managed = await getManagedTools().catch(() => null);
      if (cancelled) return;
      if (managed) managedToolIds.set(managed);
      await loadTools();
      if (!cancelled) refreshCurrentModule();
    }

    function handleWindowBlur() {
      windowActive = false;
    }

    startup();
    windowActive = document.hasFocus();
    void noticeOutsideChange();
    const outsideTimer = setInterval(() => void noticeOutsideChange(), OUTSIDE_CHANGE_INTERVAL_MS);
    window.addEventListener("focus", handleWindowFocus);
    window.addEventListener("blur", handleWindowBlur);
    return () => {
      cancelled = true;
      cancelSkillInventoryPrewarm();
      cancelAppUpdateStartupCheck();
      cancelAppUpdateKeepwarm();
      clearInterval(outsideTimer);
      window.removeEventListener("focus", handleWindowFocus);
      window.removeEventListener("blur", handleWindowBlur);
    };
  });

  let globalRefreshing = $state(false);
  let globalRefreshMsg = $state("");
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let globalMessageTimer;

  /** @param {string} message */
  function showMessage(message) {
    clearTimeout(globalMessageTimer);
    globalRefreshMsg = message;
    globalMessageTimer = setTimeout(() => (globalRefreshMsg = ""), 4000);
  }

  async function handleRefresh() {
    globalRefreshing = true;
    try {
      const loadedTools = await loadTools();
      if (currentView === "skills" && skillsModuleRef) {
        await skillsModuleRef.reload();
      }
      if ($appInitialized) {
        showNewToolPromptForCandidates(loadedTools || $detectedTools);
      }
    } finally {
      setTimeout(() => globalRefreshing = false, 400);
    }
  }

  /** @param {string[]} ids */
  function normalizeToolIds(ids) {
    return [...new Set((ids || []).map(String).filter(Boolean))].sort();
  }

  /** @param {string[]} toolIds */
  async function persistHandledNewToolIds(toolIds) {
    const next = normalizeToolIds([...handledNewToolIds, ...toolIds]);
    await setHandledNewToolIds(next);
    handledNewToolIds = next;
    return next;
  }

  /** @param {any[] | undefined | null} toolList */
  function newToolCandidates(toolList) {
    const managed = new Set($managedToolIds.map(String));
    const handled = new Set(handledNewToolIds.map(String));
    return (toolList || [])
      .filter((/** @type {any} */ tool) => tool?.detected)
      .filter((/** @type {any} */ tool) => !managed.has(String(tool.id)))
      .filter((/** @type {any} */ tool) => !handled.has(String(tool.id)));
  }

  /** @param {any[] | undefined | null} toolList */
  function showNewToolPromptForCandidates(toolList) {
    if (!$appInitialized || showOnboarding || showNewToolsPrompt) return;
    const candidates = newToolCandidates(toolList);
    if (!candidates.length) return;
    const selections = /** @type {Record<string,boolean>} */ ({});
    candidates.forEach((/** @type {any} */ tool) => { selections[tool.id] = true; });
    onboardingSelections = selections;
    newToolsDetected = candidates;
    showNewToolsPrompt = true;
  }

  async function completeOnboarding(/** @type {string[]} */ selected) {
    const handled = normalizeToolIds($detectedTools.map((/** @type {any} */ tool) => tool.id));
    await setManagedTools(selected);
    await setHandledNewToolIds(handled);
    handledNewToolIds = handled;
    managedToolIds.set(selected);
    appInitialized.set(true);
    invalidateSkillInventory();
    scheduleSkillInventoryPrewarm();
    startAppUpdateKeepwarm();
    countUse();
    showOnboarding = false;
    showNewToolsPrompt = false;
    await loadTools();
  }

  async function confirmOnboarding() {
    const selected = Object.entries(onboardingSelections).filter(([_, v]) => v).map(([k]) => k);
    await completeOnboarding(selected);
  }

  async function skipOnboarding() {
    await completeOnboarding([]);
  }

  function selectAllOnboardingTools() {
    onboardingSelections = Object.fromEntries(
      $detectedTools.map((/** @type {any} */ tool) => [tool.id, true])
    );
  }

  function clearOnboardingTools() {
    onboardingSelections = Object.fromEntries(
      $detectedTools.map((/** @type {any} */ tool) => [tool.id, false])
    );
  }

  async function confirmNewTools() {
    const current = $managedToolIds;
    const newSelected = Object.entries(onboardingSelections).filter(([_, v]) => v).map(([k]) => k);
    const promptToolIds = newToolsDetected.map((/** @type {any} */ tool) => tool.id);
    const merged = [...new Set([...current, ...newSelected])];
    await setManagedTools(merged, current);
    await persistHandledNewToolIds(promptToolIds);
    managedToolIds.set(merged);
    invalidateSkillInventory();
    scheduleSkillInventoryPrewarm();
    showNewToolsPrompt = false;
    newToolsDetected = [];
    await loadTools();
  }
  async function dismissNewTools() {
    const promptToolIds = newToolsDetected.map((/** @type {any} */ tool) => tool.id);
    await persistHandledNewToolIds(promptToolIds);
    showNewToolsPrompt = false;
    newToolsDetected = [];
  }

  function onboardingConfigPath(/** @type {any} */ tool) {
    return tool.primary_config_dir || tool.config_dir || "";
  }

  let onboardingSelectedTools = $derived(
    $detectedTools.filter((/** @type {any} */ tool) => onboardingSelections[tool.id])
  );

  function toggleSidebarCollapsed() {
    sidebarCollapsed = !sidebarCollapsed;
    try {
      localStorage.setItem(SIDEBAR_COLLAPSED_KEY, sidebarCollapsed ? "true" : "false");
    } catch {
      /* ignore */
    }
  }

  let currentView = $derived($activeView);
  let lastSearchView = $state("");
  $effect.pre(() => { if (currentView === "discover") discoverOpened = true; });
  // The keyboard reaches the sidebar behind an open window. That window goes, together with its page.
  $effect(() => {
    if (currentView !== "discover" && untrack(() => discoverModuleRef)?.hasWindow()) discoverOpened = false;
  });

  /** @param {KeyboardEvent} event */
  function isPlatformFindShortcut(event) {
    const key = String(event.key || "").toLowerCase();
    const platformModifier = event.metaKey || event.ctrlKey;
    return platformModifier && !event.altKey && key === "f";
  }

  function currentModuleRef() {
    if (skillDialogOpen) return skillDialogRef;
    switch (currentView) {
      case "dashboard":
        return dashboardRef;
      case "agents":
        return agentsModuleRef;
      case "rules":
        return rulesModuleRef;
      case "skills":
        return skillsModuleRef;
      case "mcp":
        return mcpModuleRef;
      case "discover":
        return discoverModuleRef;
      default:
        return null;
    }
  }

  function refreshCurrentModule() {
    if (!$hasUnsavedChanges) currentModuleRef()?.refreshModule?.();
  }

  /** @param {string} view */
  async function openView(view) {
    if (view !== currentView && (await confirmDiscard())) activeView.set(view);
  }

  /** @param {NonNullable<ReturnType<typeof shortcutAction>>} action */
  function runShortcut(action) {
    if (action.type === "scale") {
      const change = action.value === "reset" ? changeUiScale("standard") : stepUiScale(action.value === "larger" ? 1 : -1);
      void change.catch(() => {});
      return;
    }
    // An open dialog owns the page behind it.
    if (document.querySelector('[aria-modal="true"], .overlay')) return;
    if (action.type === "refresh") refreshCurrentModule();
    else void openView(action.value);
  }

  /** @param {KeyboardEvent} event */
  function handleAppKeydown(event) {
    const action = shortcutAction(event);
    if (action) {
      event.preventDefault();
      if (!event.repeat || action.type === "scale") runShortcut(action);
      return;
    }
    if (!isPlatformFindShortcut(event)) return;
    const searchTarget = currentModuleRef();
    if (!searchTarget || typeof searchTarget.focusModuleSearch !== "function") return;
    event.preventDefault();
    event.stopPropagation();
    searchTarget.focusModuleSearch();
  }

  $effect(() => {
    const normalizedView = normalizePrimaryView(currentView);
    if (normalizedView !== currentView) {
      activeView.set(normalizedView);
      return;
    }
  });

  $effect(() => {
    if (!lastSearchView) {
      lastSearchView = currentView;
      return;
    }
    if (lastSearchView === currentView) return;
    lastSearchView = currentView;
    searchOpen = false;
    globalSearchQuery = "";
  });

</script>

<svelte:window onkeydown={handleAppKeydown} />

<!-- First-run onboarding setup -->
{#if showOnboarding}
  <div class="modal-overlay onboarding-screen-overlay">
    <div
      class="onboarding-screen"
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-title"
      tabindex="0"
    >
      <div class="onboarding-drag-region" data-tauri-drag-region aria-hidden="true"></div>

      <main class="onboarding-screen-main">
        <div class="onboarding-hero-copy">
          <h1 id="onboarding-title">{$t("onboarding.title")}</h1>
          <p>{$t("onboarding.subtitle")}</p>
          {#if configNotice}
            <p class="onboarding-damaged" role="alert">{configNotice}</p>
          {/if}
        </div>

        <section class="onboarding-tool-panel" aria-label={$t("onboarding.tool_list_title")}>
          <div class="onboarding-panel-header">
            <span class="onboarding-selected-count">{$t("onboarding.selected_count", { count: onboardingSelectedTools.length })}</span>
            <div class="onboarding-panel-actions">
              <button type="button" class="onboarding-panel-action" onclick={selectAllOnboardingTools}>
                {$t("onboarding.select_all")}
              </button>
              <button type="button" class="onboarding-panel-action" onclick={clearOnboardingTools}>
                {$t("onboarding.clear_all")}
              </button>
            </div>
          </div>

          {#if $detectedTools.length === 0}
            <div class="onboarding-empty">{$t("onboarding.empty")}</div>
          {:else}
            <div class="item-list onboarding-list onboarding-list-full">
              {#each $detectedTools as tool}
                <button
                  type="button"
                  class="onboarding-item"
                  class:selected={onboardingSelections[tool.id]}
                  aria-pressed={onboardingSelections[tool.id] === true}
                  onclick={() => onboardingSelections[tool.id] = !onboardingSelections[tool.id]}
                >
                  <span class="onboarding-check" aria-hidden="true">
                    {#if onboardingSelections[tool.id]}
                      <Check size={12} strokeWidth={3} />
                    {/if}
                  </span>
                  <ToolIcon toolId={tool.id} size={16} />
                  <span class="onboarding-name">{tool.name}</span>
                  <span class="onboarding-path">{onboardingConfigPath(tool)}</span>
                </button>
              {/each}
            </div>
          {/if}
        </section>
      </main>

      <div class="onboarding-footer">
        <span>{$t("onboarding.skip_desc")}</span>
        <div class="onboarding-actions">
          <button type="button" class="btn btn-secondary" onclick={skipOnboarding}>{$t("onboarding.skip")}</button>
          <button type="button" class="btn btn-primary" onclick={confirmOnboarding}><Check size={14} /> {$t("onboarding.confirm")}</button>
        </div>
      </div>
    </div>
  </div>
{/if}

<!-- New tools detected prompt -->
{#if showNewToolsPrompt}
  <div class="modal-overlay" data-tauri-drag-region>
    <div
      class="onboarding-modal compact"
      role="dialog"
      aria-modal="true"
      tabindex="0"
      onmousedown={(e) => e.stopPropagation()}
    >
      <h3><Telescope size={14}/> {$t("onboarding.new_tool_title")}</h3>
      <p class="onboarding-desc">{$t("onboarding.new_tool_desc")}</p>
      <div class="item-list onboarding-list">
        {#each newToolsDetected as tool}
          <button
            class="onboarding-item"
            class:selected={onboardingSelections[tool.id]}
            onclick={() => onboardingSelections[tool.id] = !onboardingSelections[tool.id]}
          >
            <ToolIcon toolId={tool.id} size={16} />
            <span class="onboarding-name">{tool.name}</span>
            <span class="onboarding-path">{onboardingConfigPath(tool)}</span>
            {#if onboardingSelections[tool.id]}
              <Check size={14} />
            {/if}
          </button>
        {/each}
      </div>
      <div class="onboarding-actions">
        <button type="button" class="btn btn-primary" onclick={confirmNewTools}><Check size={14} /> {$t("onboarding.new_tool_confirm")}</button>
        <button type="button" class="btn btn-secondary" onclick={dismissNewTools}>{$t("onboarding.new_tool_skip")}</button>
      </div>
    </div>
  </div>
{/if}

<div
  class="app"
  class:sidebar-collapsed={sidebarCollapsed}
  class:window-inactive={!windowActive}
  aria-hidden={showOnboarding ? "true" : undefined}
  inert={showOnboarding ? true : undefined}
  style={`--current-sidebar-width: ${sidebarCollapsed ? 0 : sidebarWidth}px;`}
>
  <div class="app-window-chrome" data-tauri-drag-region>
    <button
      type="button"
      class="app-sidebar-toggle refresh-btn"
      aria-label={sidebarCollapsed ? $t("global.a11y.expand_sidebar") : $t("global.a11y.collapse_sidebar")}
      onclick={toggleSidebarCollapsed}
    >
      <PanelLeft size={16} strokeWidth={1.8} />
    </button>
  </div>
  <Sidebar bind:collapsed={sidebarCollapsed} bind:sidebarWidth />
  <main
    class="main"
    class:sidebar-collapsed={sidebarCollapsed}
    class:content-scrolled={contentScrolled}
    onscrollcapture={trackContentScroll}
  >

    <div class="content">
      {#if currentView === "dashboard"}
        <Dashboard bind:this={dashboardRef} />

      <!-- Agents View -->
      {:else if currentView === "agents"}
        <AgentsModule bind:this={agentsModuleRef} />

      <!-- Rules View -->
      {:else if currentView === "rules"}
        <RulesModule
          bind:this={rulesModuleRef}
          bind:searchOpen
          bind:globalSearchQuery
          refreshing={globalRefreshing}
          onRefresh={handleRefresh}
        />

      <!-- Skills View -->
      {:else if currentView === "skills"}
        <SkillsModule
          bind:this={skillsModuleRef}
          bind:globalSearchQuery={globalSearchQuery}
          bind:searchOpen={searchOpen}
          refreshing={globalRefreshing}
          onRefresh={handleRefresh}
        />

      <!-- MCP View -->
      {:else if currentView === "mcp"}
        <McpPanel
          bind:this={mcpModuleRef}
          bind:searchOpen
          bind:globalSearchQuery
        />

      <!-- ==================== Debug / Design Preview ==================== -->
      {:else if currentView === "debug"}
        <DesignPreview />

      <!-- ==================== Settings View ==================== -->
      {:else if currentView === "settings"}
        <SettingsModule />
      {/if}

      <!-- Discover stays once it was opened, so leaving for another page does not lose the place. -->
      {#if discoverOpened}
        <DiscoverModule bind:this={discoverModuleRef} shown={currentView === "discover"} />
      {/if}
    </div>
  </main>
</div>

{#if globalRefreshMsg}
  <div class="app-transient-toast" role="status" aria-live="polite">{globalRefreshMsg}</div>
{/if}

<!-- Settings shows the same progress in place. -->
<UpdatePrompt visible={!showOnboarding && !showNewToolsPrompt && currentView !== "settings"} />
<SkillDialog
  bind:this={skillDialogRef} bind:open={skillDialogOpen} onMissing={showMessage}
  onClosed={(changed) => { if (changed) refreshCurrentModule(); }}
/>
<ConfirmDialog bind:this={confirmDialog} />
<AppContextMenu />

<style>
  .app {
    display: flex; height: 100vh; overflow: hidden; background: var(--bg-app);
    --window-toolbar-height: var(--view-header-band-min-height);
    --window-top-row-baseline: calc(var(--window-toolbar-height) / 2);
    --window-sidebar-toggle-left: clamp(92px, calc(var(--current-sidebar-width, 200px) - 44px), 316px);
    --window-sidebar-toggle-size: var(--toolbar-pill-size);
    --window-chrome-top: calc(var(--window-top-row-baseline) - (var(--window-sidebar-toggle-size) / 2));
    --collapsed-header-safe-left: clamp(148px, calc(104px + 3vw), 168px);
    --collapsed-content-inset-x: clamp(20px, calc(168px - 9vw), 40px);
  }
  .app-window-chrome {
    position: fixed;
    top: var(--window-chrome-top);
    left: 0;
    right: 0;
    z-index: 40;
    height: var(--window-sidebar-toggle-size);
    pointer-events: none;
    -webkit-app-region: drag;
  }
  .app-sidebar-toggle.refresh-btn {
    position: absolute;
    top: 0;
    left: var(--window-sidebar-toggle-left);
    width: var(--window-sidebar-toggle-size);
    height: var(--window-sidebar-toggle-size);
    padding: 0;
    pointer-events: auto;
    -webkit-app-region: no-drag;
  }
  .main {
    flex: 1; display: flex; flex-direction: column; overflow: hidden;
    background: var(--bg-main);
    margin: 0;
  }
  .main.content-scrolled :global(.view-fixed-header) {
    border-bottom-color: var(--border-color);
  }
  /* The fade below the pinned selector already marks the scroll edge. */
  .main.content-scrolled :global(.view-fixed-header:has(+ .view-pinned-toolbar)) {
    border-bottom-color: transparent;
  }
  .content { flex: 1; display: flex; flex-direction: column; overflow: hidden; }

  :global(.main .view-fixed-header),
  :global(.main .view-scroll-content),
  :global(.main .view-pinned-toolbar) {
    transition: padding-left 0.42s cubic-bezier(0.22, 1, 0.36, 1), padding-right 0.42s cubic-bezier(0.22, 1, 0.36, 1), border-color 0.15s ease;
  }

  :global(.main.sidebar-collapsed .view-fixed-header) {
    padding-left: var(--collapsed-header-safe-left);
  }

  :global(.main.sidebar-collapsed .view-scroll-content),
  :global(.main.sidebar-collapsed .view-pinned-toolbar) {
    padding-left: var(--collapsed-content-inset-x);
    padding-right: var(--collapsed-content-inset-x);
  }

  @media (prefers-reduced-motion: reduce) {
    :global(.main .view-fixed-header),
    :global(.main .view-scroll-content),
    :global(.main .view-pinned-toolbar) {
      transition: none;
    }
  }

  /* Batch delete / skill delete / refresh-adjacent messages — not next to header icons */
  .app-transient-toast {
    position: fixed;
    bottom: 28px;
    left: 50%;
    transform: translateX(-50%);
    max-width: min(420px, calc(100vw - 48px));
    padding: 10px 16px;
    font-size: 12px;
    font-weight: 500;
    color: var(--color-text-main);
    background: var(--bg-menu);
    border-radius: 999px;
    box-shadow: var(--shadow-popover);
    z-index: 12000;
    pointer-events: none;
    text-align: center;
  }

  /* Shared layout — defined in app.css (view-panel, view-fixed-header, view-scroll-content, view-header) */

  /* Modal / Onboarding */
  .modal-overlay {
    position: fixed;
    inset: 0;
    background: var(--overlay-bg);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
  }

  .onboarding-screen-overlay {
    align-items: stretch;
    justify-content: stretch;
    background: var(--bg-main);
  }

  .onboarding-screen {
    position: relative;
    width: 100%;
    height: 100vh;
    min-height: 560px;
    display: grid;
    grid-template-rows: minmax(0, 1fr) 88px;
    background: var(--bg-main);
    color: var(--color-text-main);
  }

  .onboarding-drag-region {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 64px;
    z-index: 2;
    -webkit-app-region: drag;
  }

  .onboarding-screen-main {
    width: min(1240px, calc(100vw - 160px));
    min-height: 0;
    margin: 0 auto;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: 28px;
    padding: 72px 0 28px;
  }

  .onboarding-hero-copy h1 {
    margin: 0;
    font-size: clamp(30px, 3.2vw, 48px);
    line-height: 1.08;
    font-weight: 600;
    letter-spacing: 0;
    color: var(--color-text-main);
  }

  .onboarding-hero-copy p {
    max-width: 720px;
    margin: 16px 0 0;
    font-size: 15px;
    line-height: 1.52;
    color: var(--color-text-muted);
  }

  .onboarding-hero-copy .onboarding-damaged {
    color: var(--color-warning);
    overflow-wrap: anywhere;
  }

  .onboarding-tool-panel {
    min-height: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    overflow: hidden;
    background: var(--bg-group);
    border-radius: 12px;
  }

  .onboarding-panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 12px 8px 16px;
  }

  .onboarding-selected-count {
    color: var(--color-text-muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .onboarding-panel-actions {
    display: flex;
    gap: 8px;
    flex-shrink: 0;
  }

  .onboarding-panel-action {
    min-height: 30px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: var(--bg-subtle);
    color: var(--color-text-muted);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
    transition: background 0.16s ease, border-color 0.16s ease, color 0.16s ease;
  }

  .onboarding-panel-action:hover {
    background: var(--bg-hover);
    color: var(--color-text-main);
  }

  .onboarding-panel-action:focus-visible,
  .onboarding-item:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .onboarding-list {
    margin-bottom: 20px;
  }

  .onboarding-list-full {
    min-height: 0;
    overflow-y: auto;
    margin: 0;
    padding: 0 0 4px;
  }

  .onboarding-item {
    display: grid;
    grid-template-columns: 18px 18px minmax(160px, 1fr) minmax(180px, 34%);
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 0 16px;
    background: transparent;
    border: none;
    cursor: pointer;
    transition: background 0.16s ease;
    font-family: inherit;
    font-size: inherit;
    text-align: left;
    color: var(--color-text-main);
  }

  .onboarding-modal .onboarding-item {
    grid-template-columns: 18px minmax(100px, 1fr) minmax(120px, auto) 16px;
    min-height: 44px;
    padding: 0 12px;
  }

  .onboarding-item:hover {
    background: var(--bg-hover);
  }

  .onboarding-check {
    width: 18px;
    height: 18px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--border-active);
    border-radius: 4px;
    color: var(--accent-contrast);
    background: var(--bg-card);
  }

  .onboarding-item.selected .onboarding-check {
    background: var(--accent);
    border-color: var(--accent);
  }

  .onboarding-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    font-weight: 500;
    color: var(--color-text-main);
  }

  .onboarding-path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 11px;
    color: var(--color-text-muted);
    opacity: 0.78;
    font-family: var(--font-mono);
  }

  .onboarding-empty {
    margin: 12px 22px 20px;
    padding: 22px;
    border: 1px dashed var(--border-color);
    border-radius: 12px;
    font-size: 12px;
    color: var(--color-text-muted);
    text-align: center;
  }

  .onboarding-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    padding: 0 80px;
    border-top: 1px solid var(--border-color);
  }

  .onboarding-footer span {
    display: block;
    font-size: 12px;
    color: var(--color-text-muted);
  }

  .onboarding-actions {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
    flex-shrink: 0;
  }

  .onboarding-modal {
    background: var(--bg-modal);
    border-radius: var(--radius-window);
    padding: 32px;
    max-width: 520px;
    width: 90%;
    box-shadow: var(--shadow-modal);
  }

  .onboarding-modal.compact {
    max-width: 440px;
    padding: 24px;
  }

  .onboarding-modal h3 {
    font-size: 15px;
    color: var(--color-text-main);
    margin: 0 0 8px;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .onboarding-desc {
    font-size: 12px;
    color: var(--color-text-muted);
    margin-bottom: 16px;
  }

  @media (max-width: 980px) {
    .onboarding-screen-main {
      width: calc(100vw - 56px);
      padding-top: 34px;
    }

    .onboarding-footer {
      padding-left: 28px;
      padding-right: 28px;
    }

    .onboarding-item {
      grid-template-columns: 18px 18px minmax(120px, 1fr) minmax(120px, 32%);
    }
  }

  /* 页头 .header-actions 间距见 app.css --header-actions-gap（勿在此用 gap:10 覆盖） */
  /* Refresh btn & spin — defined in app.css */
  :global(.lucide) { display: block; flex-shrink: 0; }
  @keyframes spin { 100% { transform: rotate(360deg); } }
  /* Overlay */

</style>
