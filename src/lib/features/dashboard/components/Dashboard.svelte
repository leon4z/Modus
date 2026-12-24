<script>
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import ModulePerformanceBar from "$lib/shared/diagnostics/ModulePerformanceBar.svelte";
  import { ChevronRight, RefreshCw } from "lucide-svelte";
  import { onMount } from "svelte";
  import { getDashboard } from "$lib/features/dashboard/api/dashboard.js";
  import AttentionList from "./AttentionList.svelte";
  import { collectProblems, ignoreProblem, ignoredProblems } from "../domain/attention.js";
  import { hasAgentPage } from "$lib/features/agents/index.js";
  import { getManagedRulesState } from "$lib/features/rules/index.js";
  import { getSkillInventory, requestedSkill } from "$lib/features/skills/index.js";
  import {
    activeView,
    activeToolId,
    pendingSubTab,
    managedToolIds,
    loadTools,
    sortToolsByDisplayName,
  } from "$lib/features/tools/index.js";
  import { activeSettingsTab, focusedSettingsToolId } from "$lib/features/settings/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import {
    beginModulePerformanceRun,
    finishAndRecordModulePerformanceRun,
    markModulePerformance,
    MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE,
    MODULE_PERFORMANCE_ROLE_INTERACTIVE,
    MODULE_PERFORMANCE_ROLE_VISIBLE,
    setModulePerformanceCounters,
    trackModulePerformanceRequest,
    updateModulePerformanceSummary,
  } from "$lib/shared/diagnostics/modulePerformance.js";

  /** @type {any} */
  let data = $state(null);
  let loading = $state(true);
  let isRefreshing = $state(false);
  let dashboardLoaded = $state(false);
  let lastManagedKey = $state("");
  let managedKey = $derived($managedToolIds.join("|"));
  let visibleTools = $derived(sortToolsByDisplayName((data?.tools || []).filter((/** @type {any} */ t) => t.detected)));

  let skills = $state(/** @type {any[]} */ ([]));
  let ruleTargets = $state(/** @type {any[]} */ ([]));
  let ignored = $state(ignoredProblems());
  let allProblems = $derived(collectProblems({ tools: data?.tools || [], skills, ruleTargets }));
  let problems = $derived(allProblems.filter((problem) => !ignored.includes(problem.key)));
  let problemRequest = 0;

  // The cards do not wait for these scans. A failed scan reports nothing rather than guessing.
  /** @param {boolean} force */
  async function loadProblems(force) {
    const request = ++problemRequest;
    const [inventory, rules] = await Promise.all([
      getSkillInventory({ force }).catch(() => null),
      getManagedRulesState().catch(() => null),
    ]);
    if (request !== problemRequest) return;
    skills = inventory?.skills || [];
    ruleTargets = rules?.targets || [];
  }

  /** @param {string} reason */
  function startDashboardRun(reason) {
    const run = beginModulePerformanceRun({
      module: "dashboard",
      reason,
      counters: dashboardCounters(data),
    });
    markModulePerformance(run, "dashboard-visible", { role: MODULE_PERFORMANCE_ROLE_VISIBLE });
    updateModulePerformanceSummary(run);
    return run;
  }

  /** @param {any} value */
  function dashboardCounters(value) {
    return {
      tools: value?.detected_count || 0,
      skills: value?.total_skills || 0,
      rules: value?.total_rules || 0,
    };
  }

  /** @param {{ reason?: string }} [options] */
  async function loadDashboard(options = {}) {
    const run = startDashboardRun(options.reason || "entry");
    void loadProblems(options.reason !== "entry");
    try {
      const res = await trackModulePerformanceRequest(run, "dashboard", () => getDashboard());
      data = res;
      setModulePerformanceCounters(run, dashboardCounters(res));
      markModulePerformance(run, "dashboard-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      markModulePerformance(run, "dashboard-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "success");
    } catch (e) {
      console.error("Dashboard error:", e);
      markModulePerformance(run, "dashboard-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "failed");
    } finally {
      loading = false;
      dashboardLoaded = true;
    }
  }

  export function refreshModule() {
    if (!isRefreshing) void handleRefresh();
  }

  async function handleRefresh() {
    isRefreshing = true;
    try {
      await loadDashboard({ reason: "manual-refresh" });
    } finally {
      setTimeout(() => isRefreshing = false, 400);
    }
  }

  onMount(async () => {
    await loadDashboard({ reason: "entry" });
  });

  $effect(() => {
    if (!dashboardLoaded) return;
    if (managedKey === lastManagedKey) return;
    lastManagedKey = managedKey;
    loadDashboard({ reason: "managed-tools-change" }).catch(() => {});
  });

  /** @param {string} view @param {string | null | undefined} toolId */
  function goToView(view, toolId) {
    if (toolId) {
      activeToolId.set(toolId);
      pendingSubTab.set("tool");
    } else {
      pendingSubTab.set("default");
    }
    activeView.set(view);
  }

  /** @param {string} toolId */
  function toolName(toolId) {
    return data?.tools.find((/** @type {any} */ tool) => tool.tool_id === toolId)?.tool_name || toolId;
  }

  /** @param {any} problem */
  function openProblem(problem) {
    const [toolId] = problem.toolIds;
    if (problem.kind === "rules") goToView("rules", null);
    else if (problem.kind === "unreadable_file") goToView(problem.view, toolId);
    else if (problem.kind.startsWith("config_")) void goToToolSettings(toolId);
    else {
      const compare = problem.kind === "different_copies";
      requestedSkill.set({ path: problem.path, name: problem.skill, tab: "install", action: compare ? "compare" : "" });
      goToView("skills", null);
    }
  }

  /** @param {any} problem */
  function ignore(problem) {
    ignored = ignoreProblem(problem.key, allProblems);
  }

  /** @param {string} toolId */
  async function goToToolSettings(toolId) {
    activeToolId.set(toolId);
    activeSettingsTab.set("tools");
    focusedSettingsToolId.set(toolId);
    activeView.set("settings");
    await loadTools().catch(() => {});
  }

</script>

<div class="view-panel dashboard">
  <div class="view-fixed-header dashboard-fixed-header">
    <div class="view-header dashboard-header" data-tauri-drag-region>
      <h2 data-tauri-drag-region>{$t("sidebar.dashboard")}</h2>
      <div class="header-actions">
        <button
          type="button"
          class="refresh-btn"
          disabled={isRefreshing}
          onclick={handleRefresh}
          aria-label={$t("global.action.refresh")}
        >
          <RefreshCw size={14} strokeWidth={1.8} class={isRefreshing ? "spin" : ""} />
        </button>
      </div>
    </div>
  </div>

  <div class="view-scroll-content dashboard-scroll">
    <div class="management-content-shell">
      <ModulePerformanceBar moduleId="dashboard" />
      {#if loading}
        <div class="loading">{$t('common.loading')}</div>
      {:else if data}
        <AttentionList {problems} {toolName} onOpen={openProblem} onIgnore={ignore} />
        <h3 class="cards-title">{$t("sidebar.agents")} <span>{$t("dashboard.summary", { tools: visibleTools.length })}</span></h3>
        <div class="bento-grid">
          {#each visibleTools as tool}
            <div class="bento-card">
              <div class="card-header">
                {#if hasAgentPage(tool.tool_id)}
                  <button type="button" class="tool-brand openable" onclick={() => goToView("agents", tool.tool_id)}>
                    <span class="tool-icon"><ToolIcon toolId={tool.tool_id} size={32} /></span>
                    <span class="tool-name">{tool.tool_name}</span>
                    <ChevronRight size={14} strokeWidth={1.8} />
                  </button>
                {:else}
                  <div class="tool-brand">
                    <span class="tool-icon"><ToolIcon toolId={tool.tool_id} size={32} /></span>
                    <span class="tool-name">{tool.tool_name}</span>
                  </div>
                {/if}
              </div>

              <div class="metrics-grid">
                <button class="metric" disabled={tool.rule_count === 0} onclick={() => goToView("rules", tool.tool_id)}>
                  <div class="metric-val">{tool.rule_count}</div>
                  <div class="metric-lbl">{$t('dashboard.metrics.rules')}</div>
                </button>

                <button class="metric" disabled={tool.skill_count === 0} onclick={() => goToView("skills", tool.tool_id)}>
                  <div class="metric-val">{tool.skill_count}</div>
                  <div class="metric-lbl">{$t('dashboard.metrics.skills')}</div>
                </button>

                <button class="metric" disabled={tool.mcp_count === 0} onclick={() => goToView("mcp", tool.tool_id)}>
                  <div class="metric-val">{tool.mcp_count}</div>
                  <div class="metric-lbl">{$t('dashboard.metrics.mcp')}</div>
                </button>

                <button class="metric" disabled={tool.config_count === 0} onclick={() => goToView("config", tool.tool_id)}>
                  <div class="metric-val">{tool.config_count}</div>
                  <div class="metric-lbl">{$t('dashboard.metrics.configs')}</div>
                </button>
              </div>
            </div>
          {/each}
          {#if visibleTools.length === 0}
            <div class="no-tools-tip">{$t('dashboard.no_tools')}</div>
          {/if}
        </div>
      {:else}
        <div class="loading">{$t('common.error_loading')}</div>
      {/if}
    </div>
  </div>
</div>

<style>
  /* Dashboard wrapper */
  .dashboard {
    height: 100%;
  }

  .cards-title { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  .cards-title span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }

  /* Bento Grid */
  .bento-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
    gap: 16px;
  }

  /* Bento Card */
  .bento-card {
    background: var(--bg-group);
    border-radius: var(--radius-panel);
    padding: 12px 12px 4px;
  }
  .no-tools-tip {
    grid-column: 1 / -1;
    text-align: center;
    padding: 60px 24px;
    font-size: 13px;
    color: var(--color-text-muted);
    opacity: 0.7;
  }

  /* Card Header */
  .card-header {
    display: flex; justify-content: space-between; align-items: center;
    margin-bottom: 10px;
  }
  .tool-brand {
    display: flex; align-items: center; gap: 12px;
  }
  .tool-brand.openable {
    flex: 1; margin: -4px; padding: 4px; border: 0; border-radius: 8px; background: transparent;
    color: var(--color-text-muted); font: inherit; text-align: left; cursor: pointer;
  }
  .tool-brand.openable:hover { background: var(--bg-hover); }
  .tool-brand.openable .tool-name { flex: 1; }
  .tool-icon {
    display: flex; align-items: center; justify-content: center;
    /* Removed background/border-radius to prevent double-box effect for icons */
  }
  .tool-name { font-size: 15px; font-weight: 600; color: var(--color-text-main); letter-spacing: -0.01em; }

  /* One row of counts, each opening its page */
  .metrics-grid {
    display: grid; grid-template-columns: repeat(4, 1fr); gap: 0;
    border-top: 1px solid var(--border-color);
    padding: 4px 0;
  }
  .metric {
    background: transparent;
    border-radius: 8px;
    padding: 8px 4px;
    text-align: center;
    border: none;
    color: var(--color-text-main);
    cursor: pointer;
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px;
    transition: background 0.15s ease;
  }
  .metric:disabled {
    opacity: 0.35;
    cursor: not-allowed;
    pointer-events: none;
  }

  .metric-val { font-size: 20px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .metric-lbl { font-size: 11px; color: var(--color-text-muted); }


  .metric:hover {
    background: var(--bg-hover);
  }
  .metric:active:not(:disabled) { background: var(--bg-active); }

  .loading { text-align: center; padding: 60px; color: var(--color-text-muted); opacity: 0.6; font-size: 13px; }

  :global(.spin) { animation: spin 0.8s linear infinite; }
  @keyframes spin { 100% { transform: rotate(360deg); } }
</style>
