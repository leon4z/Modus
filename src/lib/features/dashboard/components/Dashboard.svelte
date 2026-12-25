<script>
  import ModulePerformanceBar from "$lib/shared/diagnostics/ModulePerformanceBar.svelte";
  import { RefreshCw } from "lucide-svelte";
  import { onDestroy, onMount } from "svelte";
  import { getDashboard } from "$lib/features/dashboard/api/dashboard.js";
  import AgentCards from "./AgentCards.svelte";
  import AgentTable from "./AgentTable.svelte";
  import AttentionList from "./AttentionList.svelte";
  import { collectProblems, ignoreProblem, ignoredProblems } from "../domain/attention.js";
  import { problemsByAgent } from "../domain/agentCounts.js";
  import { homeSnapshot, keepHomeSnapshot } from "../stores/homeSnapshot.js";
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
  import { activeSettingsTab, focusedSettingsToolId, homeView } from "$lib/features/settings/index.js";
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

  /** Long enough for the usual scan, so problems rarely push the agents down after they appear. */
  const PROBLEMS_WAIT_MS = 400;

  let managedKey = $derived($managedToolIds.join("|"));
  let lastManagedKey = $managedToolIds.join("|");
  const last = homeSnapshot(lastManagedKey);
  /** @type {any} */
  let data = $state.raw(last?.data || null);
  let loading = $state(!last);
  let isRefreshing = $state(false);
  let visibleTools = $derived(sortToolsByDisplayName((data?.tools || []).filter((/** @type {any} */ t) => t.detected)));

  let skills = $state.raw(/** @type {any[]} */ (last?.skills || []));
  let ruleTargets = $state.raw(/** @type {any[]} */ (last?.ruleTargets || []));
  let ignored = $state(ignoredProblems());
  let allProblems = $derived(collectProblems({ tools: data?.tools || [], skills, ruleTargets }));
  let problems = $derived(allProblems.filter((problem) => !ignored.includes(problem.key)));
  let agentProblems = $derived(problemsByAgent(problems));
  let request = 0;

  // A failed scan reports nothing rather than guessing.
  /** @param {boolean} force */
  async function loadProblems(force) {
    const [inventory, rules] = await Promise.all([
      getSkillInventory({ force, ttl: 0 }).catch(() => null),
      getManagedRulesState().catch(() => null),
    ]);
    return { skills: inventory?.skills || [], ruleTargets: rules?.targets || [] };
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
    const current = ++request;
    const key = managedKey;
    const scan = loadProblems(options.reason === "manual-refresh").then((found) => {
      if (current !== request) return;
      ({ skills, ruleTargets } = found);
      if (data) keepHomeSnapshot({ managedKey: key, data, skills, ruleTargets });
    });
    try {
      const res = await trackModulePerformanceRequest(run, "dashboard", () => getDashboard());
      if (loading) await Promise.race([scan, new Promise((resolve) => setTimeout(resolve, PROBLEMS_WAIT_MS))]);
      if (current !== request) {
        finishAndRecordModulePerformanceRun(run, "partial");
        return;
      }
      data = res;
      keepHomeSnapshot({ managedKey: key, data, skills, ruleTargets });
      setModulePerformanceCounters(run, dashboardCounters(res));
      markModulePerformance(run, "dashboard-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      markModulePerformance(run, "dashboard-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "success");
    } catch (e) {
      console.error("Dashboard error:", e);
      markModulePerformance(run, "dashboard-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "failed");
    } finally {
      if (current === request) loading = false;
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

  onMount(() => {
    void loadDashboard();
  });

  // A slow answer must not replace what a later visit has kept.
  onDestroy(() => { request += 1; });

  $effect(() => {
    if (managedKey === lastManagedKey) return;
    lastManagedKey = managedKey;
    void loadDashboard({ reason: "managed-tools-change" });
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
        <h3 class="agents-title">{$t("sidebar.agents")} <span>{visibleTools.length}</span></h3>
        {#if visibleTools.length}
          {@const AgentList = $homeView === "table" ? AgentTable : AgentCards}
          <AgentList tools={visibleTools} problems={agentProblems} hasPage={hasAgentPage} onOpen={goToView} />
        {:else}
          <div class="no-tools-tip">{$t("dashboard.no_tools")}</div>
        {/if}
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

  .agents-title { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  .agents-title span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .no-tools-tip { text-align: center; padding: 60px 24px; font-size: 13px; color: var(--color-text-muted); opacity: 0.7; }

  .loading { text-align: center; padding: 60px; color: var(--color-text-muted); opacity: 0.6; font-size: 13px; animation: appear 0.2s 0.3s both; }
  /* Loading usually takes less time than it takes to read the word. */
  @keyframes appear { from { opacity: 0; } }

  :global(.spin) { animation: spin 0.8s linear infinite; }
  @keyframes spin { 100% { transform: rotate(360deg); } }
</style>
