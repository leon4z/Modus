<!-- Purpose: Encapsulate Skills view state and flows while preserving existing user-visible behavior. -->
<script>
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import { onDestroy, onMount, tick } from "svelte";
  import { RefreshCw, Search, X, Plus, ListFilter, Check } from "lucide-svelte";
  import "./skillStatusColors.css";
  import SkillIndicators from "./SkillIndicators.svelte";
  import ToolIconStack from "$lib/shared/components/ToolIconStack.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import ItemCard from "$lib/shared/components/ItemCard.svelte";
  import ModulePerformanceBar from "$lib/shared/diagnostics/ModulePerformanceBar.svelte";
  import ProtectedToolSelector from "$lib/shared/components/ProtectedToolSelector.svelte";
  import SkillViewer from "$lib/features/skills/components/SkillViewer.svelte";
  import { activeTool, chosenMembers, hasProjectionAction, activeToolId, limitedSkillClients, managedPlaces, managedTools, MemberPicker, pendingSubTab, shownMember } from "$lib/features/tools/index.js";
  import { listSkills } from "$lib/features/skills/api/skills.js";
  import SkillCreate from "./SkillCreate.svelte";
  import { compareByName, hasSharedSkillSource, mapInventoryToOverview, updateViewedSkill } from "$lib/features/skills/domain/skillOverview.js";
  import { allStatuses, entryMode, hasDuplicateSources, skillEntries, skillSummary, sharedEntries, normalizeSkillStatus } from "$lib/features/skills/domain/skillDomain.js";
  import {
    beginModulePerformanceRun,
    finishAndRecordModulePerformanceRun,
    finishModulePerformanceRun,
    markModulePerformance,
    MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE,
    MODULE_PERFORMANCE_ROLE_INTERACTIVE,
    MODULE_PERFORMANCE_ROLE_VISIBLE,
    setModulePerformanceCounters,
    trackModulePerformanceRequest,
    updateModulePerformanceSummary,
  } from "$lib/shared/diagnostics/modulePerformance.js";
  import {
    DEFAULT_SKILL_INVENTORY_TTL_MS,
    getCachedSkillInventory,
    getSkillInventory,
    invalidateSkillInventory,
  } from "$lib/features/skills/queries/skillInventoryQuery.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { getVisualVerificationState, isVisualVerificationMode } from "$lib/dev/visualVerification/fixtures.js";

  let {
    globalSearchQuery = $bindable(""),
    searchOpen = $bindable(false),
    refreshing = false,
    onRefresh = async () => {},
  } = $props();

  let currentTool = $derived($activeTool);
  let currentToolId = $derived($activeToolId);
  let currentPlaceId = $derived(currentTool ? shownMember(currentTool, $chosenMembers) : currentToolId || "");
  let currentPlace = $derived($managedPlaces.find((/** @type {any} */ place) => place.id === currentPlaceId));
  // Its own Skills first, because they win over those that all members share.
  let currentPlaces = $derived(currentTool?.members?.some((/** @type {any} */ member) => member.is_agent) || currentPlaceId === currentToolId
    ? [currentPlaceId] : [currentPlaceId, String(currentToolId)]);
  let managedIds = $derived($managedTools.map((/** @type {any} */ tool) => String(tool.id)));

  /** @type {any[]} */
  let skills = $state([]);
  /** @type {any[]} */
  let genericSkills = $state([]);
  /** @type {any[]} */
  let skillsOverview = $state([]);
  let skillsTab = $state("overview"); // "overview" | "common" | "tool"

  let filter = $state("");
  let popover = $state("");
  let creating = $state(false);
  let adding = $state(false);
  let addQuery = $state("");
  let visibleToolId = $state("");
  const lastSources = new Map();

  // Skill viewer
  /** @type {any} */
  let viewingSkill = $state(null);
  let skillViewerInitialTab = $state("content");
  let skillViewerInitialAction = $state("");

  let skillsLoadError = $state("");
  /** @type {string[]} */
  let skillsLoadErrorDetails = $state([]);
  /** @type {Record<string, any[]>} */
  let toolSkillsById = $state({});
  /** @type {Map<string, Promise<any[]>>} */
  const toolSkillsInflight = new Map();
  const STALE_BACKGROUND_REFRESH_DELAY_MS = 300;
  const SOURCE_WRITE_BACKGROUND_REFRESH_DELAY_MS = 750;
  let skillRefreshGeneration = 0;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let sourceWriteBackgroundRefreshTimer = null;

  let globalRefreshMsg = $state("");
  let skillListSearchInput = $state(/** @type {HTMLInputElement | undefined} */ (undefined));
  /** @type {any} */
  let skillViewerRef = $state(null);

  onMount(() => {
    void (async () => {
      await reloadSkillsPageData({ reason: "entry" });
      if (isVisualVerificationMode()) {
        const visualState = getVisualVerificationState();
        if (visualState === "skill-detail-unconnected-connect-action") {
          const localSkill = skillsOverview.find((/** @type {any} */ item) => item.name === "visual-review");
          if (localSkill) openSkillViewer(localSkill, "install");
        }
        if (visualState === "skill-detail-shared-link") {
          const sharedSkill = skillsOverview.find((/** @type {any} */ item) => item.name === "shared-design");
          if (sharedSkill) openSkillViewer(sharedSkill, "install");
        }
        if (visualState === "skill-detail-shared-picker") {
          const sharedSkill = skillsOverview.find((/** @type {any} */ item) => item.name === "shared-picker");
          if (sharedSkill) openSkillViewer(sharedSkill, "install");
        }
        if (visualState === "skill-detail-content-source-selector") {
          const independentSkill = skillsOverview.find((/** @type {any} */ item) => item.name === "tool-config");
          if (independentSkill) openSkillViewer(independentSkill, "content");
        }
        if (visualState === "skill-detail-one-file") {
          const oneFileSkill = skillsOverview.find((/** @type {any} */ item) => item.name === "tool-config");
          if (oneFileSkill) openSkillViewer(oneFileSkill, "content");
        }
        if (visualState === "skill-detail-directory") {
          const directorySkill = skillsOverview.find((/** @type {any} */ item) => item.name === "visual-review");
          if (directorySkill) openSkillViewer(directorySkill, "content");
        }
        if (visualState === "skill-metadata-drift") {
          setSkillsTab("tool");
        }
      }
    })();
  });

  onDestroy(() => {
    nextSkillRefreshGeneration();
    if (sourceWriteBackgroundRefreshTimer) {
      clearTimeout(sourceWriteBackgroundRefreshTimer);
      sourceWriteBackgroundRefreshTimer = null;
    }
    globalSearchQuery = "";
    searchOpen = false;
  });

  export async function refreshIfStale() {
    if (getCachedSkillInventory({ ttl: DEFAULT_SKILL_INVENTORY_TTL_MS })) return;
    invalidateToolSkillsCache();
    await reloadSkillsPageData({ reason: "window-focus" });
  }

  export function refreshModule() {
    if (viewingSkill) skillViewerRef?.rereadFile();
    else if (!refreshing) void onRefresh();
  }

  export async function reload() {
    await reloadSkillsPageData({ forceInventory: true, reason: "manual-refresh" });
  }

  /** @param {any[]} overview */
  function deriveSharedSkillsFromOverview(overview) {
    return overview.filter(hasSharedSkillSource).sort(compareByName);
  }

  /** @param {any} entry */
  function applySingleInventoryEntry(entry) {
    if (!entry?.name) return null;
    const mapped = mapInventoryToOverview([entry], managedIds)[0] || null;
    if (!mapped) {
      if (viewingSkill?.name === entry.name) closeSkillViewer();
      skillsOverview = skillsOverview.filter((/** @type {any} */ item) => item.name !== entry.name);
      genericSkills = deriveSharedSkillsFromOverview(skillsOverview);
      return null;
    }
    const replaced = skillsOverview.some((/** @type {any} */ item) => item.name === mapped.name);
    skillsOverview = (replaced
      ? skillsOverview.map((/** @type {any} */ item) => item.name === mapped.name ? mapped : item)
      : [...skillsOverview, mapped]
    ).sort(compareByName);
    genericSkills = deriveSharedSkillsFromOverview(skillsOverview);
    if (viewingSkill?.name === mapped.name) {
      viewingSkill = updateViewedSkill(viewingSkill, mapped);
    }
    return mapped;
  }

  function scheduleSourceWriteBackgroundRefresh() {
    if (sourceWriteBackgroundRefreshTimer) clearTimeout(sourceWriteBackgroundRefreshTimer);
    sourceWriteBackgroundRefreshTimer = setTimeout(() => {
      sourceWriteBackgroundRefreshTimer = null;
      invalidateToolSkillsCache();
      void refreshSkillsData({ forceInventory: true }).catch(() => {});
    }, SOURCE_WRITE_BACKGROUND_REFRESH_DELAY_MS);
  }

  /** @param {unknown} err */
  function setSkillsLoadError(err) {
    const rawMessage = err instanceof Error ? err.message : String(err ?? "");
    const normalizedLines = rawMessage
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean);
    const summary = normalizedLines[0] || rawMessage || $t("skills.load_failed_unknown");
    skillsLoadError = $t("skills.load_failed", { err: summary });
    skillsLoadErrorDetails = normalizedLines.slice(1);
  }

  /** @param {any} skill */
  function openSkillViewer(skill, initialTab = "content", initialAction = "") {
    skillViewerInitialTab = initialTab || "content";
    skillViewerInitialAction = initialAction || "";
    const overview = skillsOverview.find((item) => item.name === skill.name);
    if (!overview) {
      viewingSkill = skill;
      return;
    }
    viewingSkill = {
      ...skill,
      display_name: skill.display_name || overview.display_name || skill.name,
      sharedSources: overview.sharedSources,
      path: skillsTab === "common" ? sharedEntries(overview)[0]?.path
        : skillsTab === "overview" ? lastSources.get(skill.name) || overview.path : skill.path || overview.path || "",
      installed_in: overview.installed_in || skill.installed_in || [],
      tool_statuses: overview.tool_statuses || [],
      member_statuses: overview.member_statuses || [],
      has_variants: overview.has_variants || skill.has_variants || [],
      variant_paths: overview.variant_paths || skill.variant_paths || {},
      package: overview.package || skill.package || null,
    };
  }

  function closeSkillViewer() {
    if (viewingSkill?.path) lastSources.set(viewingSkill.name, viewingSkill.path);
    viewingSkill = null;
    skillViewerInitialTab = "content";
    skillViewerInitialAction = "";
  }

  export function focusModuleSearch() {
    if (viewingSkill && skillViewerRef && typeof skillViewerRef.focusModuleSearch === "function") {
      skillViewerRef.focusModuleSearch();
      return;
    }
    searchOpen = true;
    tick().then(() => skillListSearchInput?.focus());
  }

  /** @param {string} reason @param {string} [view] */
  function startSkillPerformanceRun(reason, view = skillsTab) {
    return beginModulePerformanceRun({
      module: "skills",
      view,
      reason,
      counters: {
        overviewSkills: skillsOverview.length,
        sharedSkills: genericSkills.length,
        toolSkills: skills.length,
      },
    });
  }

  function nextSkillRefreshGeneration() {
    skillRefreshGeneration += 1;
    return skillRefreshGeneration;
  }

  /**
   * @param {"overview" | "common" | "tool"} tab
   */
  function setSkillsTab(tab) {
    if (tab === skillsTab) return;
    const run = startSkillPerformanceRun("tab-switch", tab);
    filter = popover = "";
    skillsTab = tab;
    markModulePerformance(run, "skills-tab-visible", { role: MODULE_PERFORMANCE_ROLE_VISIBLE });
    markModulePerformance(run, "skills-tab-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
    markModulePerformance(run, "skills-tab-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
    finishAndRecordModulePerformanceRun(run, "success");
  }

  /** @param {number} generation */
  function isCurrentSkillRefresh(generation) {
    return generation === skillRefreshGeneration;
  }

  /** @param {any} inventory @param {any | null} [run] @param {{ markVisible?: boolean }} [options] */
  function applySkillInventory(inventory, run = null, options = {}) {
    const overview = mapInventoryToOverview(inventory?.skills || [], managedIds).sort(compareByName);
    skillsOverview = overview;
    genericSkills = deriveSharedSkillsFromOverview(overview);
    setModulePerformanceCounters(run, {
      overviewSkills: skillsOverview.length,
      sharedSkills: genericSkills.length,
      toolSkills: skills.length,
    });
    if (options.markVisible !== false) {
      markModulePerformance(run, "shared-list-derived");
      markModulePerformance(run, "visible-lists-ready", { role: MODULE_PERFORMANCE_ROLE_VISIBLE });
      markModulePerformance(run, "interactive-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      updateModulePerformanceSummary(run);
    }
  }

  /** @param {any | null} run @param {Promise<unknown>[]} tasks @param {number} generation */
  function finishPerformanceWhenSettled(run, tasks, generation) {
    void Promise.allSettled(tasks).finally(() => {
      if (!isCurrentSkillRefresh(generation)) {
        finishModulePerformanceRun(run, "cancelled");
        return;
      }
      markModulePerformance(run, "refresh-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, run?.status === "partial" ? "partial" : "success");
    });
  }

  /** @param {number} ms */
  function delay(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }

  /** @param {string | null | undefined} [toolId] */
  function invalidateToolSkillsCache(toolId = null) {
    if (toolId) {
      const next = { ...toolSkillsById };
      delete next[toolId];
      toolSkillsById = next;
      toolSkillsInflight.delete(toolId);
      return;
    }
    toolSkillsById = {};
    toolSkillsInflight.clear();
  }

  /** The Skills of an agent or a member. A member also has those that all members share. @param {string[]} places */
  async function listPlaces(places) {
    const lists = await Promise.all(places.map((place) => listSkills(place)));
    const own = new Set((lists[0] || []).filter((/** @type {any} */ item) => !item.broken_symlink).map((/** @type {any} */ item) => item.name));
    return lists.flatMap((items, index) => (items || []).filter((/** @type {any} */ item) => !index || !own.has(item.name))
      .map((/** @type {any} */ item) => ({ ...item, everyone: index > 0 })));
  }

  /**
   * @param {string | null | undefined} toolId
   * @param {{ force?: boolean, run?: any | null, updateVisible?: boolean }} [options]
   */
  async function loadToolSkills(toolId, options = {}) {
    if (!toolId) return [];
    const updateVisible = options.updateVisible !== false;
    const places = currentPlaces;
    if (!options.force && toolSkillsById[toolId]) {
      if (updateVisible && currentPlaceId === toolId) { visibleToolId = toolId; skills = toolSkillsById[toolId]; }
      return toolSkillsById[toolId];
    }
    if (!options.force && toolSkillsInflight.has(toolId)) {
      return toolSkillsInflight.get(toolId) || [];
    }
    const request = trackModulePerformanceRequest(options.run || null, "tool-list", () => listPlaces(places))
      .then((items) => {
        if (toolSkillsInflight.get(toolId) !== request) return [];
        const sorted = items.sort(compareByName);
        toolSkillsById = { ...toolSkillsById, [toolId]: sorted };
        if (currentPlaceId === toolId && skillsTab === "tool") { visibleToolId = toolId; skills = sorted; }
        setModulePerformanceCounters(options.run || null, {
          overviewSkills: skillsOverview.length,
          sharedSkills: genericSkills.length,
          toolSkills: sorted.length,
        });
        return sorted;
      })
      .finally(() => {
        if (toolSkillsInflight.get(toolId) === request) toolSkillsInflight.delete(toolId);
      });
    toolSkillsInflight.set(toolId, request);
    return request;
  }

  /** @param {any | null} [run] @param {{ force?: boolean }} [options] */
  function preloadCurrentToolSkills(run = null, options = {}) {
    const toolId = currentPlaceId;
    const hasCurrent = currentToolId && $managedTools.some((/** @type {any} */ tool) => tool.id === currentToolId);
    if (!hasCurrent) {
      markModulePerformance(run, "tool-list-skipped");
      updateModulePerformanceSummary(run);
      return Promise.resolve([]);
    }
    const request = loadToolSkills(toolId, {
      force: Boolean(options.force),
      run,
      updateVisible: skillsTab === "tool",
    }).then((items) => {
      markModulePerformance(run, "tool-list-ready");
      updateModulePerformanceSummary(run);
      return items;
    }).catch((e) => {
      if (run) run.status = "partial";
      markModulePerformance(run, "tool-list-failed");
      if (skillsTab === "tool" && toolId === currentPlaceId) {
        setSkillsLoadError(e);
      }
      updateModulePerformanceSummary(run);
      return [];
    });
    return request;
  }

  /** @param {{ forceInventory?: boolean }} [options] @param {any | null} [run] */
  async function refreshSkillsData(options = {}, run = null) {
    const generation = nextSkillRefreshGeneration();
    markModulePerformance(run, "requests-start");
    updateModulePerformanceSummary(run);
    const forceInventory = Boolean(options.forceInventory);
    const freshCachedInventory = !forceInventory
      ? getCachedSkillInventory({ ttl: DEFAULT_SKILL_INVENTORY_TTL_MS })
      : null;
    const staleCachedInventory = !forceInventory && !freshCachedInventory
      ? getCachedSkillInventory()
      : null;
    const cachedInventory = freshCachedInventory || staleCachedInventory;
    if (cachedInventory) {
      markModulePerformance(run, "inventory-cache-ready");
      if (staleCachedInventory) markModulePerformance(run, "inventory-stale-cache-ready");
      applySkillInventory(cachedInventory, run);
    }
    skillsLoadError = "";
    skillsLoadErrorDetails = [];

    const needsInventoryRefresh = forceInventory || !freshCachedInventory;
    const shouldDeferBackgroundWork = Boolean(staleCachedInventory && !forceInventory);
    const startInventoryRequest = () => (
      needsInventoryRefresh
        ? trackModulePerformanceRequest(run, "inventory", () => getSkillInventory({ force: forceInventory }))
        : Promise.resolve(cachedInventory)
    );

    let inventory = cachedInventory;
    let backgroundInventoryRefresh = Promise.resolve(cachedInventory);
    if (!cachedInventory || forceInventory) {
      inventory = await startInventoryRequest();
      if (!isCurrentSkillRefresh(generation)) return skillsOverview;
      markModulePerformance(run, "inventory-ready");
      applySkillInventory(inventory, run);
    } else if (staleCachedInventory) {
      markModulePerformance(run, "background-refresh-scheduled");
      backgroundInventoryRefresh = delay(STALE_BACKGROUND_REFRESH_DELAY_MS)
        .then(() => isCurrentSkillRefresh(generation) ? startInventoryRequest() : null)
        .then((freshInventory) => {
          if (!isCurrentSkillRefresh(generation)) return freshInventory;
          markModulePerformance(run, "inventory-ready");
          applySkillInventory(freshInventory, run, { markVisible: false });
          skillsLoadError = "";
          skillsLoadErrorDetails = [];
          updateModulePerformanceSummary(run);
          return freshInventory;
        }).catch((e) => {
          if (!isCurrentSkillRefresh(generation)) return null;
          if (run) run.status = "partial";
          markModulePerformance(run, "inventory-refresh-failed");
          setSkillsLoadError(e);
          updateModulePerformanceSummary(run);
          return null;
        });
    }
    const preload = (shouldDeferBackgroundWork
      ? delay(STALE_BACKGROUND_REFRESH_DELAY_MS)
      : Promise.resolve()
    ).then(() => {
      if (!isCurrentSkillRefresh(generation)) return [];
      return preloadCurrentToolSkills(run, { force: forceInventory });
    });
    const completionTasks = staleCachedInventory
      ? [backgroundInventoryRefresh, preload]
      : [preload];
    finishPerformanceWhenSettled(run, completionTasks, generation);
    return inventory?.skills || [];
  }

  /** @param {{ forceInventory?: boolean, reason?: string }} [options] */
  async function reloadSkillsPageData(options = {}) {
    const run = startSkillPerformanceRun(options.reason || "refresh");
    if (options.forceInventory) invalidateToolSkillsCache();
    skillsLoadError = "";
    skillsLoadErrorDetails = [];
    const refresh = refreshSkillsData(options, run).then(() => {
      /* Tool-list preload continues in the background after the visible lists update. */
    }).catch((e) => {
      markModulePerformance(run, "refresh-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      setSkillsLoadError(e);
      finishAndRecordModulePerformanceRun(run, "failed");
    });
    await refresh;
  }

  /**
   * @param {any} skill
   * @param {string | null | undefined} toolId
   */
  function getOverviewToolStatus(skill, toolId) {
    if (!skill || !toolId) return null;
    const overview = skillsOverview.find((item) => item.name === skill.name);
    if (!overview) return null;
    return allStatuses(overview).find(
      (/** @type {any} */ ts) => (ts?.tool_id || ts?.toolId) === toolId
    ) || null;
  }

  /**
   * @param {any} targetSkill
   * @param {string} text
   * @param {string} hint
   */
  function skillWarning(targetSkill, text, hint) {
    return {
      text,
      hint,
      warning: true,
      onClick: () => openSkillViewer(targetSkill, "install"),
    };
  }

  /** @param {any} skill */
  function buildOverviewSkillWarning(skill) {
    const statuses = allStatuses(skill);
    if ([...sharedEntries(skill), ...statuses.flatMap(skillEntries)].some(s => entryMode(s) === "broken")) {
      return skillWarning(skill, $t("skills.ui.broken"), $t("skills.card.warning_broken"));
    }
    return null;
  }

  /**
   * @param {any} skill
   * @param {string | null | undefined} toolId
   */
  function buildToolSkillWarning(skill, toolId) {
    if (!skill || !toolId) return null;
    if (skill.tool_id && !currentPlaces.includes(skill.tool_id)) return null;
    const overview = skillsOverview.find((item) => item.name === skill.name);
    if (!overview) {
      return null;
    }
    const toolStatus = getOverviewToolStatus(skill, toolId);
    if (hasDuplicateSources(toolStatus)) {
      return skillWarning(overview, $t("skills.ui.multiple"), $t("skills.card.warning_duplicate_sources"));
    }
    const status = normalizeSkillStatus(toolStatus?.status);
    if (skillEntries(toolStatus).some((/** @type {any} */ s) => entryMode(s) === "broken")) {
      return skillWarning(overview, $t("skills.ui.broken"), $t("skills.card.warning_broken"));
    }
    if (status === "variantDrifted") {
      return skillWarning(overview, $t("skills.ui.different"), $t("skills.card.warning_drifted"));
    }
    return null;
  }

  /** @param {any[]} entries */
  function groupToolSkillsForDisplay(entries) {
    const grouped = new Map();
    for (const entry of Array.isArray(entries) ? entries : []) {
      if (!entry?.name) continue;
      if (grouped.has(entry.name)) {
        grouped.get(entry.name).sourcePaths.add(entry.path);
        continue;
      }
      const overview = skillsOverview.find((item) => item.name === entry.name);
      grouped.set(entry.name, {
        ...entry,
        sharedSources: overview?.sharedSources,
        display_name: entry.broken_symlink
          ? (overview?.display_name || entry.display_name || entry.name)
          : (entry.display_name || overview?.display_name || entry.name),
        description: entry.description || overview?.description || "",
        path: entry.path || overview?.path || "",
        sourcePaths: new Set([entry.path]),
        tool_statuses: overview?.tool_statuses || entry.tool_statuses || entry.toolStatuses || [],
        member_statuses: overview?.member_statuses || [],
        package: overview?.package || entry.package || null,
      });
    }
    return Array.from(grouped.values()).sort(compareByName);
  }

  /** @param {string} toolId */
  function selectTool(toolId) {
    activeToolId.set(toolId);
  }

  $effect(() => {
    if ($pendingSubTab === "tool") {
      setSkillsTab("tool");
      pendingSubTab.set(null);
    }
  });

  $effect(() => {
    if ($pendingSubTab === "default") {
      setSkillsTab("overview");
      pendingSubTab.set(null);
    }
  });

  $effect(() => {
    if (skillsTab !== "tool") return;
    const hasCurrent = currentToolId && $managedTools.some((/** @type {any} */ tool) => tool.id === currentToolId);
    if (!hasCurrent && $managedTools[0]) {
      activeToolId.set($managedTools[0].id);
    }
  });

  // 监听工具切换，仅刷新当前工具的 skill 列表
  $effect(() => {
    const toolId = currentPlaceId; // 同步读取，确保依赖追踪
    const hasCurrent = currentToolId && $managedTools.some((/** @type {any} */ tool) => tool.id === currentToolId);
    if (skillsTab === "tool" && hasCurrent) {
      loadToolSkills(toolId, { updateVisible: true }).catch((error) => {
        if (currentPlaceId === toolId) setSkillsLoadError(error);
      });
    } else if (skillsTab === "tool" && !hasCurrent) {
      skills = [];
    }
  });

  /** Sidebar order, so the same tool keeps its position in every row. @param {string[]} ids */
  function overviewTools(ids) {
    const managed = $managedTools.filter((/** @type {any} */ tool) => ids.includes(tool.id));
    const others = ids.filter(id => !managed.some((/** @type {any} */ tool) => tool.id === id));
    return [...managed, ...others.map(id => ({ id, name: id }))];
  }

  /** @param {any} item */
  function skillListSearchText(item) {
    const packageMembers = item?.package?.members || [];
    const memberText = packageMembers
      .map((/** @type {any} */ member) => [
        member.name,
        member.display_name || member.displayName,
        member.description,
        member.relative_path || member.relativePath,
      ].filter(Boolean).join(" "))
      .join(" ");
    return [
      item?.display_name || item?.displayName,
      item?.name,
      item?.description,
      item?.path,
      ...(item?.sourcePaths ? [...item.sourcePaths].map(path => limitedSkillClients(currentTool, path)) : []),
      packageNote(item),
      memberText,
      ...sharedEntries(item).map((/** @type {any} */ s) => s.path),
      ...allStatuses(item).filter((/** @type {any} */ ts) => skillEntries(ts).some((/** @type {any} */ s) => !["missing", "broken", "unknown"].includes(entryMode(s))) && (skillsTab !== "tool" || currentPlaces.includes(ts.toolId || ts.tool_id))).flatMap((/** @type {any} */ status) => [
        status.tool_name || status.toolName,
        status.tool_id || status.toolId,
        ...skillEntries(status).map((/** @type {any} */ s) => s.path),
        status.path_origin || status.pathOrigin,
      ]),
    ].filter(Boolean).join(" ").toLowerCase();
  }

  /** @param {any} item */
  function isPackageSkill(item) {
    return Boolean(item?.package?.isPackage || item?.package?.is_package);
  }

  /** @param {any} item */
  function packageNote(item) {
    if (!isPackageSkill(item)) return "";
    const count = item.package?.memberCount || item.package?.member_count || item.package?.members?.length || 0;
    return $t("skills.card.package_members", { count });
  }

  let toolSkillsForDisplay = $derived(groupToolSkillsForDisplay(visibleToolId === currentPlaceId ? skills : []));

  // Skills are grouped by folder but titled by the name in SKILL.md, so two folders can look
  // identical. Counted before search and filters so the label does not come and go.
  let repeatedTitles = $derived.by(() => {
    const seen = new Set();
    const repeated = new Set();
    for (const item of skillsTab === "overview" ? skillsOverview : skillsTab === "common" ? genericSkills : toolSkillsForDisplay) {
      const title = item.display_name || item.name;
      (seen.has(title) ? repeated : seen).add(title);
    }
    return repeated;
  });

  /** Where a skill is, or how many it holds. @param {any} item @param {ReturnType<typeof skillSummary>} summary */
  function cardSource(item, summary) {
    const title = item.display_name || item.name;
    const folder = title !== item.name && repeatedTitles.has(title) ? $t("skills.card.folder", { name: item.name }) : "";
    const place = summary.shared || item.tool_id === "generic" ? $t("skills.view.common")
      : skillsTab === "tool" ? (item.everyone ? currentTool?.name + " · " + $t("tools.member.all") : currentPlace?.name) : overviewTools(summary.availableIds).map(tool => tool.name).join(" · ");
    return [folder, packageNote(item) || place].filter(Boolean).join(" · ");
  }

  /** What needs attention, or nothing. @param {any} item @param {ReturnType<typeof skillSummary>} summary */
  function cardNote(item, summary) {
    const problem = skillsTab === "tool" ? buildToolSkillWarning(item, item.everyone ? currentToolId : currentPlaceId) : skillsTab === "overview" ? buildOverviewSkillWarning(item) : null;
    if (problem) return problem;
    const issue = skillsTab === "tool" && ["broken", "unknown"].find(mode => summary.modes.has(mode));
    if (issue) return skillWarning(item, $t("skills.ui." + issue), $t("skills.hint." + issue));
    if (skillsTab !== "common" && summary.different) return { text: $t("skills.ui.different"), hint: $t("skills.hint.different"), warning: true };
    if (skillsTab === "common" ? !summary.used : skillsTab === "overview" && !summary.available && !summary.issue) return { text: $t("skills.ui.unused") };
    return null;
  }

  let skillListFilterQuery = $derived(searchOpen && !viewingSkill ? globalSearchQuery.trim().toLowerCase() : "");

  let filters = $derived(skillsTab === "common" ? ["used","unused","direct","link","issue","package"]
    : skillsTab === "tool" ? ["direct","link","local","multiple","issue","package"]
    : ["multiple","different","sharedOnly","toolOnly","issue","package"]);

  let filterLabel = $derived(filter ? $t("skills.ui.filter_active", { name: $t("skills.ui." + filter) }) : $t("skills.ui.filter"));

  /** @param {any[]} items */
  function filterSkillCards(items) {
    return items.filter(item => {
      if (skillListFilterQuery && !skillListSearchText(item).includes(skillListFilterQuery)) return false;
      if (!filter) return true;
      const info = skillSummary(item, skillsTab === "tool" ? [(item.everyone ? currentToolId : currentPlaceId) || ""] : []);
      switch (filter) {
        case "used": return info.used > 0;
        case "unused": return !info.used;
        case "multiple": return info.count > 1;
        case "different": return info.different;
        case "sharedOnly": return info.shared && !info.modes.has("local");
        case "toolOnly": return !info.shared;
        case "package": return isPackageSkill(item);
        case "issue": return info.issue;
        case "link": return skillsTab === "common" ? info.links > 0 : info.modes.has("link");
        default: return info.modes.has(filter);
      }
    });
  }

  /** @param {string} path */
  async function created(path) {
    creating = false;
    invalidateSkillInventory();
    await reload();
    const item = skillsOverview.find(i => i.name === path.split("/").at(-1));
    if (item) { openSkillViewer(item); viewingSkill.path = path; }
  }

  let addable = $derived.by(() => {
    if (!adding || !currentPlace || currentPlace.linked) return [];
    const link = hasProjectionAction(currentPlace, "skills", "install");
    const copy = hasProjectionAction(currentPlace, "skills", "copy");
    return skillsOverview.filter(item => {
      if (!skillListSearchText(item).includes(addQuery.trim().toLowerCase())) return false;
      const statuses = allStatuses(item);
      const current = statuses.find((/** @type {any} */ ts) => (ts.tool_id || ts.toolId) === currentPlaceId);
      if (skillEntries(current).some((/** @type {any} */ s) => entryMode(s) !== "missing")) return false;
      return (link && sharedEntries(item).filter((/** @type {any} */ s) => entryMode(s) === "direct").length === 1)
        || (copy && statuses.flatMap(skillEntries).some((/** @type {any} */ s) => entryMode(s) === "local"));
    });
  });

  let filteredSkillsOverview = $derived.by(() => filterSkillCards(skillsOverview));
  let filteredGenericSkills = $derived.by(() => filterSkillCards(genericSkills));
  let filteredToolSkillsForDisplay = $derived.by(() => filterSkillCards(toolSkillsForDisplay));

</script>

<svelte:window onkeydown={(e) => {
  if (e.key !== "Escape") return;
  if (viewingSkill || creating) return;
  if (adding || popover) { adding = false; popover = ""; return; }
  if (searchOpen) { searchOpen = false; globalSearchQuery = ""; return; }
}} />

{#snippet skillCard(/** @type {any} */ item)}
  {@const summary = skillSummary(item, skillsTab === "tool" ? [(item.everyone ? currentToolId : currentPlaceId) || ""] : [])}
  {@const ids = skillsTab === "common" ? summary.usedIds : summary.availableIds}
  {#snippet icons()}
    {#if skillsTab === "tool"}
      <SkillIndicators view="tool" shared={item.tool_id === "generic"} info={summary} />
    {:else}
      <ToolIconStack
        tools={overviewTools(ids)}
        hint={skillsTab === "common"
          ? $t("skills.ui.usage", { count: summary.used, direct: summary.readers, links: summary.links })
          : $t("skills.ui.summary", { sources: summary.count, count: summary.available })}
      />
    {/if}
  {/snippet}
  <ItemCard
    name={item.display_name || item.name}
    seed={item.name}
    by={cardSource(item, summary)}
    text={item.description || ""}
    note={cardNote(item, summary)}
    end={skillsTab === "tool" || ids.length ? icons : undefined}
    onOpen={() => openSkillViewer(item)}
  />
{/snippet}

<div class="view-panel skill-status-colors">
  <div class="view-fixed-header">
    <div
      class="view-header management-header-row"
      class:management-header-row--search-open={searchOpen}
      data-tauri-drag-region
    >
      <h2 class="management-header-title" data-tauri-drag-region>{$t("skills.title")}</h2>
      <div use:slidingPill class="content-tabs" aria-label={$t("skills.title")}>
        <button
          type="button"
          class="content-tab"
          class:active={skillsTab === "overview"}
          aria-current={skillsTab === "overview" ? "page" : undefined}
          onclick={() => { setSkillsTab("overview"); }}
        >{$t("skills.view.all")}</button>
        <button
          type="button"
          class="content-tab"
          class:active={skillsTab === "common"}
          aria-current={skillsTab === "common" ? "page" : undefined}
          onclick={() => { setSkillsTab("common"); }}
        >{$t("skills.view.common")}</button>
        <button
          type="button"
          class="content-tab"
          class:active={skillsTab === "tool"}
          aria-current={skillsTab === "tool" ? "page" : undefined}
          onclick={() => { setSkillsTab("tool"); }}
        >{$t("rules.tab.tool")}</button>
      </div>
      <div class="header-actions management-header-actions">
        {#if searchOpen}
          <div class="workspace-search-anchor">
            <div class="search-input-wrap">
              <span class="search-input-wrap__icon" aria-hidden="true"><Search size={13} strokeWidth={1.8} /></span>
              <input
                bind:this={skillListSearchInput}
                class="search-input" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"
                type="text"
                placeholder={$t("module_search.placeholder_skills")}
                bind:value={globalSearchQuery}
              />
              <button
                class="icon-btn-tiny"
                onclick={() => { searchOpen = false; globalSearchQuery = ""; }}
                aria-label={$t("global.search.close")}
              ><X size={12} strokeWidth={1.8} /></button>
            </div>
          </div>
        {:else}
          <button class="refresh-btn" onclick={focusModuleSearch} aria-label={$t("global.search.title")}>
            <Search size={14} strokeWidth={1.8} />
          </button>
        {/if}
        <div class="skill-actions">
          <Tooltip label={filterLabel} placement="bottom" disabled={!filter || !!popover}>
            <button class="refresh-btn" class:filtering={!!filter} aria-label={filterLabel} aria-expanded={popover === "filter"} onclick={() => popover = popover === "filter" ? "" : "filter"}>
              <ListFilter size={15}/>
            </button>
          </Tooltip>
          <button class="refresh-btn" aria-label={$t(skillsTab === "tool" ? "skills.ui.add" : "skills.ui.new")} onclick={() => {
            if (skillsTab === "tool") popover = popover === "new" ? "" : "new";
            else { popover = ""; creating = true; }
          }}><Plus size={16}/></button>
          {#if popover}
            <button class="skill-dismiss" aria-label={$t("skills.viewer.cancel")} onclick={() => popover = ""}></button>
            <div class="skill-menu">
              {#if popover === "filter"}
                {#each ["", ...filters] as key}
                  <button class="skill-menu-option" aria-pressed={filter === key} onclick={() => {filter = key; popover = "";}}>
                    <span class="skill-menu-check" aria-hidden="true">{#if filter === key}<Check size={14} strokeWidth={2.2}/>{/if}</span>{$t(key ? "skills.ui." + key : "skills.view.all")}
                  </button>
                {/each}
              {:else}
                <button onclick={() => {popover = ""; creating = true;}}>{$t("skills.ui.new")}</button>
                <button onclick={() => {popover = ""; addQuery = ""; adding = true;}}>{$t("skills.ui.existing")}</button>
              {/if}
            </div>
          {/if}
        </div>
        <button
          type="button"
          class="refresh-btn"
          onclick={() => { popover = ""; onRefresh(); }}
          disabled={refreshing}
          aria-label={$t("global.action.refresh")}
        >
          <RefreshCw size={14} strokeWidth={1.8} class={refreshing ? "spin" : ""} />
        </button>
      </div>
    </div>
    {#if skillsLoadError}
      <div class="error-msg">
        <div>{skillsLoadError}</div>
        {#if skillsLoadErrorDetails.length > 0}
          <ul class="error-detail-list">
            {#each skillsLoadErrorDetails as detail}
              <li>{detail}</li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
  </div>

  {#if skillsTab === "tool"}
    <div class="view-pinned-toolbar">
      <div class="agent-row">
        <ProtectedToolSelector
          tools={$managedTools}
          activeToolId={currentToolId}
          ariaLabel={$t("skills.title")}
          onSelect={selectTool}
        />
        <MemberPicker agent={currentTool} />
      </div>
    </div>
  {/if}

  <div class="view-scroll-content skills-scroll-content">
    <ModulePerformanceBar moduleId="skills" />

    {#if skillsTab === "overview"}
      {#if skillsOverview.length === 0}
        {#if !skillsLoadError}<div class="empty">{$t("skills.empty.all")}</div>{/if}
      {:else if filteredSkillsOverview.length === 0}
        <div class="empty">{$t("module_search.empty_scope", { scope: $t("module_search.scope_skill_list") })}</div>
      {:else}
        <ul class="card-grid">
          {#each filteredSkillsOverview as item}{@render skillCard(item)}{/each}
        </ul>
      {/if}

    {:else if skillsTab === "common"}
      {#if genericSkills.length === 0}
        {#if !skillsLoadError}<div class="empty">{$t("skills.empty.common")}</div>{/if}
      {:else if filteredGenericSkills.length === 0}
        <div class="empty">{$t("module_search.empty_scope", { scope: $t("module_search.scope_skill_list") })}</div>
      {:else}
        <ul class="card-grid">
          {#each filteredGenericSkills as item}{@render skillCard(item)}{/each}
        </ul>
      {/if}

    {:else}
      {#if $managedTools.length === 0}
        <div class="empty">{$t("skills.empty.no_managed_tools")}</div>
      {:else if !currentTool}
        <div class="empty">{$t("settings.tools.status_missing")}</div>
      {:else if toolSkillsForDisplay.length === 0}
        {#if !skillsLoadError}<div class="empty">{$t("skills.empty.tool")}</div>{/if}
      {:else if filteredToolSkillsForDisplay.length === 0}
        <div class="empty">{$t("module_search.empty_scope", { scope: $t("module_search.scope_skill_list") })}</div>
      {:else}
        <ul class="card-grid">
          {#each filteredToolSkillsForDisplay as item}{@render skillCard(item)}{/each}
        </ul>
      {/if}
    {/if}
  </div>

</div>

{#if creating}
  <SkillCreate tools={$managedPlaces} initialId={skillsTab === "tool" ? currentPlaceId : "generic"} items={skillsOverview} onClose={() => creating = false} onCreated={created}/>
{/if}

{#if adding}
  <div class="add-overlay" role="dialog" aria-modal="true" aria-label={$t("skills.ui.existing")}>
    <section>
      <header>{$t("skills.ui.existing")} · {currentPlace?.name}<button aria-label={$t("skills.viewer.close")} onclick={() => adding = false}><X size={16}/></button></header>
      <input class="text-field" placeholder={$t("module_search.placeholder_skills")} bind:value={addQuery}/>
      {#each addable as item}
        <button onclick={() => {adding = false; openSkillViewer(item, "install", "add:" + currentPlaceId);}}>
          {item.name}<small>{item.description || ""}</small>
        </button>
      {:else}
        <small>{$t("skills.ui.none")}</small>
      {/each}
    </section>
  </div>
{/if}
<SkillViewer bind:this={skillViewerRef} skill={viewingSkill} initialTab={skillViewerInitialTab} initialAction={skillViewerInitialAction} onClose={closeSkillViewer} onChanged={async (/** @type {any} */ changedSkill = null) => {
  try {
    invalidateToolSkillsCache();
    if (changedSkill?.name) {
      applySingleInventoryEntry(changedSkill);
      scheduleSourceWriteBackgroundRefresh();
      return;
    }
    await refreshSkillsData();
    if (viewingSkill?.name) {
      const name = viewingSkill.name;
      const refreshed = skillsOverview.find((/** @type {any} */ item) => item.name === name);
      if (refreshed) {
        viewingSkill = updateViewedSkill(viewingSkill, refreshed);
      }
    }
  } catch (_) {}
}} />

{#if globalRefreshMsg}
  <div class="app-transient-toast" role="status" aria-live="polite">{globalRefreshMsg}</div>
{/if}

<style>
  .agent-row { display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:10px }
  .add-overlay { position:fixed; inset:0; z-index:1100; background: var(--overlay-bg); display:grid; place-items:center }
  .add-overlay section { width:min(440px,90vw); max-height:70vh; overflow:auto; background: var(--bg-modal); padding:18px; border-radius: var(--radius-window); display:grid; gap:6px; font-size:13px; box-shadow: var(--shadow-modal); }
  .add-overlay header { display:flex; justify-content:space-between; align-items:center; font-weight:600 }
  .add-overlay button { background:none; text-align:left; border:none; color:inherit; border-radius:8px; padding:9px; cursor:pointer; font:inherit }
  .add-overlay button:hover { background:var(--bg-subtle) }
  .add-overlay small { display:block; color:var(--color-text-muted); margin-top:4px; overflow-wrap:anywhere }
  .skill-actions { display: flex; position: relative; align-items: center; gap: 4px; }
  .skill-actions .refresh-btn.filtering,
  .skill-actions .refresh-btn.filtering:hover:not(:disabled) { border: 2px solid transparent; background: var(--accent) padding-box; color: var(--accent-contrast); opacity: 1; }
  /* The window toolbar ignores the pointer outside its known controls so it can drag the window. */
  .skill-dismiss, .skill-menu { pointer-events: auto; -webkit-app-region: no-drag; }
  .skill-dismiss { position: fixed; inset: 0; z-index: 20; border: none; background: transparent; }
  .skill-menu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 21; display: grid; padding: 4px; min-width: 155px; background: var(--bg-menu); border-radius: 12px; box-shadow: var(--shadow-popover); }
  .skill-menu button { text-align: left; border: none; background: transparent; padding: 8px 12px; border-radius: 8px; cursor: pointer; font-size: 12px; color: var(--color-text-main); }
  .skill-menu button:hover { background: var(--bg-active); }
  .skill-menu .skill-menu-option { display: flex; align-items: center; gap: 6px; padding-left: 8px; }
  .skill-menu-check { display: inline-flex; width: 14px; flex-shrink: 0; }

  .error-msg { padding: 12px 14px; font-size: 12px; color: var(--color-danger); background: var(--bg-danger); border-radius: 8px; margin: 12px 0 4px; white-space: pre-wrap; }
  .error-detail-list { margin: 8px 0 0; padding-left: 18px; }
  .error-detail-list li { margin: 4px 0; }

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
</style>
