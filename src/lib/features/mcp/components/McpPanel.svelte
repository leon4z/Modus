<script>
  import { ArrowLeft, ChevronDown, ChevronUp, Pencil, RefreshCw, Search, Trash2, X } from "lucide-svelte";
  import ConfirmDialog from "$lib/shared/components/ConfirmDialog.svelte";
  import ContentEditor from "$lib/shared/components/ContentEditor.svelte";
  import { requestedServer } from "$lib/features/mcp/stores/requestedServer.js";
  import FileViewerShell from "$lib/shared/components/FileViewerShell.svelte";
  import ModulePerformanceBar from "$lib/shared/diagnostics/ModulePerformanceBar.svelte";
  import ProtectedToolSelector from "$lib/shared/components/ProtectedToolSelector.svelte";
  import { activeToolId, clientSourceLabels, managedTools, pendingSubTab } from "$lib/features/tools/index.js";
  import {
    listMcpConfigSources,
    readMcpServerConfigFragment,
    removeMcpServer,
    saveMcpServerConfigFragment,
  } from "$lib/features/mcp/api/mcp.js";
  import { buildMcpEntries, buildMcpOverview, mcpServerAddress } from "$lib/features/mcp/domain/mcpOverview.js";
  import BaseCard from "$lib/shared/components/BaseCard.svelte";
  import ToolIconStack from "$lib/shared/components/ToolIconStack.svelte";
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import { confirmDiscard, holdUnsavedChanges } from "$lib/shared/unsavedChanges.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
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
  import { countCurrentContentMatches, stepCurrentContentMatchIndex } from "$lib/shared/utils/currentContentSearch.js";

  let {
    searchOpen = $bindable(false),
    globalSearchQuery = $bindable(""),
    /** @type {"overview" | "tool"} */
    view = $bindable("overview"),
  } = $props();

  let currentToolId = $derived($activeToolId);
  let currentManaged = $derived($managedTools);
  let mcpTools = $derived(currentManaged);

  let loadingList = $state(false);
  let loadingContent = $state(false);
  let saving = $state(false);
  let isRefreshing = $state(false);
  let error = $state("");
  let success = $state("");
  let backupPath = $state("");
  /** @type {any[]} */
  let toolSources = $state([]);
  let overviewSources = $state(/** @type {{ tool: any, sources: any[], failed?: boolean }[] | null} */ (null));
  let overviewKey = $state("");
  let overviewGeneration = 0;
  let openGeneration = 0;
  /** @type {any | null} */
  let selectedEntry = $state(null);
  let openedContent = $state("");
  let draftContent = $state("");
  let editing = $state(false);
  let loadedToolId = $state("");
  /** @type {any} */
  let confirmDialog = $state();
  let mcpSearchInput = $state(/** @type {HTMLInputElement | undefined} */ (undefined));
  let currentContentSearchMatchIndex = $state(0);
  let currentContentSearchVersion = $state(0);
  let currentContentSearchKey = $state("");

  let overview = $derived(buildMcpOverview(overviewSources || []));
  let filteredServices = $derived(overview.services.filter((service) => !mcpListFilterQuery
    || [service.name, service.address, ...service.tools.map((tool) => tool.name)].join(" ").toLowerCase().includes(mcpListFilterQuery)));
  // The overview opens entries of any tool without changing the selected one.
  let viewToolId = $derived(view === "overview" ? selectedEntry?.toolId || "" : currentToolId || "");
  /** @type {any[]} */
  let sources = $derived(view === "overview"
    ? overviewSources?.find((item) => item.tool.id === viewToolId)?.sources || []
    : toolSources);
  let selectedService = $derived(view === "overview" && selectedEntry
    ? overview.services.find((service) => service.name === selectedEntry.label) || null : null);
  let serviceOptions = $derived((selectedService?.entries || []).map((entry, _, all) => ({
    id: entry.id,
    toolId: entry.toolId,
    name: [
      mcpTools.find((/** @type {any} */ tool) => tool.id === entry.toolId)?.name || entry.toolId,
      all.filter((/** @type {any} */ item) => item.toolId === entry.toolId).length > 1 ? entrySourceName(entry) : "",
    ].filter(Boolean).join(" · "),
  })));

  let clientLabels = $derived(clientSourceLabels(viewToolId, sources.filter(source =>
    source.state === "loaded" || ["malformed", "unreadable", "error"].includes(source.state)
  )));
  let entries = $derived(entriesOf(sources, viewToolId));
  let traeSections = $derived(
    ["trae", "trae-cn"].includes(viewToolId)
      && sources.some((/** @type {any} */ source) => source.exists && ["mcpServers", "servers"].includes(source.label))
  );
  let emptyState = $derived(emptyStateFromSources(sources));
  let isDirty = $derived(String(draftContent ?? "") !== String(openedContent ?? ""));
  let lineCount = $derived(String(draftContent ?? "").split("\n").length);
  let selectedEntryId = $derived(selectedEntry ? `${selectedEntry.toolId}:${selectedEntry.sourceId}:${selectedEntry.server?.name || selectedEntry.label || ""}` : "");
  let mcpListFilterQuery = $derived(searchOpen && !selectedEntry ? globalSearchQuery.trim().toLowerCase() : "");
  let filteredEntries = $derived.by(() => {
    if (!mcpListFilterQuery) return entries;
    return entries.filter((/** @type {any} */ entry) => mcpEntrySearchText(entry).includes(mcpListFilterQuery));
  });
  let activeMcpExternalSearchQuery = $derived(
    searchOpen && selectedEntryId && Boolean(globalSearchQuery.trim()) ? globalSearchQuery.trim() : ""
  );
  let currentContentSearchMatchCount = $derived(
    countCurrentContentMatches(draftContent, activeMcpExternalSearchQuery)
  );
  let showCurrentContentSearchControls = $derived(Boolean(activeMcpExternalSearchQuery && selectedEntryId));

  $effect(() => (isDirty ? holdUnsavedChanges() : undefined));

  $effect(() => {
    if ($pendingSubTab !== "tool" && $pendingSubTab !== "default") return;
    setView($pendingSubTab === "tool" ? "tool" : "overview");
    pendingSubTab.set(null);
  });

  $effect(() => {
    if (mcpTools.length === 0) {
      toolSources = [];
      overviewSources = null;
      overviewKey = "";
      selectedEntry = null;
      return;
    }
    if (view === "overview") {
      const key = mcpTools.map((/** @type {any} */ tool) => tool.id).join("\n");
      if (overviewKey === key) return;
      overviewKey = key;
      closeEntry();
      loadOverview({ reason: "entry" }).catch(() => {});
      return;
    }
    const hasCurrent = currentToolId && mcpTools.some((/** @type {any} */ tool) => tool.id === currentToolId);
    if (!hasCurrent) {
      $activeToolId = mcpTools[0].id;
      return;
    }
    if (currentToolId && loadedToolId !== currentToolId) {
      const reason = loadedToolId ? "tool-switch" : "entry";
      loadedToolId = currentToolId;
      closeEntry();
      loadSources(currentToolId, { reason }).then(openRequested).catch(() => {});
    }
  });

  $effect(() => {
    const key = `${selectedEntryId}\u0000${activeMcpExternalSearchQuery}\u0000${String(draftContent ?? "")}`;
    if (!activeMcpExternalSearchQuery) {
      currentContentSearchKey = "";
      currentContentSearchMatchIndex = 0;
      return;
    }
    if (key === currentContentSearchKey) return;
    currentContentSearchKey = key;
    currentContentSearchMatchIndex = 0;
    if (currentContentSearchMatchCount > 0) currentContentSearchVersion += 1;
  });

  /** @param {any[]} sourceList @param {string} toolId */
  function entriesOf(sourceList, toolId) {
    return buildMcpEntries(sourceList, toolId, mcpTools.find((/** @type {any} */ tool) => tool.id === toolId)?.capabilities);
  }

  /** @param {"overview" | "tool"} next */
  function setView(next) {
    if (next === view) return;
    closeEntry();
    // Either view may have saved an entry, so the other one reads the files again.
    loadedToolId = "";
    overviewKey = "";
    overviewGeneration += 1;
    view = next;
  }

  /** @param {{ reason?: string, run?: any | null }} [options] */
  async function loadOverview(options = {}) {
    const generation = ++overviewGeneration;
    const run = options.run || startMcpRun(options.reason || "entry");
    loadingList = true;
    error = "";
    const next = await trackModulePerformanceRequest(run, "mcp-overview-list", () => Promise.all(
      mcpTools.map(async (/** @type {any} */ tool) => {
        try {
          return { tool, sources: await listMcpConfigSources(tool.id) || [] };
        } catch {
          return { tool, sources: [], failed: true };
        }
      }),
    ));
    if (generation !== overviewGeneration) return;
    overviewSources = next;
    loadingList = false;
    markModulePerformance(run, "mcp-list-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
    if (options.run) return;
    markModulePerformance(run, "mcp-list-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
    finishAndRecordModulePerformanceRun(run, next.some((/** @type {any} */ item) => item.failed) ? "partial" : "success");
  }

  function openRequested() {
    const wanted = $requestedServer;
    if (!wanted) return;
    requestedServer.set(null);
    const entry = wanted.toolId === currentToolId
      && entries.find((/** @type {any} */ item) => item.path === wanted.path && item.label === wanted.name);
    if (entry) return openEntry(entry);
  }

  /** @param {any} service */
  function openService(service) {
    const entry = service.entries.find(canOpenEntry) || service.entries[0];
    openEntry(entry).catch(() => {});
  }

  /** @param {string} id */
  async function selectServiceEntry(id) {
    const entry = selectedService?.entries.find((/** @type {any} */ item) => item.id === id);
    if (entry && id !== selectedEntry?.id && await confirmDiscard(isDirty)) openEntry(entry).catch(() => {});
  }

  /** @param {string} reason */
  function startMcpRun(reason) {
    const run = beginModulePerformanceRun({
      module: "mcp",
      view: view === "overview" ? "overview" : currentToolId || "",
      reason,
      counters: { sources: sources.length, entries: entries.length },
    });
    markModulePerformance(run, "mcp-visible", { role: MODULE_PERFORMANCE_ROLE_VISIBLE });
    updateModulePerformanceSummary(run);
    return run;
  }

  /** @param {string} toolId @param {{ reason?: string, run?: any | null }} [options] */
  async function loadSources(toolId, options = {}) {
    const run = options.run || startMcpRun(options.reason || "entry");
    loadingList = true;
    error = "";
    success = "";
    backupPath = "";
    try {
      toolSources = await trackModulePerformanceRequest(run, "mcp-source-list", () => listMcpConfigSources(toolId));
      setModulePerformanceCounters(run, { sources: toolSources.length, entries: entriesOf(toolSources, toolId).length });
      markModulePerformance(run, "mcp-list-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      if (!options.run) {
        markModulePerformance(run, "mcp-list-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
        finishAndRecordModulePerformanceRun(run, "success");
      }
    } catch (/** @type {any} */ e) {
      toolSources = [];
      error = String(e);
      if (options.run && run) run.status = "partial";
      markModulePerformance(run, "mcp-list-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      if (!options.run) finishAndRecordModulePerformanceRun(run, "failed");
    } finally {
      loadingList = false;
    }
  }

  export function refreshModule() {
    if (!isRefreshing && !saving && !(editing && isDirty)) void handleRefresh();
  }

  async function handleRefresh() {
    const run = startMcpRun("manual-refresh");
    isRefreshing = true;
    try {
      if (view === "overview" || currentToolId) {
        if (selectedEntry?.exists && !selectedEntry.readError && !isDirty) {
          await rereadEntry(run);
        } else {
          closeEntry();
          await reloadList(run);
        }
      }
      markModulePerformance(run, "mcp-refresh-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, run?.status === "partial" ? "partial" : "success");
    } finally {
      setTimeout(() => (isRefreshing = false), 400);
    }
  }

  /**
   * @param {any} entry
   * @param {boolean} [editAfterOpen]
   */
  /** @param {any} entry @param {boolean} [editAfterOpen] @param {any} [runOverride] */
  async function openEntry(entry, editAfterOpen = false, runOverride = null) {
    const openedFromList = !selectedEntry;
    const generation = ++openGeneration;
    const run = runOverride || startMcpRun("open-entry");
    selectedEntry = entry;
    openedContent = "";
    draftContent = "";
    editing = false;
    error = "";
    success = "";
    backupPath = "";
    if (openedFromList && searchOpen) {
      searchOpen = false;
      globalSearchQuery = "";
    }
    if (!canOpenEntry(entry)) {
      markModulePerformance(run, "mcp-entry-unavailable", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      if (!runOverride) finishAndRecordModulePerformanceRun(run, "partial");
      return;
    }

    loadingContent = true;
    try {
      const result = await trackModulePerformanceRequest(run, "mcp-entry-read", () => readMcpServerConfigFragment(entry.toolId, entry.sourceId, entry.server.name));
      if (generation !== openGeneration) return;
      openedContent = result.content || "";
      draftContent = openedContent;
      selectedEntry = { ...entry, ...result, kind: entry.kind };
      if (editAfterOpen && selectedEntry.editable) {
        editing = true;
      }
      markModulePerformance(run, "mcp-entry-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      markModulePerformance(run, "mcp-entry-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      if (!runOverride) finishAndRecordModulePerformanceRun(run, "success");
    } catch (/** @type {any} */ e) {
      if (generation !== openGeneration) return;
      error = String(e);
      selectedEntry = { ...entry, editable: false, readError: true };
      if (runOverride && run) run.status = "partial";
      markModulePerformance(run, "mcp-entry-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      if (!runOverride) finishAndRecordModulePerformanceRun(run, "failed");
    } finally {
      if (generation === openGeneration) loadingContent = false;
    }
  }

  /** @param {any} [runOverride] */
  async function rereadEntry(runOverride = null) {
    if (!selectedEntry) return;
    await openEntry(selectedEntry, false, runOverride);
    await reloadList(runOverride);
  }

  /** @param {any} run */
  async function reloadList(run) {
    if (view === "overview") await loadOverview({ run });
    else if (currentToolId) await loadSources(currentToolId, { run });
  }

  function closeEntry() {
    openGeneration += 1;
    loadingContent = false;
    selectedEntry = null;
    openedContent = "";
    draftContent = "";
    editing = false;
    error = "";
    success = "";
    backupPath = "";
  }

  async function backToList() {
    if (await confirmDiscard(isDirty)) closeEntry();
  }

  /** @param {"overview" | "tool"} next */
  async function switchView(next) {
    if (next !== view && await confirmDiscard(isDirty)) setView(next);
  }

  function startEdit() {
    if (!selectedEntry?.editable || !selectedEntry?.exists) return;
    draftContent = openedContent;
    editing = true;
    error = "";
    success = "";
    backupPath = "";
  }

  function cancelEdit() {
    if (selectedEntry?.stale) {
      openEntry({ ...selectedEntry, stale: false }).catch(() => {});
      return;
    }
    editing = false;
    draftContent = openedContent;
    error = "";
  }

  /** @param {string} nextContent */
  async function saveEntry(nextContent) {
    if (!selectedEntry?.editable || !selectedEntry?.exists) return;
    const toolId = selectedEntry.toolId;
    const run = startMcpRun("save-entry");
    saving = true;
    error = "";
    success = "";
    backupPath = "";
    try {
      const result = await trackModulePerformanceRequest(run, "mcp-entry-save", () => saveMcpServerConfigFragment(
        toolId, selectedEntry.sourceId, selectedEntry.server.name, nextContent, selectedEntry.revision,
      ));
      // The saved entry can differ from the draft, for example when a comment moves outside it.
      const savedContent = result.content ?? nextContent;
      openedContent = savedContent;
      draftContent = savedContent;
      editing = false;
      success = $t("mcp.panel.save_success");
      backupPath = result.backup_path || "";
      selectedEntry = { ...selectedEntry, content: savedContent, revision: result.revision, stale: false };
      const savedSources = await trackModulePerformanceRequest(run, "mcp-source-list", () => listMcpConfigSources(toolId)).catch(() => null);
      // The entry is already saved. Failing to reread the list must not look like a failed save.
      if (!savedSources) {
        markModulePerformance(run, "mcp-save-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
        finishAndRecordModulePerformanceRun(run, "partial");
        return;
      }
      if (view === "overview") {
        overviewSources = (overviewSources || []).map((item) => item.tool.id === toolId ? { tool: item.tool, sources: savedSources } : item);
      } else {
        toolSources = savedSources;
      }
      setModulePerformanceCounters(run, { sources: savedSources.length, entries: entriesOf(savedSources, toolId).length });
      markModulePerformance(run, "mcp-save-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      markModulePerformance(run, "mcp-save-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "success");
    } catch (/** @type {any} */ e) {
      if (String(e) === "configuration_changed") {
        selectedEntry = { ...selectedEntry, stale: true };
        error = $t("global.msg.configuration_changed");
      } else {
        error = String(e);
      }
      markModulePerformance(run, "mcp-save-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "failed");
    } finally {
      saving = false;
    }
  }

  async function removeEntry() {
    const entry = selectedEntry;
    if (!entry?.editable || !entry.exists || saving) return;
    const tool = mcpTools.find((/** @type {any} */ item) => item.id === entry.toolId)?.name || entry.toolId;
    const agreed = await confirmDialog.show({
      title: $t("mcp.panel.remove_title", { name: entry.server.name, tool }),
      preview: { message: $t("mcp.panel.remove_message", { path: formatPath(entry.path) }) },
      confirmLabel: $t("mcp.panel.remove"),
      variant: "danger",
    });
    // Another entry may have been opened behind the question.
    if (!agreed || selectedEntry?.id !== entry.id) return;
    const run = startMcpRun("remove-entry");
    saving = true;
    error = "";
    try {
      const backup = await removeMcpServer(entry.toolId, entry.sourceId, entry.server.name, entry.revision);
      closeEntry();
      await reloadList(run);
      success = $t("mcp.panel.remove_success", { name: entry.server.name });
      backupPath = backup;
      finishAndRecordModulePerformanceRun(run, "success");
    } catch (/** @type {any} */ e) {
      const code = String(e);
      error = code === "configuration_changed" ? $t("global.msg.configuration_changed")
        : code === "mcp_not_preserved" ? $t("mcp.panel.remove_not_preserved")
        : $t("mcp.panel.remove_failed", { err: code });
      finishAndRecordModulePerformanceRun(run, "failed");
    } finally {
      saving = false;
    }
  }

  /** @param {string} format */
  function formatLabel(format) {
    const key = `config.panel.format_${format || "unknown"}`;
    const label = $t(key);
    return label === key ? String(format || "unknown").toUpperCase() : label;
  }

  /** @param {any} source */
  function sourceStatusLabel(source) {
    if ((source.state === "loaded" || source.state === "empty") && source.server_count === 0) return $t("mcp.panel.status_empty");
    if (source.state === "loaded") return $t("mcp.panel.status_loaded");
    if (source.state === "empty") return $t("mcp.panel.status_empty");
    if (source.state === "missing") return $t("mcp.panel.status_missing");
    if (source.state === "unreadable") return $t("mcp.panel.status_unreadable");
    if (source.state === "malformed") return $t("mcp.panel.status_malformed");
    if (source.state === "unknown") return $t("mcp.panel.status_unknown");
    if (source.state === "unsupported") return $t("mcp.panel.status_unsupported");
    return $t("mcp.panel.status_error");
  }

  /** @param {any} entry */
  function entryDescription(entry) {
    if (entry.kind !== "server") {
      return sourceStatusLabel(entry);
    }
    const parts = [...new Set([entry.server.server_type || "stdio", mcpServerAddress(entry.server)])];
    if (entry.server.env_keys?.length) {
      parts.push($t("mcp.panel.env_count", { count: entry.server.env_keys.length }));
    }
    return parts.join(" · ");
  }

  /** @param {any} entry */
  function entryMeta(entry) {
    if (entry.kind !== "server") {
      return [sourceStatusLabel(entry)].filter(Boolean).join(" · ");
    }
    return $t("mcp.panel.entry_source", { label: entrySourceName(entry) });
  }

  /** @param {any} entry */
  function entrySourceName(entry) {
    const client = clientLabels.get(entry.path);
    const source = ["qoder", "qoder-cn", "cursor"].includes(entry.toolId) || entry.sourceId === "trae-cli-mcp"
      ? entry.path?.split("/").pop() || entry.sourceLabel
      : entry.sourceLabel;
    return [client, source].filter(Boolean).join(" · ");
  }

  /** @param {any} entry */
  function canOpenEntry(entry) {
    return entry.kind === "server" && entry.exists && entry.state !== "unsupported" && entry.state !== "unknown";
  }

  /**
   * @param {any[]} sourceList
   */
  function selectEmptyStateSource(sourceList) {
    if (!sourceList.length) return null;
    for (const state of ["malformed", "unreadable", "error"]) {
      const source = sourceList.find((/** @type {any} */ candidate) => candidate.state === state);
      if (source) return source;
    }
    return sourceList[0];
  }

  /**
   * @param {any[]} sourceList
   */
  function emptyStateFromSources(sourceList) {
    const source = selectEmptyStateSource(sourceList);
    if (!source) {
      return { message: $t("mcp.panel.unsupported"), detail: "" };
    }
    if ((source.state === "loaded" || source.state === "empty") && (source.server_count === 0 || !source.servers?.length)) {
      return {
        message: $t("mcp.panel.no_entries_detected"),
        detail: "",
      };
    }
    const normalizedState = source.state === "unknown"
      ? "unsupported"
      : source.state === "error"
        ? "unreadable"
        : source.state;
    const messageKey = ["missing", "unreadable", "malformed", "unsupported"].includes(normalizedState)
      ? `mcp.panel.${normalizedState}`
      : "mcp.panel.unreadable";
    return {
      message: $t(messageKey),
      detail: source.path || "",
    };
  }

  /** @param {string} toolId */
  async function selectTool(toolId) {
    if (toolId === currentToolId || !(await confirmDiscard(isDirty))) return;
    $activeToolId = toolId;
  }

  export function focusModuleSearch() {
    searchOpen = true;
    setTimeout(() => mcpSearchInput?.focus(), 0);
  }

  /** @param {"next" | "previous"} direction */
  function moveCurrentContentSearch(direction) {
    if (currentContentSearchMatchCount <= 0) return;
    currentContentSearchMatchIndex = stepCurrentContentMatchIndex(
      currentContentSearchMatchIndex,
      currentContentSearchMatchCount,
      direction,
    );
    currentContentSearchVersion += 1;
  }

  /** @param {any} entry */
  function mcpEntrySearchText(entry) {
    return [
      entry.label,
      entryDescription(entry),
      entryMeta(entry),
      entry.path,
      entry.format,
      entry.server?.server_type,
      entry.server?.command,
      entry.server?.url,
      ...(entry.server?.env_keys || []),
    ].filter(Boolean).join(" ").toLowerCase();
  }

</script>

<svelte:window onkeydown={(e) => {
  if (e.key !== "Escape") return;
  if (searchOpen) { searchOpen = false; globalSearchQuery = ""; }
}} />

<div class="view-panel mcp-panel">
  <div class="view-fixed-header">
    <div
      class="view-header management-header-row"
      class:management-header-row--search-open={searchOpen}
      data-tauri-drag-region
    >
      <h2 class="management-header-title" data-tauri-drag-region>{$t("mcp.panel.title")}</h2>
      <div use:slidingPill class="content-tabs" aria-label={$t("mcp.panel.title")}>
        {#each ["overview", "tool"] as tab}
          <button
            type="button"
            class="content-tab"
            class:active={view === tab}
            aria-current={view === tab ? "page" : undefined}
            disabled={saving}
            onclick={() => switchView(/** @type {"overview" | "tool"} */ (tab))}
          >{$t(tab === "overview" ? "skills.view.all" : "rules.tab.tool")}</button>
        {/each}
      </div>
      <div class="header-actions management-header-actions">
        {#if searchOpen}
          <div class="workspace-search-anchor">
            <div class="search-input-wrap">
              <span class="search-input-wrap__icon" aria-hidden="true"><Search size={13} strokeWidth={1.8} /></span>
              <input
                bind:this={mcpSearchInput}
                class="search-input" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"
                type="text"
                placeholder={selectedEntryId ? $t("file_workspace_search.placeholder_current_content") : $t("module_search.placeholder_mcp")}
                bind:value={globalSearchQuery}
              />
              {#if showCurrentContentSearchControls}
                <span class="search-match-count">
                  {currentContentSearchMatchCount > 0 ? `${currentContentSearchMatchIndex + 1}/${currentContentSearchMatchCount}` : "0/0"}
                </span>
                <button
                  class="icon-btn-tiny search-nav-btn"
                  onclick={() => moveCurrentContentSearch("previous")}
                  disabled={currentContentSearchMatchCount <= 0}
                  aria-label={$t("editor.search.previous")}
                >
                  <ChevronUp size={13} strokeWidth={1.8} />
                </button>
                <button
                  class="icon-btn-tiny search-nav-btn"
                  onclick={() => moveCurrentContentSearch("next")}
                  disabled={currentContentSearchMatchCount <= 0}
                  aria-label={$t("editor.search.next")}
                >
                  <ChevronDown size={13} strokeWidth={1.8} />
                </button>
              {/if}
              <button class="icon-btn-tiny" onclick={() => { searchOpen = false; globalSearchQuery = ""; }} aria-label={$t("global.search.close")}>
                <X size={13} />
              </button>
            </div>
          </div>
        {:else}
          <button
            type="button"
            class="refresh-btn"
            onclick={focusModuleSearch}
            aria-label={$t("global.search.title")}
          >
            <Search size={14} strokeWidth={1.8} />
          </button>
        {/if}
        <button
          type="button"
          class="refresh-btn"
          onclick={handleRefresh}
          disabled={isRefreshing || saving || (editing && isDirty)}
          aria-label={$t("mcp.panel.refresh")}
        >
          <RefreshCw size={14} strokeWidth={1.8} class={isRefreshing ? "spin" : ""} />
        </button>
      </div>
    </div>
  </div>

  {#if view === "overview" && serviceOptions.length > 0}
    <div class="view-pinned-toolbar">
      <ProtectedToolSelector
        tools={serviceOptions}
        activeToolId={selectedEntry?.id}
        ariaLabel={$t("mcp.overview.configured")}
        disabled={saving}
        onSelect={selectServiceEntry}
      />
    </div>
  {:else if view === "tool" && mcpTools.length > 0}
    <div class="view-pinned-toolbar">
      <ProtectedToolSelector
        tools={mcpTools}
        activeToolId={currentToolId}
        ariaLabel={$t("mcp.panel.title")}
        disabled={saving}
        onSelect={selectTool}
      />
    </div>
  {/if}

  <div class="view-scroll-content mcp-scroll" class:mcp-overview={view === "overview" && !selectedEntry}>
    <ModulePerformanceBar moduleId="mcp" />

    {#if view === "tool" && currentToolId === "opencode" && sources.filter((/** @type {any} */ item) => item.exists).length > 1}
      <div class="backup-note">{$t("agents.config.opencode_order", { files: sources.map((/** @type {any} */ item) => item.label).join(" → ") })}</div>
    {/if}
    {#if traeSections && entries.length}
      <div class="backup-note">{$t("mcp.panel.trae_sections")}</div>
    {/if}
    {#if selectedEntry && error}<div class="error">{error}</div>{/if}
    {#if success}<div class="success">{success}</div>{/if}
    {#if backupPath}<div class="backup-note">{$t("mcp.panel.backup_saved")}: {backupPath}</div>{/if}

    {#if mcpTools.length === 0}
      <PrimaryState message={$t("mcp.panel.no_managed_tools")} />
    {:else if selectedEntry}
      <div class="entry-detail">
        {#if !selectedEntry.exists || selectedEntry.readError}
          <button type="button" class="file-viewer-btn" onclick={handleRefresh} disabled={isRefreshing}>
            <ArrowLeft size={16} strokeWidth={1.8} />
            {$t("mcp.panel.back_to_list")}
          </button>
        {/if}
        {#if !selectedEntry.exists}
          <PrimaryState message={$t("mcp.panel.missing")} detail={selectedEntry.message || ""} />
        {:else if selectedEntry.readError}
          <PrimaryState message={$t("mcp.panel.unreadable")} />
        {:else if loadingContent}
          <PrimaryState message={$t("mcp.panel.loading")} />
        {:else}
          <FileViewerShell
            title={selectedEntry.label}
            subtitle={traeSections && selectedEntry.sourceId !== "trae-cli-mcp" ? `${selectedEntry.path}#${selectedEntry.sourceLabel}` : selectedEntry.path}
            filePath={editing || !selectedEntry.exists ? "" : selectedEntry.path}
            badge={[clientLabels.get(selectedEntry.path), formatLabel(selectedEntry.format)].filter(Boolean).join(" · ")}
            modeLabel={editing ? $t("mcp.panel.editing") : ""}
          >
            {#snippet leading()}
              <button type="button" class="mcp-viewer-back-btn" aria-label={$t("mcp.panel.back_to_list")} onclick={backToList} disabled={saving}>
                <ArrowLeft size={16} strokeWidth={1.8} />
              </button>
            {/snippet}

            {#snippet actions()}
              {#if editing && selectedEntry.editable}
                <span class="file-viewer-inline-status">
                  {#if isDirty}{$t("mcp.panel.unsaved")} · {/if}{$t("config.panel.lines", { count: lineCount })}
                </span>
                <button type="button" class="file-viewer-btn" onclick={cancelEdit} disabled={saving}>
                  {$t("mcp.panel.cancel")}
                </button>
                <button type="button" class="file-viewer-primary-btn" onclick={() => saveEntry(draftContent)} disabled={saving || !isDirty}>
                  {saving ? $t("mcp.panel.saving") : $t("mcp.panel.save")}
                </button>
              {:else}
                {#if selectedEntry.editable}
                  <button type="button" class="settings-action-btn" onclick={removeEntry} disabled={saving}>
                    <Trash2 size={14} strokeWidth={1.8} /> {$t("mcp.panel.remove")}
                  </button>
                  <button type="button" class="settings-action-btn" onclick={startEdit} disabled={saving}>
                    <Pencil size={14} strokeWidth={1.8} /> {$t("mcp.panel.edit")}
                  </button>
                {/if}
              {/if}
            {/snippet}

            <ContentEditor
              bind:value={draftContent}
              originalValue={openedContent}
              editing={editing && selectedEntry.editable}
              filename={selectedEntry.path}
              fill={true}
              minHeight="0"
              showModeToggle={false}
              showActions={false}
              showFooter={false}
              framed={false}
              editLabel={$t("mcp.panel.edit")}
              cancelLabel={$t("mcp.panel.cancel")}
              saveLabel={$t("mcp.panel.save")}
              savingLabel={$t("mcp.panel.saving")}
              unsavedLabel={$t("mcp.panel.unsaved")}
              saving={saving}
              formatLineLabel={(/** @type {number} */ count) => $t("config.panel.lines", { count })}
              onEdit={startEdit}
              onCancel={cancelEdit}
              onSave={saveEntry}
              externalSearchQuery={activeMcpExternalSearchQuery}
              externalSearchMatchIndex={currentContentSearchMatchIndex}
              externalSearchVersion={currentContentSearchVersion}
            />
          </FileViewerShell>
        {/if}
        {#if selectedService && (selectedService.renamed.length || selectedService.unclear.length)}
          <dl class="service-gaps">
            {#if selectedService.renamed.length}
              <dt>{$t("mcp.overview.renamed")}</dt>
              <dd>{selectedService.renamed.map(({ tool, alias }) =>
                $t("mcp.overview.renamed_tool", { tool: tool.name, name: alias })).join(" · ")}</dd>
            {/if}
            {#if selectedService.unclear.length}
              <dt>{$t("mcp.overview.unclear")}</dt>
              <dd class="unclear">{selectedService.unclear.map((tool) => tool.name).join(" · ")}</dd>
            {/if}
          </dl>
        {/if}
      </div>
    {:else if view === "overview"}
      {#if !overviewSources}
        <PrimaryState message={$t("mcp.panel.loading")} />
      {:else}
        {#if overview.unclear.length}
          <div class="backup-note">{$t("mcp.overview.unclear_note", { tools: overview.unclear.map((tool) => tool.name).join(" · ") })}</div>
        {/if}
        {#if overview.services.length === 0}
          {#if !overview.unclear.length}
            <PrimaryState message={$t(overview.supportedCount ? "mcp.overview.empty" : "mcp.overview.unsupported")} />
          {/if}
        {:else if filteredServices.length === 0}
          <PrimaryState message={$t("module_search.empty_scope", { scope: $t("module_search.scope_mcp") })} />
        {:else}
          <div class="item-list entry-list">
            {#each filteredServices as service (service.name)}
              <BaseCard compact
                showIcon={false}
                title={service.name}
                description={service.address}
                onclick={() => openService(service)}
              >
                {#snippet titleMarker()}
                  {#if service.sameAddress.length}
                    <span class="same-address">{$t("mcp.overview.same_address", { names: service.sameAddress.join(" · ") })}</span>
                  {/if}
                {/snippet}
                {#snippet indicators()}
                  <ToolIconStack
                    tools={service.tools}
                    hint={$t("mcp.overview.configured")}
                  />
                {/snippet}
              </BaseCard>
            {/each}
          </div>
        {/if}
      {/if}
    {:else if error}
      <PrimaryState message={error} tone="error" />
    {:else if loadingList}
      <PrimaryState message={$t("mcp.panel.loading")} />
    {:else if entries.length === 0}
      <PrimaryState message={emptyState.message} detail={emptyState.detail} />
    {:else if filteredEntries.length === 0}
      <PrimaryState message={$t("module_search.empty_scope", { scope: $t("module_search.scope_mcp") })} />
    {:else}
      {#each sources.filter((/** @type {any} */ source) => source.has_warnings || (["trae", "trae-cn", "deepseek-harness", "opencode", "pi-agent", "cursor", "qoder", "qoder-cn"].includes(currentToolId || "") && ["malformed", "unreadable", "error"].includes(source.state))) as source (source.id)}
        <div class="backup-note" data-locate={source.path}>{$t("mcp.panel.source_warning", { source: source.label })}</div>
      {/each}
      <div class="item-list entry-list">
        {#each filteredEntries as entry}
          <div class="entry-card" class:disabled={!canOpenEntry(entry)}>
            <button
              type="button"
              class="entry-card-main"
              onclick={() => openEntry(entry)}
              disabled={!canOpenEntry(entry)}
            >
              <div class="entry-card-body">
                <div class="entry-card-top">
                  <span class="entry-card-title">{entry.label}</span>
                  <span class="entry-chip">{formatLabel(entry.format)}</span>
                </div>
                <div class="entry-card-desc">{entryDescription(entry)}</div>
                <div class="entry-card-meta">{entryMeta(entry)}</div>
              </div>
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<ConfirmDialog bind:this={confirmDialog} />

<style>
  .mcp-panel {
    height: 100%;
  }
  .mcp-scroll {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .error,
  .success,
  .backup-note {
    flex-shrink: 0;
    padding: 8px 12px;
    font-size: 12px;
    border-radius: 8px;
    margin-bottom: 12px;
  }
  .error {
    color: var(--color-danger);
    background: color-mix(in srgb, var(--color-danger) 10%, transparent);
  }
  .success {
    color: var(--color-success);
    background: color-mix(in srgb, var(--color-success) 10%, transparent);
  }
  .backup-note {
    color: var(--color-text-muted);
    background: var(--bg-group);
    overflow-wrap: anywhere;
  }
  .entry-list {
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
  }
  /* The page scrolls here, so tooltips can reach past the list edge. */
  .mcp-overview {
    overflow-y: auto;
  }
  .mcp-overview .entry-list {
    flex-shrink: 0;
    overflow: visible;
  }
  .entry-card {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    width: 100%;
    padding: 10px 12px;
    text-align: left;
    color: var(--color-text-main);
  }
  .entry-card-main {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    min-width: 0;
    flex: 1;
    padding: 0;
    text-align: left;
    color: inherit;
    background: transparent;
    border: 0;
    cursor: pointer;
  }
  .entry-card:hover:not(.disabled) {
    background: var(--bg-hover);
  }
  .entry-card.disabled {
    cursor: default;
    opacity: 0.65;
  }
  .entry-card-main:disabled {
    cursor: default;
  }
  .entry-card-body {
    min-width: 0;
    flex: 1;
  }
  .entry-card-top {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .entry-card-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    font-weight: 500;
    color: var(--color-text-main);
  }
  .entry-chip {
    flex-shrink: 0;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    color: var(--color-text-muted);
    background: var(--bg-subtle);
  }
  .entry-card-desc {
    margin-top: 4px;
    font-size: 11px;
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }
  .entry-card-meta {
    margin-top: 4px;
    font-size: 11px;
    color: var(--color-text-muted);
    overflow-wrap: anywhere;
  }
  .entry-detail {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1 1 0;
  }
  .same-address {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 11px;
    color: var(--color-text-muted);
  }
  .service-gaps {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 14px;
    flex-shrink: 0;
    margin: 12px 0 0;
    padding: 0 2px;
    font-size: 12px;
    line-height: 1.6;
    color: var(--color-text-muted);
  }
  .service-gaps dd {
    margin: 0;
  }
  .service-gaps .unclear {
    color: var(--color-warning);
  }
  .entry-detail :global(.file-viewer-titlebar) {
    padding-left: calc((var(--file-viewer-header-height) - 30px) / 2);
  }
  .mcp-viewer-back-btn {
    width: 30px;
    height: 30px;
    flex: 0 0 30px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    box-sizing: border-box;
    transition: background 0.15s ease, color 0.15s ease;
  }
  .mcp-viewer-back-btn:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--color-text-main);
  }
  .mcp-viewer-back-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .mcp-viewer-back-btn:disabled {
    cursor: default;
    opacity: 0.45;
  }
  .file-viewer-inline-status {
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
</style>
