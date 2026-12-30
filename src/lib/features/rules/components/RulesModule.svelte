<script>
  // RulesModule owns the Rules page behavior while the main page remains the section shell.
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import BaseCard from "$lib/shared/components/BaseCard.svelte";
  import ConfirmDialog from "$lib/shared/components/ConfirmDialog.svelte";
  import ContentEditor from "$lib/shared/components/ContentEditor.svelte";
  import FileWorkspaceSearchResults from "$lib/shared/components/FileWorkspaceSearchResults.svelte";
  import FileWorkspaceNavigation from "$lib/shared/components/FileWorkspaceNavigation.svelte";
  import { requestedRule } from "$lib/features/rules/stores/requestedRule.js";
  import FileViewerShell from "$lib/shared/components/FileViewerShell.svelte";
  import ModulePerformanceBar from "$lib/shared/diagnostics/ModulePerformanceBar.svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ProtectedToolSelector from "$lib/shared/components/ProtectedToolSelector.svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import SourceReadModeToggle from "$lib/shared/components/SourceReadModeToggle.svelte";
  import StopRuleSyncDialog from "./StopRuleSyncDialog.svelte";
  import { confirmImpact, impactLines } from "../domain/rulePreview.js";
  import { ruleFileTree, ruleTreeEntry } from "../domain/ruleFileTree.js";
  import CopyModal from "$lib/features/rules/components/CopyModal.svelte";
  import { revealInFinder } from "$lib/shared/api/openFile.js";
  import { Plus, RefreshCw, Search, X, AlertTriangle, Check, Save, Pencil, ScrollText, ChevronDown, ChevronRight, ChevronUp, Eye, FilePlus, FolderOpen, FolderPlus, Trash2, FileCheck2, RotateCcw } from "lucide-svelte";
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import { classifyRuleIssues, isRuleIssueException } from "$lib/features/rules/domain/ruleIssues.js";
  import { get } from "svelte/store";
  import { activeSettingsTab, focusedSettingsToolId } from "$lib/features/settings/index.js";
  import { activeView, activeRulesTab, activeTool, activeToolId, clientLabelsForPaths, uniqueSourceFiles, managedTools, pendingSubTab, getToolName, isWorkBuddy, workBuddyToolIds, getCertifiedGlobalRuleTarget, getRulePromptDecision, loadTools, getInjectionTargets, projectCapability, projectionAllowsAction, setInjectionTarget, getEffectiveGlobalRuleTarget, getUserConfiguredGlobalRuleTarget } from "$lib/features/tools/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { confirmDiscard, holdUnsavedChanges } from "$lib/shared/unsavedChanges.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import {
    previewRuleChange,
    listDefaultRules,
    getDefaultRuleInjectionBaselines,
    setDefaultRuleInjectionBaselines,
    saveDefaultRule,
    writeRule,
    createRuleFile,
    createRuleDirectory,
    deleteRuleEntry,
    renameRuleEntry,
    deleteDefaultRule,
    injectDefaultRules,
    readRuleContent,
    getManagedRulesState,
    leaveRuleManagementTargets,
    adoptRuleManagementTargets,
    diffRules,
  } from "$lib/features/rules/api/rules.js";
  import { logAppEvent } from "$lib/shared/logging/appLogger.js";
  import { APP_CONTEXT_MENU_OPEN_EVENT } from "$lib/shared/utils/contextMenuEvents.js";
  import { buildFileWorkspaceSearchGroups } from "$lib/shared/utils/fileWorkspaceSearch.js";
  import { countCurrentContentMatches, stepCurrentContentMatchIndex } from "$lib/shared/utils/currentContentSearch.js";
  import {
    buildDefaultRuleBaselines,
    defaultRuleBaselineMatches,
    defaultRuleFingerprint,
    getCurrentCustomPendingTargetIds as resolveCurrentCustomPendingTargetIds,
    getCustomPendingRuleIds as resolveCustomPendingRuleIds,
    getMergedRuleTargetIds as resolveMergedRuleTargetIds,
    getRuleTargetIds as resolveRuleTargetIds,
    getStoredOrCurrentPendingTargetIds as resolveStoredOrCurrentPendingTargetIds,
    hasAnyDefaultRuleBaseline,
    markCustomRulePendingTargetsState,
    normalizeDefaultRuleBaselines,
    persistCustomInjectedBaselinesForTargetsState,
    persistInjectedBaselinesState,
  } from "$lib/features/rules/domain/ruleInjectionState.js";
  import { getVisualVerificationState, isVisualVerificationMode } from "$lib/dev/visualVerification/fixtures.js";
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

  let { searchOpen = $bindable(false), globalSearchQuery = $bindable(""), refreshing = false, onRefresh = async () => {} } = $props();
  const visualRulesState = isVisualVerificationMode() ? getVisualVerificationState() : "";
  if (isVisualVerificationMode() && visualRulesState.startsWith("rules-tool")) {
    activeRulesTab.set("tool");
  }
  /** @param {string} tab */
  function normalizeRulesTab(tab) {
    return tab === "tool" ? "tool" : "global";
  }

  /** @type {"global" | "custom" | "tool"} */
  let rulesTab = $state(normalizeRulesTab(get(activeRulesTab)));

  const TOOL_RULE_NAV_COLLAPSED_KEY = "modus.rules.toolFileNavigation.collapsed";
  let toolRuleNavigationCollapsed = $state(false);

  onMount(() => {
    try {
      toolRuleNavigationCollapsed = localStorage.getItem(TOOL_RULE_NAV_COLLAPSED_KEY) === "true";
    } catch {
      /* ignore */
    }
  });

  $effect(() => {
    try {
      localStorage.setItem(TOOL_RULE_NAV_COLLAPSED_KEY, toolRuleNavigationCollapsed ? "true" : "false");
    } catch {
      /* ignore */
    }
  });

  /** @param {any} rule */
  async function openToolRuleDetail(rule) {
    const run = startRulesRun("open-tool-rule");
    const requestTool = currentTool?.id;
    const request = ++openRequest;
    if (!rule) {
      finishAndRecordModulePerformanceRun(run, "partial");
      return;
    }
    if (currentTool?.id && rule.path) {
      selectedToolRulePathByTool = { ...selectedToolRulePathByTool, [currentTool.id]: rule.path };
    }
    if (isRuleUnreadable(rule)) {
      selectedToolRule = { ...rule, content: "" };
      markModulePerformance(run, "rule-unreadable", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "partial");
      return;
    }
    selectedToolRule = { ...rule, content: typeof rule.content === "string" ? rule.content : "" };
    try {
      const opened = await trackModulePerformanceRequest(run, "tool-rule-read", () => readRuleContent(rule.path));
      if (request !== openRequest || currentTool?.id !== requestTool || activeToolRule?.path !== rule.path || isSingleToolRuleDirty) {
        finishAndRecordModulePerformanceRun(run, "partial");
        return;
      }
      if (typeof opened?.content === "string") {
        const freshContent = opened.content;
        const freshRule = { ...rule, content: freshContent, identity: opened.identity };
        selectedToolRule = freshRule;
        syncLoadedToolRuleContent(freshRule, freshContent);
      }
      markModulePerformance(run, "tool-rule-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      markModulePerformance(run, "tool-rule-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "success");
      await logAppEvent({
        level: "info",
        category: "rules",
        action: "tool_rule_open",
        result: "ok",
        toolId: currentTool?.id,
        targetRole: "tool_rule",
        targetPath: rule.path,
      });
    } catch {
      if (request === openRequest && currentTool?.id === requestTool && activeToolRule?.path === rule.path) selectedToolRule = rule;
      markModulePerformance(run, "tool-rule-fallback", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "partial");
      await logAppEvent({
        level: "warn",
        category: "rules",
        action: "tool_rule_open",
        result: "fallback_cached",
        toolId: currentTool?.id,
        targetRole: "tool_rule",
        targetPath: rule?.path,
      });
    }
  }
  function closeToolRuleDetail() {
    selectedToolRule = null;
    isSingleToolRuleEditing = false;
    singleToolRuleMsg = "";
  }
  let currentTool = $derived($activeTool);
  let currentToolId = $derived($activeToolId);
  /** @type {any} */
  let selectedToolRule = $state(null);
  const requested = get(requestedRule);
  requestedRule.set(null);
  let selectedToolRulePathByTool = $state(/** @type {Record<string, string>} */ (requested ? { [requested.toolId]: requested.path } : {}));
  let autoSelectToolRuleKey = $state("");
  let toolRuleContextKey = $state("");

  let openRequest = 0;
  let conflict = $state(false);

  let collapsedGroups = $state(new Set());
  /** @param {string} group */
  function toggleGroup(group) {
    let key = (currentTool?.id || "") + ":" + group;
    let next = new Set(collapsedGroups);
    if (next.has(key)) next.delete(key); else next.add(key);
    collapsedGroups = next;
  }
  /** @param {string} group */
  function isCollapsed(group) {
    return collapsedGroups.has((currentTool?.id || "") + ":" + group);
  }
  /** @param {string} group */
  function isToolRuleDirectoryExpanded(group) {
    return !isCollapsed(group);
  }

  let toolRuleEntries = $derived.by(() => {
    const rules = Array.isArray(currentTool?.rule_sources) ? currentTool.rule_sources : [];
    const created = selectedToolRule;
    const entries = created?.isNewlyCreated && created.path && created.toolId === currentTool?.id
      && !rules.some((/** @type {any} */ rule) => rule.path === created.path) ? [...rules, created] : rules;
    return uniqueSourceFiles(entries).map(ruleTreeEntry);
  });
  let toolRuleFiles = $derived(toolRuleEntries.filter((/** @type {any} */ rule) => !isRuleDirectoryPlaceholder(rule)));
  let ruleClientLabels = $derived(clientLabelsForPaths(currentTool, "rule", toolRuleFiles.map(rule => rule.path)));
  let readableToolRules = $derived(toolRuleFiles.filter((/** @type {any} */ rule) => !isRuleUnreadable(rule)));

  let toolRuleTreeRows = $derived.by(() => {
    if (!currentTool) return [];
    const rules = toolRuleEntries;
    const localDirectories = localToolRuleDirectoriesByTool[currentTool.id] || [];
    if (!rules.some((/** @type {any} */ rule) => !isRuleUnreadable(rule) || isRuleDirectoryPlaceholder(rule)) && localDirectories.length === 0) return [];
    return ruleFileTree(currentTool, rules, localDirectories, getCertifiedGlobalRuleTarget(currentTool), $t, isToolRuleDirectoryExpanded);
  });
  let ruleCreateDialogOpen = $state(false);
  let ruleCreateDialogToolId = $state("");
  let ruleCreateDialogLocationId = $state("");
  let ruleCreateDialogFileName = $state("");
  let ruleCreateDialogUseChildDir = $state(false);
  let childDirInput = $state(/** @type {HTMLInputElement | undefined} */ (undefined));
  let addChildDirButton = $state(/** @type {HTMLButtonElement | undefined} */ (undefined));
  let ruleCreateDialogChildDirName = $state("");
  let toolRuleCreateMsg = $state("");
  let toolRuleCreateMsgTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
  const TOOL_RULE_FEEDBACK_TIMEOUT_MS = 3000;
  let ruleTreeContextMenu = $state(/** @type {any} */ (null));
  let ruleTreeNameDialog = $state(/** @type {any} */ (null));
  let ruleTreeNameDialogValue = $state("");
  let ruleTreeActionBusy = $state(false);
  let ruleFileConfirmDialog = $state(/** @type {any} */ (null));
  let localToolRuleDirectoriesByTool = $state(/** @type {Record<string, Array<{ id: string, path: string }>>} */ ({}));
  let activeToolRule = $derived(selectedToolRule);
  let toolRuleNavigationItems = $derived(toolRuleTreeRows.map((/** @type {any} */ row) => {
    if (row.type === "directory") {
      return {
        id: `dir:${row.id}`,
        kind: row.depth === 0 ? "root" : "directory",
        label: row.label,
        path: row.path || row.id,
        depth: row.depth,
        expandable: true,
        expanded: isToolRuleDirectoryExpanded(row.id),
        meta: $t("common.stats_files", { count: row.count }),
        ariaLabel: `${row.label} ${$t("common.stats_files", { count: row.count })}`,
        raw: row,
      };
    }
    const rule = row.rule;
    const injectionTarget = isEffectiveGlobalRuleTargetPath(rule.path || "");
    const client = ruleClientLabels.get(rule.path) || "";
    return {
      id: `file:${rule.path || rule.label}`,
      kind: "file",
      label: rule.label,
      path: rule.path || "",
      depth: row.depth,
      selected: Boolean(activeToolRule?.path && activeToolRule.path === rule.path),
      abnormal: isRuleUnreadable(rule),
      title: rule.path,
      meta: [client, injectionTarget ? $t("rules.tool.injection_target_marker") : ""].filter(Boolean).join(" · "),
      ariaLabel: [
        rule.label,
        client,
        isRuleUnreadable(rule) ? $t("rules.tool.unreadable") : "",
        injectionTarget ? $t("rules.tool.injection_target_marker") : "",
      ].filter(Boolean).join(" "),
      rule,
    };
  }));
  let singleToolRuleKey = $state("");
  let singleToolRuleContent = $state("");
  let singleToolRuleOriginal = $state("");
  let singleToolRuleSaving = $state(false);
  let singleToolRuleMsg = $state("");
  let singleToolRuleMdPreview = $state(true);
  let isSingleToolRuleEditing = $state(false);
  let toolRuleSearchTarget = $state({
    fileId: "",
    query: "",
    matchIndex: 0,
    version: 0,
  });
  let toolRuleSearchResultsOpen = $state(false);
  let toolRuleSearchAutoOpenKey = $state("");
  let ruleSearchInput = $state(/** @type {HTMLInputElement | undefined} */ (undefined));
  let toolRuleSearchAnchor = $state(/** @type {HTMLDivElement | undefined} */ (undefined));
  let singleToolRuleReadOnly = $derived(Boolean(
    activeToolRule?.path && !activeToolRule.isNewlyCreated
    && toolRulePathAllowsAction(currentTool, activeToolRule.path, "view")
    && !toolRulePathAllowsAction(currentTool, activeToolRule.path, "save")
  ));
  let isSingleToolRuleMarkdown = $derived(Boolean(activeToolRule?.path?.toLowerCase().endsWith(".md")));
  let isSingleToolRuleDirty = $derived(String(singleToolRuleContent ?? "") !== String(singleToolRuleOriginal ?? ""));
  let singleToolRuleLineCount = $derived(String(singleToolRuleContent ?? "").split("\n").length);
  let toolRuleSearchFiles = $derived(toolRuleFiles.map((/** @type {any} */ rule) => ({
    id: rule.path || rule.label,
    label: rule.label || baseName(rule.path || ""),
    path: rule.path || "",
    content: activeToolRule?.path === rule.path ? singleToolRuleContent : rule.content || "",
    raw: rule,
  })));
  let toolRuleSearchGroups = $derived.by(() => buildFileWorkspaceSearchGroups({
    query: rulesTab === "tool" ? globalSearchQuery : "",
    files: toolRuleSearchFiles,
    currentFileId: activeToolRule?.path || "",
    currentContent: activeToolRule ? singleToolRuleContent : "",
  }));
  let canShowToolRuleSearchResults = $derived(
    searchOpen && rulesTab === "tool" && toolRuleSearchResultsOpen && Boolean(globalSearchQuery.trim()) && toolRuleSearchFiles.length > 0
  );
  let activeToolRuleExternalSearchQuery = $derived(
    searchOpen && rulesTab === "tool" && Boolean(globalSearchQuery.trim()) && !isRuleUnreadable(activeToolRule) ? globalSearchQuery.trim() : ""
  );
  let activeToolRuleExternalSearchMatchIndex = $derived(
    toolRuleSearchTarget.query === activeToolRuleExternalSearchQuery && toolRuleSearchTarget.fileId === activeToolRule?.path
      ? toolRuleSearchTarget.matchIndex
      : 0
  );
  let activeToolRuleExternalSearchVersion = $derived(
    toolRuleSearchTarget.query === activeToolRuleExternalSearchQuery && toolRuleSearchTarget.fileId === activeToolRule?.path
      ? toolRuleSearchTarget.version
      : 0
  );
  let commonRuleExternalSearchQuery = $derived(
    searchOpen && rulesTab === "global" ? globalSearchQuery.trim() : ""
  );
  let showCommonRuleSearchControls = $derived(Boolean(commonRuleExternalSearchQuery && rulesTab === "global"));

  $effect(() => {
    const nextKey = searchOpen && rulesTab === "tool" ? globalSearchQuery.trim() : "";
    if (!nextKey) {
      toolRuleSearchAutoOpenKey = "";
      toolRuleSearchResultsOpen = false;
      return;
    }
    if (nextKey !== toolRuleSearchAutoOpenKey) {
      toolRuleSearchAutoOpenKey = nextKey;
      toolRuleSearchResultsOpen = true;
    }
  });

  export function focusModuleSearch() {
    searchOpen = true;
    toolRuleSearchResultsOpen = rulesTab === "tool";
    tick().then(() => ruleSearchInput?.focus());
  }

  /** @param {"next" | "previous"} direction */
  function moveCommonRuleContentSearch(direction) {
    if (commonRuleSearchMatchCount <= 0) return;
    commonRuleSearchMatchIndex = stepCurrentContentMatchIndex(
      commonRuleSearchMatchIndex,
      commonRuleSearchMatchCount,
      direction,
    );
    commonRuleSearchVersion += 1;
  }

  /** @param {any} rule @param {string} content */
  function syncLoadedToolRuleContent(rule, content) {
    if (!rule?.path || activeToolRule?.path !== rule.path) return;
    if (isSingleToolRuleEditing && isSingleToolRuleDirty) return;
    singleToolRuleContent = content;
    singleToolRuleOriginal = content;
    singleToolRuleMsg = "";
  }

  /** @param {any} rule */
  function expandToolRuleForRule(rule) {
    const next = new Set(collapsedGroups);
    for (let dir = dirName(rule.path); dir; dir = dirName(dir)) {
      next.delete(`${currentTool?.id || ""}:${dir}`);
    }
    collapsedGroups = next;
  }

  /** @param {any} result */
  async function activateToolRuleSearchResult(result) {
    const rule = result?.file?.raw;
    if (!rule?.path || (activeToolRule?.path !== rule.path && !(await leaveToolRuleDraft()))) return;
    expandToolRuleForRule(rule);
    toolRuleSearchResultsOpen = false;
    toolRuleSearchTarget = {
      fileId: rule.path,
      query: String(result.query || globalSearchQuery || "").trim(),
      matchIndex: Number(result.matchIndex) || 0,
      version: toolRuleSearchTarget.version + 1,
    };
    if (activeToolRule?.path !== rule.path) await openToolRuleDetail(rule);
  }

  /** @param {PointerEvent} event */
  function handleToolRuleSearchOutsidePointerDown(event) {
    if (!toolRuleSearchResultsOpen) return;
    const target = event.target;
    if (toolRuleSearchAnchor && target instanceof Node && toolRuleSearchAnchor.contains(target)) return;
    toolRuleSearchResultsOpen = false;
  }

  /** @param {string} raw */
  function stripCapabilityPath(raw) {
    return String(raw || "").split("#")[0].trim();
  }

  /** @param {any} rule */
  function isRuleUnreadable(rule) {
    return rule?.diagnostic === "unreadable";
  }

  /** @param {any} rule */
  function isRuleDirectoryPlaceholder(rule) {
    return String(rule?.format || "").toLowerCase() === "directory";
  }

  /** @param {string} path */
  function baseName(path) {
    const clean = stripCapabilityPath(path).replace(/\/+$/, "");
    return clean.split("/").filter(Boolean).pop() || "";
  }

  /** @param {string} path */
  function dirName(path) {
    const clean = stripCapabilityPath(path).replace(/\/+$/, "");
    const parts = clean.split("/").filter(Boolean);
    if (parts.length <= 1) return "";
    const prefix = clean.startsWith("/") ? "/" : "";
    return prefix + parts.slice(0, -1).join("/");
  }

  /** @param {string} rootPath @param {string} filePath */
  function ruleGroupFromCreateRoot(rootPath, filePath) {
    const root = withoutTrailingSlash(rootPath);
    const parent = withoutTrailingSlash(dirName(filePath));
    if (!root || !parent || parent === root) return "";
    return parent.startsWith(`${root}/`) ? parent.slice(root.length + 1) : "";
  }


  /** @param {string} path */
  function withoutTrailingSlash(path) {
    return stripCapabilityPath(path).replace(/\/+$/, "");
  }

  /** @param {string} value */
  function sourcePathSuffix(value) {
    const source = withoutTrailingSlash(value);
    return source.startsWith("~/") ? source.slice(2) : "";
  }

  /** @param {string} value @param {boolean} caseInsensitive */
  function normalizeRulePathForCompare(value, caseInsensitive = false) {
    const clean = withoutTrailingSlash(value);
    return caseInsensitive ? clean.toLocaleLowerCase() : clean;
  }

  /** @param {string} target @param {string} source @param {boolean} directorySource @param {{ caseInsensitive?: boolean }} [options] */
  function uiPathMatchesSource(target, source, directorySource, options = {}) {
    const caseInsensitive = Boolean(options.caseInsensitive);
    const cleanTarget = withoutTrailingSlash(target);
    const cleanSource = withoutTrailingSlash(source);
    if (!cleanTarget || !cleanSource || cleanSource.includes("*")) return false;
    const compareTarget = normalizeRulePathForCompare(cleanTarget, caseInsensitive);
    const compare = (/** @type {string} */ candidate) => {
      const cleanCandidate = normalizeRulePathForCompare(candidate, caseInsensitive);
      return directorySource
        ? compareTarget === cleanCandidate || compareTarget.startsWith(`${cleanCandidate}/`)
        : compareTarget === cleanCandidate;
    };
    if (compare(cleanSource)) return true;
    const suffix = sourcePathSuffix(cleanSource);
    if (!suffix) return false;
    const marker = caseInsensitive ? `/${suffix}`.toLocaleLowerCase() : `/${suffix}`;
    return directorySource
      ? compareTarget.endsWith(marker) || compareTarget.includes(`${marker}/`)
      : compareTarget.endsWith(marker);
  }

  /** @param {string} path */
  function looksLikeDirectory(path) {
    const name = baseName(path);
    return !name || !name.includes(".");
  }

  /** @param {string} dir @param {string} name */
  function joinRulePath(dir, name) {
    return `${String(dir || "").replace(/\/+$/, "")}/${name}`;
  }

  /** @param {string} name */
  function isPlainRuleSegment(name) {
    const value = String(name || "").trim();
    return Boolean(value)
      && value !== "."
      && value !== ".."
      && !value.includes("/")
      && !value.includes("\\")
      && !value.includes("\0");
  }

  /** @param {string} name */
  function cleanRuleFileName(name) {
    const cleaned = String(name || "").trim();
    if (!isPlainRuleSegment(cleaned)) return "";
    return /\.[a-z0-9]+$/i.test(cleaned) ? cleaned : `${cleaned}.md`;
  }

  /** @param {string} name @param {string} defaultSuffix */
  function cleanRuleFileNameForFormat(name, defaultSuffix = ".md") {
    const cleaned = String(name || "").trim();
    if (!isPlainRuleSegment(cleaned)) return "";
    const suffix = defaultSuffix || ".md";
    if (cleaned.endsWith(suffix)) return cleaned;
    const stem = cleaned.replace(/\.instructions\.md$/i, "").replace(/\.(md|mdc)$/i, "");
    return `${stem}${suffix}`;
  }

  /** @param {any} capability */
  function isFlatRuleDirectory(capability) {
    return ["direct-rule-files", "grok-user-rules"].includes(capability.id);
  }

  /** @param {any} capability */
  function ruleFileDefaultSuffix(capability) {
    if (capability?.format === "mdc") return ".mdc";
    return capability?.format === "instructions_markdown" ? ".instructions.md" : ".md";
  }

  /** @param {string} name */
  function cleanRuleChildDirectoryName(name) {
    const cleaned = String(name || "").trim();
    return isPlainRuleSegment(cleaned) ? cleaned : "";
  }

  /** @param {string} name @param {string} fallbackExtension */
  function cleanRuleRenameFileName(name, fallbackExtension = ".md") {
    const cleaned = String(name || "").trim();
    if (!isPlainRuleSegment(cleaned)) return "";
    return /\.[a-z0-9]+$/i.test(cleaned) ? cleaned : `${cleaned}${fallbackExtension || ".md"}`;
  }

  /** @param {string} path */
  function fileExtension(path) {
    const name = baseName(path);
    const match = name.match(/(\.[a-z0-9]+)$/i);
    return match ? match[1] : ".md";
  }

  /** @param {string} path */
  function ruleFileSuffixForPath(path) {
    return String(path || "").endsWith(".instructions.md") ? ".instructions.md" : fileExtension(path);
  }

  /** @param {any} tool @param {string} path @param {{ caseInsensitive?: boolean }} [options] */
  function toolRulePathKnownForTool(tool, path, options = {}) {
    const raw = stripCapabilityPath(path);
    return (tool?.rule_sources || []).some((/** @type {any} */ rule) =>
      !isRuleDirectoryPlaceholder(rule) && uiPathMatchesSource(rule?.path || "", raw, false, options)
    );
  }

  /** @param {any} tool */
  function effectiveGlobalRuleTargetPath(tool) {
    return stripCapabilityPath(getEffectiveGlobalRuleTarget(tool));
  }

  /** @param {any} tool */
  function userConfiguredGlobalRuleTargetPath(tool) {
    return stripCapabilityPath(getUserConfiguredGlobalRuleTarget(tool));
  }

  /** @param {string} path */
  function isEffectiveGlobalRuleTargetPath(path) {
    const target = effectiveGlobalRuleTargetPath(currentTool);
    return Boolean(target) && uiPathMatchesSource(path, target, false);
  }

  /** @param {any} projection */
  function isToolRuleSourceProjection(projection) {
    return projection?.sourceRole === "global_target" || projection?.sourceRole === "native_file_source";
  }

  /** @param {any} tool @param {any} capability */
  function isToolRuleSourceCapability(tool, capability) {
    const projection = projectCapability(tool?.id || "", "rules", capability);
    const path = stripCapabilityPath(projection?.evidence?.source_path || "");
    // The global rule file chosen in Settings is one file, and it may not exist yet.
    const chosenFile = projection?.sourceRole === "global_target"
      && projection.evidence?.source_confidence === "user_configured";
    return isToolRuleSourceProjection(projection)
      && !chosenFile
      && projectionAllowsAction(projection, "view")
      && Boolean(path)
      && !String(projection?.evidence?.source_path || "").includes("*");
  }

  /** @param {any} tool @param {any} capability */
  function isToolRuleCreatableCapability(tool, capability) {
    const projection = projectCapability(tool?.id || "", "rules", capability);
    const path = stripCapabilityPath(projection?.evidence?.source_path || "");
    return isToolRuleSourceProjection(projection)
      && projectionAllowsAction(projection, "create")
      && Boolean(path)
      && !String(projection?.evidence?.source_path || "").includes("*");
  }

  /** @param {any} tool @param {any} capability @param {string} path @param {string} action @param {boolean} directoryTarget */
  function isToolRuleActionCapability(tool, capability, path, action, directoryTarget) {
    const projection = projectCapability(tool?.id || "", "rules", capability);
    const sourcePath = stripCapabilityPath(projection?.evidence?.source_path || capability?.source_path || "");
    const sourceIsDirectory = capability?.format === "directory" || looksLikeDirectory(sourcePath);
    if (action !== "view" && sourceIsDirectory && ["user-rules", "global-steering"].includes(capability.id) && ["trae", "trae-cn", "kiro"].includes(tool?.id) && !directoryTarget && !path.endsWith(".md")) return false;
    if (action !== "view" && sourceIsDirectory && capability.id === "user-rules" && ["trae", "trae-cn"].includes(tool?.id)) {
      const root = sourcePathSuffix(sourcePath) || sourcePath;
      const start = path.indexOf(root + "/");
      const depth = start < 0 ? 0 : path.slice(start + root.length).split("/").filter(Boolean).length;
      if (depth > (directoryTarget ? 3 : 4)) return false;
    }
    return isToolRuleSourceProjection(projection)
      && projectionAllowsAction(projection, action)
      && Boolean(sourcePath)
      && !String(projection?.evidence?.source_path || capability?.source_path || "").includes("*")
      && (!directoryTarget || sourceIsDirectory)
      && uiPathMatchesSource(path, sourcePath, sourceIsDirectory);
  }

  /** @param {any} tool @param {string} path @param {string} action @param {boolean} directoryTarget */
  function toolRulePathAllowsAction(tool, path, action, directoryTarget = false) {
    if (!tool || !path) return false;
    return (tool.capabilities || []).some((/** @type {any} */ capability) =>
      isToolRuleActionCapability(tool, capability, path, action, directoryTarget)
    );
  }

  /** @param {any} tool @param {string} path */
  function ruleFileDefaultSuffixForPath(tool, path) {
    const capability = (tool?.capabilities || []).find((/** @type {any} */ item) =>
      isToolRuleActionCapability(tool, item, path, "create", true)
    );
    return ruleFileDefaultSuffix(capability);
  }

  /** @param {string} path */
  function isCertifiedGlobalRuleTargetPath(path) {
    const certifiedTarget = stripCapabilityPath(getCertifiedGlobalRuleTarget(currentTool));
    return Boolean(certifiedTarget) && uiPathMatchesSource(path, certifiedTarget, false);
  }

  /** @param {string} path */
  function isDeclaredFixedToolRuleFile(path) {
    if (!currentTool || !path) return false;
    return (currentTool.capabilities || []).some((/** @type {any} */ capability) => {
      const projection = projectCapability(currentTool?.id || "", "rules", capability);
      const sourcePath = stripCapabilityPath(projection?.evidence?.source_path || capability?.source_path || "");
      return projection?.sourceRole === "global_target"
        && Boolean(sourcePath)
        && !String(projection?.evidence?.source_path || capability?.source_path || "").includes("*")
        && uiPathMatchesSource(path, sourcePath, false);
    });
  }

  /** @param {any} item */
  function canSetToolRuleItemAsGlobalRuleFile(item) {
    if (!currentTool || !item || item.kind !== "file") return false;
    const rule = item.rule;
    const path = rule?.path || "";
    if (!path || isRuleUnreadable(rule)) return false;
    if (isEffectiveGlobalRuleTargetPath(path)) return false;
    if (currentTool.id === "pi-agent" && ["APPEND_SYSTEM.md", "SYSTEM.md"].includes(baseName(path))) return false;
    if (currentTool.id === "openclaw" && baseName(path) === "MEMORY.md") return false;
    if (isDeclaredFixedToolRuleFile(path) && !isCertifiedGlobalRuleTargetPath(path)) return false;
    return toolRulePathAllowsAction(currentTool, path, "save", false);
  }

  /** Only for built-in agents, which have a file of their own to go back to. @param {any} item */
  function canResetGlobalRuleFile(item) {
    const chosen = userConfiguredGlobalRuleTargetPath(currentTool);
    return Boolean(currentTool?.folders?.length && chosen && item?.kind === "file"
      && uiPathMatchesSource(item.rule?.path || "", chosen, false));
  }

  /** @param {any} item */
  function canRenameToolRuleItem(item) {
    if (!currentTool || !item) return false;
    const path = item.kind === "file" ? item.rule?.path : item.raw?.path;
    const parent = dirName(path);
    if (!path || !parent) return false;
    if (item.kind === "file") {
      if (isDeclaredFixedToolRuleFile(path)) return false;
      return toolRulePathAllowsAction(currentTool, path, "delete", false)
        && toolRulePathAllowsAction(currentTool, parent, "create", true);
    }
    return toolRulePathAllowsAction(currentTool, path, "delete", true)
      && toolRulePathAllowsAction(currentTool, parent, "create", true);
  }

  /** @param {any} item */
  function canDeleteToolRuleItem(item) {
    if (!currentTool || !item) return false;
    if (item.kind === "file") return toolRulePathAllowsAction(currentTool, item.rule?.path, "delete", false);
    return toolRulePathAllowsAction(currentTool, item.raw?.path, "delete", true);
  }

  /** @param {any} item */
  function canCreateInToolRuleDirectory(item) {
    if (!currentTool || !item || item.kind === "file") return false;
    return toolRulePathAllowsAction(currentTool, item.raw?.path, "create", true);
  }

  /** @param {any} tool @param {any} capability */
  function isInjectableGlobalRuleFileCapability(tool, capability) {
    const projection = projectCapability(tool?.id || "", "rules", capability);
    const path = stripCapabilityPath(capability?.source_path || "");
    return projection?.sourceRole === "global_target"
      && projectionAllowsAction(projection, "inject")
      && capability?.format !== "directory"
      && !looksLikeDirectory(path);
  }

  let hasToolRuleSourceRoot = $derived.by(() => {
    if (!currentTool) return false;
    if (toolRuleFiles.length > 0) return true;
    return (currentTool.capabilities || []).some((/** @type {any} */ capability) => isToolRuleSourceCapability(currentTool, capability));
  });

  /** @param {any} tool */
  function getToolRuleCreateOptions(tool) {
    if (!tool) return [];
    const options = (tool.capabilities || [])
      .filter((/** @type {any} */ capability) => isToolRuleCreatableCapability(tool, capability))
      .map((/** @type {any} */ capability) => {
        const projection = projectCapability(tool?.id || "", "rules", capability);
        const path = stripCapabilityPath(projection?.evidence?.source_path || capability.source_path);
        if (!path || path.includes("*")) return null;
        const isDirectory = capability.format === "directory" || looksLikeDirectory(path);
        const filename = baseName(path);
        if (!isDirectory && toolRulePathKnownForTool(tool, path)) return null;
        return {
          id: `${capability.id || path}::${path}`,
          kind: isDirectory ? "directory" : "file",
          label: capability.label || filename || $t("rules.tool.create_rule_file"),
          path,
          filename: isDirectory ? "" : filename,
          flat: isFlatRuleDirectory(capability),
          fileSuffix: ruleFileDefaultSuffix(capability),
        };
      })
      .filter(Boolean)
      .sort((/** @type {any} */ a, /** @type {any} */ b) => {
        if (a.kind !== b.kind) return a.kind === "file" ? -1 : 1;
        return String(a.path || "").localeCompare(String(b.path || ""));
      });
    return options;
  }

  let toolRuleCreateOptions = $derived.by(() => getToolRuleCreateOptions(currentTool));
  let officialGlobalRuleFileMissing = $derived.by(() => {
    if (!currentTool) return false;
    if (userConfiguredGlobalRuleTargetPath(currentTool)) return false;
    const certifiedTarget = stripCapabilityPath(getCertifiedGlobalRuleTarget(currentTool));
    return Boolean(certifiedTarget) && !toolRulePathKnownForTool(currentTool, certifiedTarget);
  });
  let currentToolRulePromptDecision = $derived.by(() => getRulePromptDecision(currentTool, {
    context: "tool_rules",
    hasDisplayableToolRules: Boolean(activeToolRule || toolRuleTreeRows.length > 0),
    hasToolRuleSourceRoot,
    hasToolRuleCreateOptions: toolRuleCreateOptions.length > 0,
    hasMissingGlobalRuleFile: officialGlobalRuleFileMissing,
  }));
  /** @param {any} decision */
  function rulePromptText(decision) {
    if (!decision || decision.kind === "none") return "";
    const key = `rules.tool.prompt_${decision.reason}`;
    const label = $t(key);
    return label === key ? $t("rules.tool.prompt_no_rule_source") : label;
  }
  let accountUnknown = $derived(currentTool && isWorkBuddy(currentTool.id) && !effectiveGlobalRuleTargetPath(currentTool));
  let needsRulePath = $derived(currentTool && currentToolRulePromptDecision.reason === "no_rule_source"
    && !effectiveGlobalRuleTargetPath(currentTool));
  let selectedToolRuleCreateOption = $derived(
    toolRuleCreateOptions.find((/** @type {any} */ option) => option.id === ruleCreateDialogLocationId)
  );

  async function openRuleSettings() {
    if (!currentTool || !(await confirmDiscard())) return;
    activeSettingsTab.set("tools");
    focusedSettingsToolId.set(currentTool.id);
    activeView.set("settings");
  }

  let ruleCreateResolvedFileName = $derived.by(() => {
    if (!selectedToolRuleCreateOption) return "";
    return selectedToolRuleCreateOption.kind === "directory"
      ? cleanRuleFileNameForFormat(ruleCreateDialogFileName, selectedToolRuleCreateOption.fileSuffix)
      : cleanRuleFileNameForFormat(selectedToolRuleCreateOption.filename || baseName(selectedToolRuleCreateOption.path), selectedToolRuleCreateOption.fileSuffix);
  });
  let ruleCreateResolvedChildDir = $derived(
    ruleCreateDialogUseChildDir ? cleanRuleChildDirectoryName(ruleCreateDialogChildDirName) : ""
  );
  let ruleCreateDraftPath = $derived.by(() => {
    if (!selectedToolRuleCreateOption || !ruleCreateResolvedFileName) return "";
    if (selectedToolRuleCreateOption.kind !== "directory") return selectedToolRuleCreateOption.path;
    const parent = ruleCreateDialogUseChildDir
      ? joinRulePath(selectedToolRuleCreateOption.path, ruleCreateResolvedChildDir)
      : selectedToolRuleCreateOption.path;
    if (ruleCreateDialogUseChildDir && !ruleCreateResolvedChildDir) return "";
    return joinRulePath(parent, ruleCreateResolvedFileName);
  });
  let ruleCreateTargetExists = $derived.by(() => {
    if (!currentTool || !ruleCreateDraftPath) return false;
    return toolRulePathKnownForTool(currentTool, ruleCreateDraftPath, { caseInsensitive: true });
  });
  let ruleCreateValidationMessage = $derived.by(() => {
    if (!currentTool) return "";
    if (!selectedToolRuleCreateOption) return $t("rules.tool.create_dialog_no_location");
    if (selectedToolRuleCreateOption.kind === "directory" && ruleCreateDialogFileName && !ruleCreateResolvedFileName) return $t("rules.tool.create_dialog_file_required");
    if (ruleCreateDialogUseChildDir && ruleCreateDialogChildDirName && !ruleCreateResolvedChildDir) return $t("rules.tool.create_dialog_folder_required");
    if (ruleCreateTargetExists) return $t("rules.tool.create_dialog_file_exists");
    return "";
  });
  let canCreateSelectedToolRuleDraft = $derived(Boolean(ruleCreateDraftPath) && !ruleCreateValidationMessage);

  function clearToolRuleCreateMsgTimer() {
    if (!toolRuleCreateMsgTimer) return;
    clearTimeout(toolRuleCreateMsgTimer);
    toolRuleCreateMsgTimer = null;
  }

  /** @param {string} msg @param {{ autoDismiss?: boolean }} [options] */
  function showToolRuleCreateMsg(msg, options = {}) {
    clearToolRuleCreateMsgTimer();
    toolRuleCreateMsg = msg;
    if (!msg || !options.autoDismiss) return;
    const expectedMsg = msg;
    toolRuleCreateMsgTimer = setTimeout(() => {
      if (toolRuleCreateMsg === expectedMsg) {
        toolRuleCreateMsg = "";
      }
      toolRuleCreateMsgTimer = null;
    }, TOOL_RULE_FEEDBACK_TIMEOUT_MS);
  }

  onDestroy(() => {
    clearToolRuleCreateMsgTimer();
  });

  $effect(() => {
    if (rulesTab !== "tool") return;
    const hasCurrent = currentToolId && $managedTools.some((/** @type {any} */ tool) => tool.id === currentToolId);
    if (!hasCurrent && $managedTools[0]) {
      activeToolId.set($managedTools[0].id);
    }
  });

  $effect(() => {
    const key = `${rulesTab}:${currentTool?.id || ""}`;
    if (key === toolRuleContextKey) return;
    toolRuleContextKey = key;
    autoSelectToolRuleKey = "";
    if (!(rulesTab === "tool" && selectedToolRule?.isNewlyCreated && selectedToolRule?.toolId === currentTool?.id)) {
      if (activeToolRule?.isNewlyCreated) {
        activeToolRule.isNewlyCreated = false;
      }
      selectedToolRule = null;
      showToolRuleCreateMsg("");
    }
    ruleCreateDialogOpen = false;
  });

  // A focus refresh may switch accounts without changing the active tool.
  // Follow the previous target only when the user was viewing it, never a draft.
  /** @type {Map<string, string>} */
  const previousWorkBuddyTargets = new Map();
  $effect(() => {
    let changed = false;
    for (const id of workBuddyToolIds) {
      const target = effectiveGlobalRuleTargetPath($managedTools.find(tool => tool.id === id));
      const previous = previousWorkBuddyTargets.get(id);
      previousWorkBuddyTargets.set(id, target);
      if (previous === undefined || previous === target) continue;
      changed = true;
      untrack(() => {
        const viewing = rulesTab === "tool" && currentTool?.id === id;
        if (!previous || !target || (viewing && isSingleToolRuleEditing)) return;
        if (selectedToolRulePathByTool[id] !== previous) return;
        selectedToolRulePathByTool = { ...selectedToolRulePathByTool, [id]: target };
        if (viewing && selectedToolRule?.path === previous && readableToolRules.some(rule => rule.path === target)) {
          selectedToolRule = null;
          autoSelectToolRuleKey = "";
        }
      });
    }
    if (changed && rulesTab === "global") untrack(() => void refreshManagedRulesState());
  });

  $effect(() => {
    if (rulesTab !== "tool" || !currentTool?.id || ruleCreateDialogOpen || activeToolRule?.isNewlyCreated) return;
    if (isSingleToolRuleEditing && isSingleToolRuleDirty) return;
    if (readableToolRules.length === 0) {
      if (selectedToolRule && !selectedToolRule.isNewlyCreated) selectedToolRule = null;
      return;
    }
    if (selectedToolRule && readableToolRules.some((/** @type {any} */ rule) => rule.path === selectedToolRule.path)) return;
    const rememberedPath = selectedToolRulePathByTool[currentTool.id];
    const nextRule = readableToolRules.find((/** @type {any} */ rule) => rule.path === rememberedPath)
      || readableToolRules.find((/** @type {any} */ rule) => isEffectiveGlobalRuleTargetPath(rule.path))
      || readableToolRules[0];
    if (!nextRule) return;
    const key = `${currentTool.id}:${globalSearchQuery.trim()}:${nextRule.path || ""}`;
    if (key === autoSelectToolRuleKey) return;
    autoSelectToolRuleKey = key;
    openToolRuleDetail(nextRule).catch(() => {});
  });

  $effect(() => {
    const key = activeToolRule ? `${currentTool?.id || ""}:${activeToolRule.path || ""}` : "";
    if (key === singleToolRuleKey) return;
    singleToolRuleKey = key;
    conflict = false;
    singleToolRuleContent = activeToolRule?.content || "";
    singleToolRuleOriginal = activeToolRule?.content || "";
    singleToolRuleMsg = "";
    singleToolRuleMdPreview = true;
    isSingleToolRuleEditing = false;
  });

  /** The tool rule editor holds one file, so opening anything else replaces its draft. */
  async function leaveToolRuleDraft() {
    if (!isSingleToolRuleDirty) return true;
    if (singleToolRuleSaving || !(await confirmDiscard(true))) return false;
    cancelSingleToolRuleEdit();
    return true;
  }

  function cancelSingleToolRuleEdit() {
    isSingleToolRuleEditing = false;
    singleToolRuleContent = singleToolRuleOriginal;
    conflict = false;
    singleToolRuleMsg = "";
  }

  async function saveSingleToolRule() {
    if (singleToolRuleSaving || !activeToolRule?.path || !currentTool?.id || singleToolRuleReadOnly) return;
    singleToolRuleSaving = true;
    singleToolRuleMsg = "";
    const wasNewlyCreated = Boolean(activeToolRule.isNewlyCreated);
    const savedToolId = currentTool.id;
    const savedRulePath = activeToolRule.path;
    try {
      const draft = singleToolRuleContent, original = singleToolRuleOriginal;
      const identity = activeToolRule.identity;
      const preview = await previewRuleChange(savedToolId, savedRulePath, "save", draft);
      if (!(await confirmImpact($t, ruleFileConfirmDialog, preview, { identity }))) return;
      if (activeToolRule?.path !== savedRulePath || currentTool?.id !== savedToolId || singleToolRuleContent !== draft) return;
      const savedIdentity = await writeRule(savedToolId, savedRulePath, draft, original, preview.revision);
      if (activeToolRule?.path !== savedRulePath || currentTool?.id !== savedToolId) return;
      activeToolRule.content = draft;
      activeToolRule.identity = savedIdentity;
      conflict = false;
      singleToolRuleOriginal = draft;
      if (singleToolRuleContent !== draft) return;
      activeToolRule.isNewlyCreated = false;
      singleToolRuleOriginal = singleToolRuleContent;
      isSingleToolRuleEditing = false;
      const refreshedTools = await loadTools();
      if (wasNewlyCreated) {
        const refreshedTool = Array.isArray(refreshedTools)
          ? refreshedTools.find((/** @type {any} */ tool) => tool.id === savedToolId)
          : null;
        const createdRule = (refreshedTool?.rule_sources || []).find((/** @type {any} */ rule) => rule.path === savedRulePath);
        if (createdRule) {
          selectedToolRule = { ...createdRule, content: draft, identity: savedIdentity };
          selectedToolRulePathByTool = { ...selectedToolRulePathByTool, [savedToolId]: savedRulePath };
        } else if ((refreshedTool?.rule_sources || []).length > 1) {
          selectedToolRule = null;
        }
      }
      await logAppEvent({
        level: "info",
        category: "rules",
        action: "tool_rule_save",
        result: "ok",
        toolId: currentTool.id,
        targetRole: "tool_rule",
        targetPath: savedRulePath,
      });
    } catch (e) {
      conflict = String(e) === "configuration_changed";
      singleToolRuleMsg = String(e) === "configuration_changed" ? $t("rules.msg.source_changed") : String(e);
      await logAppEvent({
        level: "error",
        category: "rules",
        action: "tool_rule_save",
        result: "failed",
        toolId: currentTool.id,
        targetRole: "tool_rule",
        targetPath: savedRulePath,
        error: String(e),
      });
    } finally {
      singleToolRuleSaving = false;
    }
  }

  $effect(() => {
    if (!ruleCreateDialogOpen) return;
    // A refresh can change the active account or remove a creation target.
    if (currentTool?.id !== ruleCreateDialogToolId || !selectedToolRuleCreateOption) closeRuleCreateDialog();
  });

  function resetRuleCreateFileFields(/** @type {any} */ option = selectedToolRuleCreateOption) {
    ruleCreateDialogFileName = option?.kind === "directory" ? "" : (option?.filename || baseName(option?.path || ""));
    ruleCreateDialogUseChildDir = false;
    ruleCreateDialogChildDirName = "";
  }

  /** @param {boolean} expanded */
  async function toggleRuleChildDir(expanded) {
    ruleCreateDialogUseChildDir = expanded;
    if (!expanded) ruleCreateDialogChildDirName = "";
    await tick();
    (expanded ? childDirInput : addChildDirButton)?.focus();
  }

  function openToolRuleCreate() {
    if (!currentTool || rulesTab !== "tool" || toolRuleCreateOptions.length === 0) return;
    showToolRuleCreateMsg("");
    selectedToolRule = null;
    isSingleToolRuleEditing = false;
    ruleCreateDialogToolId = currentTool.id;
    const option = toolRuleCreateOptions[0];
    ruleCreateDialogLocationId = option?.id || "";
    resetRuleCreateFileFields(option);
    ruleCreateDialogOpen = true;
  }

  function closeRuleCreateDialog() {
    ruleCreateDialogOpen = false;
  }

  /** @param {string} optionId */
  function selectToolRuleCreateOption(optionId) {
    const option = toolRuleCreateOptions.find((/** @type {any} */ item) => item.id === optionId) || toolRuleCreateOptions[0] || null;
    ruleCreateDialogLocationId = option?.id || "";
    resetRuleCreateFileFields(option);
  }

  async function createSelectedToolRule() {
    if (!currentTool || currentTool.id !== ruleCreateDialogToolId || !selectedToolRuleCreateOption || !canCreateSelectedToolRuleDraft) return;
    await createToolRuleFromOption(currentTool, selectedToolRuleCreateOption, ruleCreateDraftPath);
  }

  /** @param {any} tool @param {string} path */
  function newRuleContent(tool, path) {
    const root = tool.capabilities?.find((/** @type {any} */ c) => c.id === "cursor-user-rules" && c.source_confidence !== "user_configured");
    return root && path.startsWith(root.source_path + "/") && path.endsWith(".mdc")
      ? "---\nalwaysApply: true\n---\n\n"
      : "";
  }

  /** @param {any} tool @param {{ kind: string, path: string, filename?: string }} option @param {string} path */
  async function createToolRuleFromOption(tool, option, path) {
    if (!tool?.id || !option || !path) return;
    showToolRuleCreateMsg("");
    try {
      const initial = newRuleContent(tool, path);
      const review = await previewRuleChange(tool.id, path, "create", initial);
      if (!await confirmImpact($t, ruleFileConfirmDialog, review)) return;
      const identity = await createRuleFile(tool.id, path, initial, review.revision);
      await loadTools();
      selectedToolRule = {
        label: baseName(path),
        path,
        group: option.kind === "directory" ? ruleGroupFromCreateRoot(option.path, path) : "",
        content: initial,
        identity,
        isNewlyCreated: true,
        toolId: tool.id,
      };
      selectedToolRulePathByTool = { ...selectedToolRulePathByTool, [tool.id]: path };
      singleToolRuleContent = initial;
      singleToolRuleOriginal = initial;
      singleToolRuleMsg = "";
      ruleCreateDialogOpen = false;
      setRulesTab("tool");
      activeToolId.set(tool.id);
      void tick().then(() => {
        isSingleToolRuleEditing = true;
      });
    } catch (e) {
      showToolRuleCreateMsg($t("rules.tool.context_action_failed", { err: e }));
    }
  }

  /** @param {any} item */
  function toggleToolRuleNavigationItem(item) {
    const id = item?.raw?.id || item?.path || "";
    if (id) toggleGroup(id);
  }

  /** @param {any} item */
  async function selectToolRuleNavigationItem(item) {
    if (!item?.rule || item.rule.isNewlyCreated) return;
    if (item.rule.path === activeToolRule?.path || await leaveToolRuleDraft()) openToolRuleDetail(item.rule).catch(() => {});
  }

  /** @param {MouseEvent} event */
  function contextMenuPosition(event) {
    const width = 190;
    const height = 180;
    return {
      x: Math.min(event.clientX, Math.max(8, window.innerWidth - width - 8)),
      y: Math.min(event.clientY, Math.max(8, window.innerHeight - height - 8)),
    };
  }

  /** @param {any} item */
  function toolRuleItemPath(item) {
    return (item?.kind === "file" ? item.rule?.path : item?.raw?.path) || "";
  }

  /** @param {any} item */
  async function revealToolRuleItem(item) {
    closeToolRuleContextMenu();
    try {
      await revealInFinder(toolRuleItemPath(item));
    } catch {
      showToolRuleCreateMsg($t("file_location.reveal_failed"));
    }
  }

  /** @param {any} item @param {MouseEvent} event */
  function openToolRuleContextMenu(item, event) {
    if (item?.rule?.isNewlyCreated) return false;
    if (!item || isSingleToolRuleEditing || ruleTreeActionBusy) return false;
    const actions = [];
    if (item.kind !== "file" && canCreateInToolRuleDirectory(item)) {
      actions.push("new_file");
      const flat = currentTool?.capabilities?.some((/** @type {any} */ c) =>
        isFlatRuleDirectory(c)
          && c.source_path === item.raw?.path);
      if (!flat && toolRulePathAllowsAction(currentTool, joinRulePath(item.raw.path, "child"), "create", true)) actions.push("new_directory");
    }
    if (canSetToolRuleItemAsGlobalRuleFile(item)) actions.push("set_global_rule_file");
    if (canResetGlobalRuleFile(item)) actions.push("reset_global_rule_file");
    if (!item.raw?.sourceRoot) {
      if (canRenameToolRuleItem(item)) actions.push("rename");
      if (canDeleteToolRuleItem(item)) actions.push("delete");
    }
    if (toolRuleItemPath(item)) actions.push("reveal");
    if (actions.length === 0) return false;
    window.dispatchEvent(new CustomEvent(APP_CONTEXT_MENU_OPEN_EVENT, { detail: { source: "rules" } }));
    ruleTreeContextMenu = {
      item,
      actions,
      ...contextMenuPosition(event),
    };
    return true;
  }

  function closeToolRuleContextMenu() {
    ruleTreeContextMenu = null;
  }

  $effect(() => {
    if (!ruleTreeContextMenu) return;
    const close = () => closeToolRuleContextMenu();
    const onKeydown = (/** @type {KeyboardEvent} */ event) => {
      if (event.key === "Escape") closeToolRuleContextMenu();
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("scroll", close);
    window.addEventListener("keydown", onKeydown, true);
    window.addEventListener(APP_CONTEXT_MENU_OPEN_EVENT, close);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("scroll", close);
      window.removeEventListener("keydown", onKeydown, true);
      window.removeEventListener(APP_CONTEXT_MENU_OPEN_EVENT, close);
    };
  });

  /** @param {any} item @param {"new_file" | "new_directory" | "rename"} mode */
  function openRuleTreeNameDialog(item, mode) {
    closeToolRuleContextMenu();
    if (!item) return;
    const isFile = item.kind === "file";
    const currentPath = isFile ? item.rule?.path : item.raw?.path;
    const parentPath = isFile ? dirName(currentPath) : currentPath;
    const initialName = mode === "rename" ? baseName(currentPath) : "";
    ruleTreeNameDialog = { item, mode, currentPath, parentPath, initialName };
    ruleTreeNameDialogValue = initialName;
  }

  function closeRuleTreeNameDialog() {
    if (ruleTreeActionBusy) return;
    ruleTreeNameDialog = null;
    ruleTreeNameDialogValue = "";
  }

  /** @param {any} item */
  async function changeGlobalRuleFile(item) {
    closeToolRuleContextMenu();
    const reset = canResetGlobalRuleFile(item);
    if (!currentTool?.id || !item?.rule?.path || !(reset || canSetToolRuleItemAsGlobalRuleFile(item)) || ruleTreeActionBusy) return;
    const toolId = currentTool.id;
    const targetPath = item.rule.path;
    const chosen = reset || (!isWorkBuddy(toolId) && isCertifiedGlobalRuleTargetPath(targetPath)) ? "" : targetPath;
    ruleTreeActionBusy = true;
    showToolRuleCreateMsg("");
    try {
      await setInjectionTarget(toolId, chosen);
      await loadTools();
      await refreshManagedRulesState();
      selectedToolRulePathByTool = { ...selectedToolRulePathByTool, [toolId]: targetPath };
      showToolRuleCreateMsg($t(reset ? "rules.tool.context_reset_global_rule_file_ok" : "rules.tool.context_set_global_rule_file_ok"), { autoDismiss: true });
      await logAppEvent({
        level: "info",
        category: "rules",
        action: "tool_rule_set_global_rule_file",
        result: "ok",
        toolId,
        targetRole: "global_rule_target",
        targetPath,
      });
    } catch (e) {
      showToolRuleCreateMsg($t("rules.tool.context_action_failed", { err: e }));
      await logAppEvent({
        level: "error",
        category: "rules",
        action: "tool_rule_set_global_rule_file",
        result: "failed",
        toolId,
        targetRole: "global_rule_target",
        targetPath,
        error: String(e),
      });
    } finally {
      ruleTreeActionBusy = false;
    }
  }

  let ruleTreeNameDialogCleanName = $derived.by(() => {
    if (!ruleTreeNameDialog) return "";
    if (ruleTreeNameDialog.mode === "new_directory") return cleanRuleChildDirectoryName(ruleTreeNameDialogValue);
    if (ruleTreeNameDialog.mode === "rename" && ruleTreeNameDialog.item?.kind !== "file") {
      return cleanRuleChildDirectoryName(ruleTreeNameDialogValue);
    }
    if (ruleTreeNameDialog.mode === "rename") {
      const suffix = ruleFileSuffixForPath(ruleTreeNameDialog.currentPath);
      return suffix === ".instructions.md"
        ? cleanRuleFileNameForFormat(ruleTreeNameDialogValue, suffix)
        : cleanRuleRenameFileName(ruleTreeNameDialogValue, suffix);
    }
    return cleanRuleFileNameForFormat(
      ruleTreeNameDialogValue,
      ruleFileDefaultSuffixForPath(currentTool, ruleTreeNameDialog.parentPath),
    );
  });
  let ruleTreeNameDialogTargetPath = $derived.by(() => {
    if (!ruleTreeNameDialog || !ruleTreeNameDialogCleanName) return "";
    const parent = ruleTreeNameDialog.mode === "rename"
      ? dirName(ruleTreeNameDialog.currentPath)
      : ruleTreeNameDialog.parentPath;
    return joinRulePath(parent, ruleTreeNameDialogCleanName);
  });
  let ruleTreeNameDialogTargetExists = $derived.by(() => {
    if (!currentTool || !ruleTreeNameDialog || ruleTreeNameDialog.mode !== "new_file" || !ruleTreeNameDialogTargetPath) return false;
    return toolRulePathKnownForTool(currentTool, ruleTreeNameDialogTargetPath, { caseInsensitive: true });
  });
  let ruleTreeNameDialogInvalid = $derived.by(() => {
    if (!ruleTreeNameDialog) return "";
    if (!ruleTreeNameDialogCleanName) return $t("rules.tool.context_name_required");
    if (ruleTreeNameDialogTargetExists) return $t("rules.tool.create_dialog_file_exists");
    if (ruleTreeNameDialog.mode === "rename" && ruleTreeNameDialogCleanName === ruleTreeNameDialog.initialName) {
      return $t("rules.tool.context_name_unchanged");
    }
    return "";
  });
  let canConfirmRuleTreeNameDialog = $derived(Boolean(ruleTreeNameDialog && ruleTreeNameDialogTargetPath && !ruleTreeNameDialogInvalid && !ruleTreeActionBusy));

  /** @param {string} toolId @param {string} id @param {string} path */
  function rememberLocalToolRuleDirectory(toolId, id, path) {
    if (!toolId || !id || !path) return;
    const current = localToolRuleDirectoriesByTool[toolId] || [];
    const next = current.filter((entry) => entry.id !== id && entry.path !== path);
    next.push({ id, path });
    localToolRuleDirectoriesByTool = { ...localToolRuleDirectoriesByTool, [toolId]: next };
  }

  /** @param {string} toolId @param {string} path */
  function forgetLocalToolRuleDirectory(toolId, path) {
    if (!toolId || !path) return;
    const target = withoutTrailingSlash(path);
    const current = localToolRuleDirectoriesByTool[toolId] || [];
    const next = current.filter((entry) => {
      const entryPath = withoutTrailingSlash(entry.path);
      return entryPath !== target && !entryPath.startsWith(`${target}/`);
    });
    localToolRuleDirectoriesByTool = { ...localToolRuleDirectoriesByTool, [toolId]: next };
  }

  /** @param {string} source @param {string} oldPrefix @param {string} newPrefix */
  function replacePathPrefix(source, oldPrefix, newPrefix) {
    const cleanSource = withoutTrailingSlash(source);
    const cleanOld = withoutTrailingSlash(oldPrefix);
    const cleanNew = withoutTrailingSlash(newPrefix);
    if (cleanSource === cleanOld) return cleanNew;
    if (cleanSource.startsWith(`${cleanOld}/`)) return `${cleanNew}${cleanSource.slice(cleanOld.length)}`;
    return source;
  }

  async function confirmRuleTreeNameDialog() {
    if (!canConfirmRuleTreeNameDialog || !currentTool?.id || !ruleTreeNameDialog) return;
    ruleTreeActionBusy = true;
    const dialog = ruleTreeNameDialog;
    const targetPath = ruleTreeNameDialogTargetPath;
    try {
      if (dialog.mode === "new_file") {
        const initial = newRuleContent(currentTool, targetPath);
        const review = await previewRuleChange(currentTool.id, targetPath, "create", initial);
        if (!await confirmImpact($t, ruleFileConfirmDialog, review)) return;
        const identity = await createRuleFile(currentTool.id, targetPath, initial, review.revision);
        await loadTools();
        selectedToolRule = {
          label: baseName(targetPath),
          path: targetPath,
          group: "",
          content: initial,
          identity,
          isNewlyCreated: true,
          toolId: currentTool.id,
        };
        selectedToolRulePathByTool = { ...selectedToolRulePathByTool, [currentTool.id]: targetPath };
        singleToolRuleContent = initial;
        singleToolRuleOriginal = initial;
        singleToolRuleMsg = "";
        ruleTreeNameDialog = null;
        void tick().then(() => {
          isSingleToolRuleEditing = true;
        });
        return;
      }
      if (dialog.mode === "new_directory") {
        await createRuleDirectory(currentTool.id, targetPath);
        const baseId = dialog.item?.raw?.id || "";
        const directoryId = baseId ? `${baseId}/${ruleTreeNameDialogCleanName}` : ruleTreeNameDialogCleanName;
        rememberLocalToolRuleDirectory(currentTool.id, directoryId, targetPath);
        await loadTools();
        showToolRuleCreateMsg($t("rules.tool.context_directory_created"), { autoDismiss: true });
        ruleTreeNameDialog = null;
        return;
      }
      const review = await previewRuleChange(currentTool.id, dialog.currentPath, "rename", ruleTreeNameDialogCleanName);
      if (!await confirmImpact($t, ruleFileConfirmDialog, review)) return;
      const renamedPath = await renameRuleEntry(currentTool.id, dialog.currentPath, ruleTreeNameDialogCleanName, review.revision);
      const oldPath = dialog.currentPath;
      const newPath = String(renamedPath || targetPath);
      if (dialog.item?.kind === "file") {
        selectedToolRulePathByTool = { ...selectedToolRulePathByTool, [currentTool.id]: newPath };
        if (activeToolRule?.path === oldPath) {
          selectedToolRule = { ...activeToolRule, path: newPath, label: baseName(newPath) };
        }
      } else if (activeToolRule?.path && withoutTrailingSlash(activeToolRule.path).startsWith(`${withoutTrailingSlash(oldPath)}/`)) {
        selectedToolRulePathByTool = {
          ...selectedToolRulePathByTool,
          [currentTool.id]: replacePathPrefix(activeToolRule.path, oldPath, newPath),
        };
        selectedToolRule = null;
      }
      forgetLocalToolRuleDirectory(currentTool.id, oldPath);
      await loadTools();
      showToolRuleCreateMsg($t("rules.tool.context_renamed"), { autoDismiss: true });
      ruleTreeNameDialog = null;
    } catch (e) {
      showToolRuleCreateMsg($t("rules.tool.context_action_failed", { err: e }));
    } finally {
      ruleTreeActionBusy = false;
    }
  }

  /** @param {any} item */
  async function deleteToolRuleTreeItem(item) {
    closeToolRuleContextMenu();
    if (!currentTool?.id || !item || !ruleFileConfirmDialog || ruleTreeActionBusy) return;
    const path = item.kind === "file" ? item.rule?.path : item.raw?.path;
    if (!path) return;
    ruleTreeActionBusy = true;
    try {
      const review = await previewRuleChange(currentTool.id, path, "delete");
      const preview = await deleteRuleEntry(currentTool.id, path, true);
      preview.operationGuide = impactLines($t, review);
      const ok = await ruleFileConfirmDialog.show({
        title: item.kind === "file" ? $t("rules.tool.context_delete_file_title") : $t("rules.tool.context_delete_directory_title"),
        preview,
        variant: "danger",
        confirmLabel: $t("rules.tool.context_delete_confirm"),
      });
      if (!ok) return;
      await deleteRuleEntry(currentTool.id, path, false, review.revision);
      const cleanPath = withoutTrailingSlash(path);
      if (activeToolRule?.path) {
        const selectedPath = withoutTrailingSlash(activeToolRule.path);
        if (selectedPath === cleanPath || selectedPath.startsWith(`${cleanPath}/`)) {
          selectedToolRule = null;
          const nextSelected = { ...selectedToolRulePathByTool };
          delete nextSelected[currentTool.id];
          selectedToolRulePathByTool = nextSelected;
        }
      }
      forgetLocalToolRuleDirectory(currentTool.id, path);
      await loadTools();
      showToolRuleCreateMsg($t("rules.tool.context_deleted"), { autoDismiss: true });
    } catch (e) {
      showToolRuleCreateMsg($t("rules.tool.context_action_failed", { err: e }));
    } finally {
      ruleTreeActionBusy = false;
    }
  }

  // === Global Rules ===
  /** @param {string} reason @param {string} [view] */
  function startRulesRun(reason, view = rulesTab) {
    const run = beginModulePerformanceRun({
      module: "rules",
      view,
      reason,
      counters: {
        defaultRules: defaultRulesList.length,
        toolRules: readableToolRules.length,
        managedTargets: managedRulesState?.summary?.managed_targets || 0,
      },
    });
    markModulePerformance(run, "rules-visible", { role: MODULE_PERFORMANCE_ROLE_VISIBLE });
    updateModulePerformanceSummary(run);
    return run;
  }

  /** @param {"global" | "custom" | "tool"} tab */
  function setRulesTab(tab) {
    const nextTab = normalizeRulesTab(tab);
    const changed = nextTab !== rulesTab;
    const run = changed ? startRulesRun("tab-switch", nextTab) : null;
    closeRuleEditor();
    if (nextTab !== "tool") closeToolRuleDetail();
    if (changed) {
      searchOpen = false;
      globalSearchQuery = "";
      toolRuleSearchResultsOpen = false;
    }
    rulesTab = nextTab;
    activeRulesTab.set(nextTab);
    if (run) {
      markModulePerformance(run, "rules-tab-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      markModulePerformance(run, "rules-tab-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "success");
    }
  }

  // Auto-switch sub-tab when navigating from dashboard
  $effect(() => {
    if ($activeRulesTab === "custom") {
      setRulesTab("global");
    }
  });

  $effect(() => {
    if ($pendingSubTab === "tool") {
      setRulesTab("tool");
      pendingSubTab.set(null);
    } else if ($pendingSubTab === "default") {
      setRulesTab("global");
      pendingSubTab.set(null);
    }
  });
  let commonRuleContent = $state("");
  let commonRuleOriginal = $state("");
  let commonRuleSaving = $state(false);
  let commonRuleMsg = $state("");
  /** @type {any[]} */
  let defaultRulesList = $state([]);
  const visualCopyRule = {
    label: "AGENTS.md",
    path: "/Users/visual/workspace/modus/AGENTS.md",
    content: "# Visual copy rule\n\nKeep copied rule actions visually consistent.",
  };
  let showRuleEditor = $state(false);
  /** @type {{ id: string, name: string, content: string, inject_to?: string[] } | null} */
  let editingDefaultRule = $state(null);
  let ruleEditorName = $state("");
  let ruleEditorContent = $state("");
  /** @type {string[]} */
  let ruleEditorTargets = $state([]);
  /** 注入目标为显式选中的工具 id；全选时与「全选」按钮联动，保存时全选映射为 inject_to: [] */
  /** 与工具规则弹窗一致：true = 阅读（Markdown 预览），false = 源码 */
  let ruleEditorMdPreview = $state(true);
  let commonRuleMdPreview = $state(true);
  let isCommonRuleEditing = $state(false);
  let commonRuleEditSnapshot = $state("");
  let isCommonRuleDirty = $derived(String(commonRuleContent ?? "") !== String(commonRuleOriginal ?? ""));
  let commonRuleLineCount = $derived(String(commonRuleContent ?? "").split("\n").length);
  let commonRuleSearchMatchIndex = $state(0);
  let commonRuleSearchVersion = $state(0);
  let commonRuleSearchKey = $state("");
  let commonRuleSearchMatchCount = $derived(
    countCurrentContentMatches(commonRuleContent, commonRuleExternalSearchQuery)
  );

  $effect(() => {
    const key = `global\u0000${commonRuleExternalSearchQuery}\u0000${String(commonRuleContent ?? "")}`;
    if (!commonRuleExternalSearchQuery) {
      commonRuleSearchKey = "";
      commonRuleSearchMatchIndex = 0;
      return;
    }
    if (key === commonRuleSearchKey) return;
    commonRuleSearchKey = key;
    commonRuleSearchMatchIndex = 0;
    if (commonRuleSearchMatchCount > 0) commonRuleSearchVersion += 1;
  });

  let isCommonRuleMarkdown = $derived(true); // 全局规则始终视为 Markdown

  function cancelCommonRuleEdit() {
    isCommonRuleEditing = false;
    // It may have changed elsewhere since editing began.
    commonRuleContent = commonRuleOriginal;
    commonRuleEditSnapshot = commonRuleOriginal;
  }
  let ruleEditorSaving = $state(false);
  /** false = 只读（切换源码/阅读 + 编辑）；true = 编辑中（取消 + 保存） */
  let isCrmContentEditing = $state(false);
  let crmEditSnapshot = $state(/** @type {{ name: string, content: string, targets: string[] }} */ ({ name: "", content: "", targets: [] }));
  let ruleEditorLineCount = $derived(ruleEditorContent ? ruleEditorContent.split("\n").length : 0);
  /** @param {string[]} left @param {string[]} right */
  function sameStringSet(left, right) {
    const a = [...new Set((left || []).map(String))].sort();
    const b = [...new Set((right || []).map(String))].sort();
    return a.length === b.length && a.every((value, index) => value === b[index]);
  }
  let isRuleEditorContentDirty = $derived(
    String(ruleEditorContent ?? "") !== String(crmEditSnapshot.content ?? "")
      || String(ruleEditorName ?? "") !== String(crmEditSnapshot.name ?? "")
      || !sameStringSet(ruleEditorTargets, crmEditSnapshot.targets)
  );
  let hasRuleDraft = $derived(isSingleToolRuleDirty || isCommonRuleDirty || (showRuleEditor && isRuleEditorContentDirty));
  $effect(() => (hasRuleDraft ? holdUnsavedChanges() : undefined));

  let isCreatingCustomRule = $derived(showRuleEditor && !editingDefaultRule);
  /** 已选数等于当前工具数即视为全选 */
  let ruleEditorAllTargetsSelected = $derived.by(() => {
    const tools = $managedTools;
    if (tools.length === 0) return false;
    const set = new Set(ruleEditorTargets);
    return tools.every((/** @type {any} */ t) => set.has(t.id));
  });
  /** 仅在用户未实际改动目标时，才保留当前不可见的历史目标 */
  let ruleEditorTargetsTouched = $state(false);
  let canSaveRuleEditor = $derived.by(() => {
    if (ruleEditorSaving || !ruleEditorName.trim()) return false;
    return getRuleEditorInjectToForSave().ok;
  });
  let customRuleMsg = $state("");
  let rulesInjectStatusMsg = $state("");
  let showRulesInjectPreview = $state(false);
  let rulesInjectPreviewBusy = $state(false);
  /** @type {{ path: string, text: string, changes: any[] | null } | null} */
  let injectDetail = $state(null);
  let rulesInjectPreview = $state({
    changes: /** @type {Array<{ toolId: string, toolName: string, path: string, willCreate?: boolean, preview: any, selected: boolean }>} */ ([]),
    exceptions: /** @type {Array<{ toolId: string, toolName: string, path: string, reason: string, dismissKey?: string }>} */ ([]),
  });
  /** @type {ReturnType<typeof setTimeout> | null} */
  let rulesInjectStatusTimer = null;
  let defaultRuleBaselines = $state({
    common_rule: "",
    custom_rules: /** @type {Record<string,string>} */ ({}),
    custom_rule_pending_targets: /** @type {Record<string,string[]>} */ ({}),
  });
  /** @type {any} */
  let managedRulesState = $state(null);
  let managedRulesBusy = $state(false);
  let showTargets = $state(false);

  /** @param {string} toolId */
  async function resumeManagement(toolId) {
    managedRulesBusy = true;
    try {
      const result = await adoptRuleManagementTargets("common_rule", [toolId]);
      if (result.failed?.length) throw result.failed[0].message;
      await refreshDefaultRules();
      managedRulesMsg = $t("rules.preview.resumed");
    } catch (error) {
      managedRulesMsg = $t("rules.managed.load_failed", { err: error });
    } finally {
      managedRulesBusy = false;
      showTargets = false;
    }
  }
  let managedRulesMsg = $state("");
  let ruleIssueDetailsOpen = $state(false);
  let dismissedRuleIssueTargetKeys = $state(new Set());
  let ruleIssueWasVisible = $state(false);
  let ruleIssueExpandedTargets = $state(new Set());
  let ruleIssueDiffs = $state(/** @type {Record<string, { status: "loading" | "loaded" | "failed", diff: any }>} */ ({}));
  let ruleIssueDiffRevision = $state(0);
  /** @type {any} */
  let inspectManagedTarget = $state(null);
  /** @type {any} */
  let inspectManagedDiff = $state(null);
  /** @type {any} */
  let leaveManagedContext = $state(null);
  let leaveManagedBusy = $state(false);

  let ruleIssueSourceKey = $derived.by(() => {
    const rule = defaultRulesList.find((/** @type {any} */ item) => item.id === "common_rule");
    return rule ? defaultRuleFingerprint(rule) : "";
  });

  /**
   * @param {string} toolId
   * @param {string} reason
   * @param {string | null | undefined} path
   */
  function ruleIssueDismissalKey(toolId, reason, path) {
    return [ruleIssueSourceKey, String(toolId || ""), String(reason || ""), String(path || "")].join("::");
  }

  /** @param {any} target */
  function isDismissedRuleIssueTarget(target) {
    return isRuleIssueException(target)
      && dismissedRuleIssueTargetKeys.has(ruleIssueDismissalKey(target?.tool_id, target?.reason, target?.target_path));
  }

  let ruleIssues = $derived(classifyRuleIssues(
    (managedRulesState?.targets || []).filter((/** @type {any} */ target) => !isDismissedRuleIssueTarget(target)),
  ));
  let ruleIssueDetailTargets = $derived([...ruleIssues.changes, ...ruleIssues.creates, ...ruleIssues.exceptions]);
  let ruleIssueVisible = $derived(ruleIssueDetailTargets.length > 0);
  let ruleStatusBandVisible = $derived(rulesTab !== "tool" && (ruleIssueVisible || rulesInjectStatusMsg || managedRulesMsg));
  let ruleIssueApplyDisabled = $derived(
    managedRulesBusy || rulesInjectPreviewBusy || commonRuleSaving || isCommonRuleDirty
  );

  /** @param {any} target */
  function ruleIssueTargetKey(target) {
    return String(target?.tool_id || "");
  }

  /** @param {any} target */
  function isRuleIssueTargetExpanded(target) {
    return ruleIssueExpandedTargets.has(ruleIssueTargetKey(target));
  }

  /** @param {any} target */
  function getRuleIssueDiffEntry(target) {
    return ruleIssueDiffs[ruleIssueTargetKey(target)];
  }

  /** @param {any[]} changes */
  function compactRuleIssueDiffLines(changes) {
    const lines = Array.isArray(changes) ? changes : [];
    const changedIndexes = lines
      .map((/** @type {any} */ line, index) => line?.tag !== "equal" ? index : -1)
      .filter((index) => index >= 0);
    if (changedIndexes.length === 0) return [];

    const context = 2;
    const visible = new Set();
    for (const index of changedIndexes) {
      const start = Math.max(0, index - context);
      const end = Math.min(lines.length - 1, index + context);
      for (let i = start; i <= end; i += 1) visible.add(i);
    }

    const compacted = [];
    let previousVisible = -1;
    for (let i = 0; i < lines.length; i += 1) {
      if (!visible.has(i)) continue;
      if (previousVisible !== -1 && i - previousVisible > 1) {
        compacted.push({ tag: "fold", content: "..." });
      } else if (previousVisible === -1 && i > 0) {
        compacted.push({ tag: "fold", content: "..." });
      }
      compacted.push(lines[i]);
      previousVisible = i;
    }
    if (previousVisible !== -1 && previousVisible < lines.length - 1) {
      compacted.push({ tag: "fold", content: "..." });
    }
    return compacted;
  }

  /** @param {any} target */
  function shouldShowRuleIssueDiff(target) {
    return !isRuleIssueException(target)
      && ["managed_block_drift", "missing_managed_block", "stale_managed_block", "pending_source"].includes(target?.reason)
      && Boolean(target?.expected_block || target?.current_block);
  }

  /** @param {any} target */
  function isRuleIssueTargetExpandable(target) {
    return shouldShowRuleIssueDiff(target) || isRuleIssueException(target) || target?.reason === "file_missing" || Boolean(target?.message);
  }

  /** @param {any} target */
  function targetDetailText(target) {
    if (target?.reason === "file_missing" && target.can_write) return $t("rules.managed.detail.file_missing_create");
    const key = `rules.managed.detail.${target?.reason || "unknown"}`;
    const text = $t(key);
    if (text !== key) return text;
    if (target?.message) return target.message;
    return $t("rules.managed.detail.unknown");
  }

  function invalidateRuleIssueDiffs() {
    ruleIssueDiffRevision += 1;
    ruleIssueDiffs = {};
  }

  /** @param {any} target */
  async function loadRuleIssueTargetDiff(target) {
    const key = ruleIssueTargetKey(target);
    if (!key || ["loading", "loaded"].includes(ruleIssueDiffs[key]?.status)) return;
    if (!shouldShowRuleIssueDiff(target)) return;
    const revision = ruleIssueDiffRevision;
    ruleIssueDiffs = { ...ruleIssueDiffs, [key]: { status: "loading", diff: null } };
    const current = target?.current_block || "";
    const expected = target?.expected_block || "";
    try {
      const diff = await diffRules(
        current,
        $t("rules.managed.inspect_target", { tool: target?.tool_name || target?.tool_id || "" }),
        expected,
        $t("rules.managed.inspect_source"),
      );
      if (revision !== ruleIssueDiffRevision) return;
      ruleIssueDiffs = {
        ...ruleIssueDiffs,
        [key]: { status: "loaded", diff: compactRuleIssueDiffLines(diff.changes) },
      };
    } catch {
      if (revision !== ruleIssueDiffRevision) return;
      ruleIssueDiffs = { ...ruleIssueDiffs, [key]: { status: "failed", diff: null } };
    }
  }

  function toggleRuleIssueDetails() {
    ruleIssueDetailsOpen = !ruleIssueDetailsOpen;
    if (!ruleIssueDetailsOpen) return;
    const first = ruleIssueDetailTargets.find(isRuleIssueTargetExpandable);
    ruleIssueExpandedTargets = new Set(first ? [ruleIssueTargetKey(first)] : []);
  }

  /** @param {any} target */
  function toggleRuleIssueTarget(target) {
    if (!isRuleIssueTargetExpandable(target)) return;
    const key = ruleIssueTargetKey(target);
    const next = new Set(ruleIssueExpandedTargets);
    if (next.has(key)) {
      next.delete(key);
    } else {
      next.add(key);
    }
    ruleIssueExpandedTargets = next;
  }

  /**
   * 规则页三标签共享的注入状态提示文案（用于跨页保持反馈一致）
   * @param {string} msg
   * @param {number} [timeoutMs]
   */
  function showRulesInjectStatus(msg, timeoutMs = 0) {
    rulesInjectStatusMsg = msg;
    if (rulesInjectStatusTimer) {
      clearTimeout(rulesInjectStatusTimer);
      rulesInjectStatusTimer = null;
    }
    if (timeoutMs > 0) {
      rulesInjectStatusTimer = setTimeout(() => {
        rulesInjectStatusMsg = "";
        rulesInjectStatusTimer = null;
      }, timeoutMs);
    }
  }

  let managedStateRequest = 0;
  /** @param {any | null} [run] */
  async function refreshManagedRulesState(run = null) {
    const request = ++managedStateRequest;
    try {
      const state = await trackModulePerformanceRequest(run, "managed-rules-state", () => getManagedRulesState());
      if (request !== managedStateRequest) return;
      managedRulesState = state;
      managedRulesMsg = "";
      invalidateRuleIssueDiffs();
      await logAppEvent({
        level: "debug",
        category: "rules",
        action: "managed_rules_scan",
        result: "ok",
        message: `targets=${managedRulesState?.summary?.managed_targets || 0}`,
      });
    } catch (e) {
      if (request !== managedStateRequest) return;
      managedRulesState = null;
      invalidateRuleIssueDiffs();
      managedRulesMsg = $t("rules.managed.load_failed", { err: e });
      await logAppEvent({
        level: "warn",
        category: "rules",
        action: "managed_rules_scan",
        result: "failed",
        error: String(e),
      });
    }
  }

  /** @param {any} target */
  function targetReasonLabel(target) {
    if (target?.reason === "file_missing" && target?.can_write) {
      return $t("rules.managed.reason.file_missing_create");
    }
    const key = `rules.managed.reason.${target?.reason || "unknown"}`;
    const text = $t(key);
    return text === key ? (target?.reason || "") : text;
  }

  /** @param {(typeof rulesInjectPreview.changes)[number]} item */
  async function toggleInjectDetail(item) {
    const { path, preview } = item;
    if (injectDetail?.path === path) { injectDetail = null; return; }
    const text = preview.expected_block || "";
    injectDetail = { path, text: item.willCreate ? text : "", changes: null };
    if (item.willCreate) return;
    /** @type {any[]} */
    let changes = [];
    try {
      // Compare from disk to the pending block so additions match what will be written.
      const diff = await diffRules(
        preview.current_block || "",
        $t("rules.managed.inspect_target", { tool: item.toolName }),
        text,
        $t("rules.managed.inspect_source"),
      );
      changes = diff?.changes || [];
    } catch { /* An empty result shows the load failure in place. */ }
    if (injectDetail?.path === path) injectDetail = { path, text: "", changes };
  }

  /** @param {HTMLElement} node */
  function revealDetail(node) {
    node.scrollIntoView?.({ block: "nearest" });
  }

  async function compareRuleDraft() {
    if (!activeToolRule?.path) return;
    try {
      const path = activeToolRule.path;
      const { content: disk, identity } = await readRuleContent(path);
      const diff = await diffRules(disk, path, singleToolRuleContent, $t("rules.editor.unsaved"));
      if (path !== activeToolRule?.path) return;
      inspectManagedTarget = { tool_name: path, identity, disk };
      inspectManagedDiff = diff;
    } catch { singleToolRuleMsg = $t("rules.preview.stale"); }
  }

  function closeManagedInspect() {
    inspectManagedTarget = null;
    inspectManagedDiff = null;
  }

  export function refreshModule() {
    if (!refreshing) void refreshRulesPage();
  }

  async function refreshRulesPage() {
    const run = startRulesRun("manual-refresh");
    await onRefresh();
    if (activeToolRule && !activeToolRule.isNewlyCreated && !isSingleToolRuleEditing) {
      await openToolRuleDetail(activeToolRule).catch(() => {});
    }
    try {
      await refreshDefaultRules({ syncGlobalEditor: rulesTab === "global", run });
      markModulePerformance(run, "rules-refresh-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "success");
    } catch {
      markModulePerformance(run, "rules-refresh-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
      finishAndRecordModulePerformanceRun(run, "failed");
    }
  }

  /** @param {any} target */
  async function openLeaveManaged(target) {
    const ruleId = "common_rule";
    leaveManagedContext = {
      ruleId,
      toolIds: [target.tool_id],
      target,
      preview: null,
    };
    const context = leaveManagedContext;
    try {
      context.preview = await previewRuleChange(target.tool_id, target.target_path, "remove");
    } catch {
      context.preview = { blocked: "blocked" };
    }
  }

  function closeLeaveManaged() {
    if (leaveManagedBusy) return;
    leaveManagedContext = null;
  }

  /** @param {boolean} removeManagedBlock */
  async function confirmLeaveManaged(removeManagedBlock) {
    if (!leaveManagedContext?.preview || leaveManagedBusy) return;
    if (removeManagedBlock && (!leaveManagedContext.preview.revision || leaveManagedContext.preview.blocked)) return;
    leaveManagedBusy = true;
    managedRulesMsg = $t("rules.managed.leaving");
    await logAppEvent({
      level: "info",
      category: "rules",
      action: "managed_rules_leave",
      result: "started",
      message: `targets=${leaveManagedContext.toolIds.length} remove=${removeManagedBlock}`,
    });
    try {
      const result = await leaveRuleManagementTargets(
        leaveManagedContext.ruleId,
        leaveManagedContext.toolIds,
        { removeManagedBlock, revision: leaveManagedContext.preview?.revision, expectedPath: leaveManagedContext.target?.target_path },
      );
      managedRulesState = result.state;
      await refreshDefaultRules();
      await loadTools();
      managedRulesMsg = result.failed?.length
        ? $t("rules.managed.leave_partial", { ok: result.succeeded_tool_ids?.length || 0, fail: result.failed.length })
        : $t("rules.managed.leave_ok", { count: result.succeeded_tool_ids?.length || 0 });
      await logAppEvent({
        level: result.failed?.length ? "warn" : "info",
        category: "rules",
        action: "managed_rules_leave",
        result: result.failed?.length ? "partial" : "ok",
        message: `ok=${result.succeeded_tool_ids?.length || 0} fail=${result.failed?.length || 0} remove=${removeManagedBlock}`,
      });
      leaveManagedContext = null;
    } catch (e) {
      managedRulesMsg = $t("rules.managed.leave_failed", { err: e });
      await openLeaveManaged(leaveManagedContext.target);
      if (leaveManagedContext) leaveManagedContext.error = $t("rules.preview.review");
      await logAppEvent({
        level: "error",
        category: "rules",
        action: "managed_rules_leave",
        result: "failed",
        error: String(e),
      });
    } finally {
      leaveManagedBusy = false;
      showTargets = false;
    }
  }

  /**
   * @param {{ syncGlobalEditor?: boolean, initializeMissingBaselines?: boolean, reason?: string, run?: any | null }} [options]
   */
  async function refreshDefaultRules(options = {}) {
    const run = options.run || startRulesRun(options.reason || "entry");
    const ownsRun = !options.run;
    void logAppEvent({ level: "debug", category: "rules", action: "refresh_default_rules", result: "started" });
    try {
      const [rules, rawBaselines] = await Promise.all([
        trackModulePerformanceRequest(run, "default-rule-list", () => listDefaultRules()),
        trackModulePerformanceRequest(run, "rule-baselines", () => getDefaultRuleInjectionBaselines()),
      ]);
      defaultRulesList = rules;

      let baselines = normalizeDefaultRuleBaselines(rawBaselines);
      if (options.initializeMissingBaselines && !hasAnyDefaultRuleBaseline(baselines)) {
        baselines = buildDefaultRuleBaselines(rules);
        await trackModulePerformanceRequest(run, "rule-baselines-write", () => setDefaultRuleInjectionBaselines(baselines));
      }
      defaultRuleBaselines = baselines;

      if (options.syncGlobalEditor) {
        const main = rules.find((/** @type {any} */ x) => x.id === "common_rule");
        const c = main ? main.content : "";
        // Only overwrite textarea if no unsaved edits
        if (commonRuleContent === commonRuleOriginal) {
          commonRuleContent = c;
          commonRuleEditSnapshot = c;
        }
        commonRuleOriginal = c;
      }
      await refreshManagedRulesState(run);
      setModulePerformanceCounters(run, {
        defaultRules: defaultRulesList.length,
        toolRules: readableToolRules.length,
        managedTargets: managedRulesState?.summary?.managed_targets || 0,
      });
      markModulePerformance(run, "rules-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
      if (ownsRun) {
        markModulePerformance(run, "rules-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
        finishAndRecordModulePerformanceRun(run, "success");
      }
      await logAppEvent({
        level: "info",
        category: "rules",
        action: "refresh_default_rules",
        result: "ok",
        message: `rules=${rules.length}`,
      });
    } catch (e) {
      if (ownsRun) {
        markModulePerformance(run, "rules-failed", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
        finishAndRecordModulePerformanceRun(run, "failed");
      }
      await logAppEvent({
        level: "error",
        category: "rules",
        action: "refresh_default_rules",
        result: "failed",
        error: String(e),
      });
      throw e;
    }
  }

  /** @param {any} rule */
  function getRuleTargetIds(rule) {
    return resolveRuleTargetIds(rule, $managedTools.map((/** @type {any} */ tool) => tool.id));
  }

  /** @param {any[]} rules */
  function getMergedRuleTargetIds(rules) {
    return resolveMergedRuleTargetIds(rules, $managedTools.map((/** @type {any} */ tool) => tool.id));
  }

  /** @param {string} toolId */
  function formatToolLabel(toolId) {
    return getToolName(toolId, $managedTools) || toolId;
  }

  /** @param {string} toolId */
  async function selectTool(toolId) {
    if (toolId === currentToolId || !(await leaveToolRuleDraft())) return;
    const run = startRulesRun("tool-switch");
    activeToolId.set(toolId);
    markModulePerformance(run, "rules-tool-ready", { role: MODULE_PERFORMANCE_ROLE_INTERACTIVE });
    markModulePerformance(run, "rules-tool-complete", { role: MODULE_PERFORMANCE_ROLE_BACKGROUND_COMPLETE });
    finishAndRecordModulePerformanceRun(run, "success");
  }

  /** @param {Array<{ toolId: string, path: string, preview: any }>} changes */
  async function injectToTools(changes) {
    let ok = 0, fail = 0;
    /** @type {string[]} */
    const succeeded = [];
    /** @type {string[]} */
    const failed = [];
    for (const { toolId, path, preview } of changes) {
      try {
        await logAppEvent({
          level: "info",
          category: "rules",
          action: "inject_default_rules",
          result: "started",
          toolId,
          targetRole: "tool_rule",
        });
        await injectDefaultRules(toolId, path, preview.revision);
        await logAppEvent({
          level: "info",
          category: "rules",
          action: "inject_default_rules",
          result: "ok",
          toolId,
          targetRole: "tool_rule",
        });
        ok += preview.tools.length;
        succeeded.push(...preview.tools);
      } catch (e) {
        await logAppEvent({
          level: "error",
          category: "rules",
          action: "inject_default_rules",
          result: "failed",
          toolId,
          targetRole: "tool_rule",
          error: String(e),
        });
        fail += preview.tools.length;
        failed.push(...preview.tools);
      }
    }
    return { ok, fail, succeeded, failed };
  }

  /**
   * @param {string} toolId
   */
  function findManagedRuleTarget(toolId) {
    return (managedRulesState?.targets || []).find((/** @type {any} */ target) => String(target.tool_id) === String(toolId));
  }

  /** @param {any[]} targets */
  async function openRulesInjectPreview(targets) {
    const changes = /** @type {typeof rulesInjectPreview.changes} */ ([]);
    const exceptions = [];
    for (const target of targets) {
      const toolId = ruleIssueTargetKey(target);
      const path = target.target_path;
      const toolName = formatToolLabel(toolId);
      const dismissKey = ruleIssueDismissalKey(toolId, target.reason || "unconfigured_target", path);
      if (!path) {
        exceptions.push({
          toolId,
          toolName,
          path: "",
          reason: $t("rules.inject.preview_error_unconfigured"),
          dismissKey,
        });
        continue;
      }
      if (isRuleIssueException(target)) {
        const reason = target.classification === "unresolved"
          ? targetDetailText(target)
          : $t("rules.inject.preview_error_readonly");
        exceptions.push({ toolId, toolName, path, reason, dismissKey });
        continue;
      }
      if (changes.some((c) => c.preview.tools.includes(toolId))) continue;
      try {
        const preview = await previewRuleChange(toolId, path, "inject");
        if (preview.blocked || !preview.revision) {
          exceptions.push({ toolId, toolName, path, reason: $t("rules.preview." + (preview.blocked || "blocked")), dismissKey });
          continue;
        }
        changes.push({
          toolId, toolName: preview.tools.map(formatToolLabel).join(" / "), path,
          willCreate: preview.missing ?? (target.reason === "file_missing"),
          preview, selected: !preview.warnings?.length,
        });
      } catch {
        exceptions.push({ toolId, toolName, path, reason: $t("rules.preview.blocked"), dismissKey });
      }
    }
    injectDetail = null;
    rulesInjectPreview = {
      changes,
      exceptions,
    };
    showRulesInjectPreview = true;
  }

  let selectedInjectToolCount = $derived(
    rulesInjectPreview.changes.filter((item) => item.selected).flatMap((item) => item.preview.tools).length,
  );

  /** @param {string} key @param {"file" | "tool"} unit @param {number} count */
  function injectCountText(key, unit, count) {
    return $t(`${key}_${count === 1 ? `one_${unit}` : `${unit}s`}`, { count });
  }

  /** Keep the file name visible when a long directory is shortened. @param {string} path */
  function splitFilePath(path) {
    const text = formatPath(path);
    const at = text.lastIndexOf("/");
    return { dir: text.slice(0, Math.max(at, 0)), name: text.slice(Math.max(at, 0)) };
  }

  function closeRulesInjectPreview() {
    if (rulesInjectPreviewBusy) return;
    showRulesInjectPreview = false;
  }

  async function confirmRulesInjectPreview() {
    if (rulesInjectPreviewBusy) return;
    const selected = rulesInjectPreview.changes.filter((item) => item.selected);
    const targetIds = selected.flatMap((item) => item.preview.tools);
    if (!targetIds.length && (rulesInjectPreview.changes.length || !rulesInjectPreview.exceptions.length)) return;
    const hadPreviewExceptions = rulesInjectPreview.exceptions.length > 0;
    rulesInjectPreviewBusy = true;
    managedRulesBusy = true;
    managedRulesMsg = "";
    try {
      await logAppEvent({
        level: "info",
        category: "rules",
        action: "rules_inject_preview_confirm",
        result: "started",
        message: `targets=${targetIds.length}`,
      });
      showRulesInjectStatus($t("rules.inject.injecting_linked"));
      commonRuleMsg = "";
      customRuleMsg = "";
      const commonWasPending = commonRulePendingInject;
      const { ok, fail, succeeded } = await injectToTools(selected);
      const succeededSet = new Set(succeeded.map(String));
      const previewTargetsCovered = targetIds.every((toolId) => succeededSet.has(String(toolId)));
      await loadTools();
      if (succeeded.length > 0) {
        await persistCustomInjectedBaselinesForTargets(succeeded);
        const commonTargetsCovered = (!commonWasPending || previewTargetsCovered) && selected.length === rulesInjectPreview.changes.length;
        if (commonTargetsCovered && shouldPersistCommonBaselineAfterCustomInject(succeeded)) {
          const withCommon = persistInjectedBaselinesState(defaultRulesList, defaultRuleBaselines, {
            includeCommon: true,
            includeCustom: false,
          });
          await setDefaultRuleInjectionBaselines(withCommon);
          defaultRuleBaselines = withCommon;
        }
      }
      if (previewTargetsCovered && hadPreviewExceptions) {
        const nextDismissed = new Set(dismissedRuleIssueTargetKeys);
        for (const item of rulesInjectPreview.exceptions) {
          if (item.dismissKey) nextDismissed.add(item.dismissKey);
        }
        dismissedRuleIssueTargetKeys = nextDismissed;
      }
      await refreshDefaultRules({ syncGlobalEditor: rulesTab === "global" });
      const resultMessage = targetIds.length === 0
        ? $t("rules.inject.result_acknowledged")
        : buildLinkedInjectResultMessage(ok, fail);
      showRulesInjectStatus(fail ? resultMessage + " " + $t("rules.preview.review") : resultMessage, 4000);
      showRulesInjectPreview = false;
      isCommonRuleEditing = false;
      commonRuleEditSnapshot = commonRuleContent;
    } catch (e) {
      showRulesInjectStatus($t("rules.inject.result_failed", { err: e }), 4000);
      await logAppEvent({
        level: "error",
        category: "rules",
        action: "rules_inject_preview_confirm",
        result: "failed",
        error: String(e),
      });
    } finally {
      rulesInjectPreviewBusy = false;
      managedRulesBusy = false;
    }
  }

  /**
   * Legacy custom-rule helpers are retained for old local data compatibility.
   * @param {number} ok
   * @param {number} fail
   */
  /** @param {any} rule */
  function buildDefaultRuleTargetBadges(rule) {
    const tools = $managedTools;
    if (!tools.length) return [];
    const injectTo = Array.isArray(rule?.inject_to) ? rule.inject_to.map(String) : [];
    const allTargets = injectTo.length === 0;
    return tools.map((/** @type {any} */ tool) => {
      const inScope = allTargets || injectTo.includes(tool.id);
      if (inScope) {
        return { label: tool.name, status: "installed", toolId: tool.id, hideKindIcon: true };
      }
      return { label: tool.name, status: "available", toolId: tool.id };
    });
  }

  /** @param {any} item @param {string} query */
  function matchSearch(item, query) {
    if (!query) return true;
    const q = query.toLowerCase();
    const name = (item.name || item.label || item.key || "").toLowerCase();
    const displayName = (item.display_name || item.displayName || "").toLowerCase();
    const desc = (item.description || "").toLowerCase();
    const content = item.content != null ? String(item.content).toLowerCase() : "";
    return name.includes(q) || displayName.includes(q) || desc.includes(q) || content.includes(q);
  }

  /** @param {number} ok @param {number} fail */
  function buildLinkedInjectResultMessage(ok, fail) {
    if (fail === 0) return $t("rules.inject.result_ok_linked", { ok });
    return $t("rules.inject.result_partial_linked", { ok, fail });
  }

  /** @param {any[]} rules */
  function getCustomPendingRuleIds(rules) {
    return resolveCustomPendingRuleIds(
      rules,
      defaultRuleBaselines,
      $managedTools.map((/** @type {any} */ tool) => tool.id),
    );
  }

  /**
   * @param {string} ruleId
   * @param {any} [rule]
   */
  function getStoredOrCurrentPendingTargetIds(ruleId, rule = null) {
    return resolveStoredOrCurrentPendingTargetIds(
      ruleId,
      rule,
      defaultRuleBaselines,
      $managedTools.map((/** @type {any} */ tool) => tool.id),
    );
  }

  /**
   * @param {string} ruleId
   * @param {string[]} targetIds
   */
  async function markCustomRulePendingTargets(ruleId, targetIds) {
    const baselines = markCustomRulePendingTargetsState(defaultRuleBaselines, ruleId, targetIds);
    await setDefaultRuleInjectionBaselines(baselines);
    defaultRuleBaselines = baselines;
  }

  /**
   * @param {string[]} targetIds
   */
  async function persistCustomInjectedBaselinesForTargets(targetIds) {
    const baselines = persistCustomInjectedBaselinesForTargetsState(
      defaultRulesList,
      defaultRuleBaselines,
      $managedTools.map((/** @type {any} */ tool) => tool.id),
      targetIds,
    );
    await setDefaultRuleInjectionBaselines(baselines);
    defaultRuleBaselines = baselines;
  }

  function getCurrentCustomPendingTargetIds() {
    return resolveCurrentCustomPendingTargetIds(
      defaultRulesList,
      defaultRuleBaselines,
      $managedTools.map((/** @type {any} */ tool) => tool.id),
    );
  }

  /**
   * @param {"save"|"delete"|"batch"} action
   * @param {string[]} targetIds
   */
  function openCustomInjectConfirm(action, targetIds) {
    void action;
    void targetIds;
  }

  /**
   * Legacy custom-rule injection state can only clear global status after a successful target write.
   * @param {string[]} succeeded
   */
  function shouldPersistCommonBaselineAfterCustomInject(succeeded) {
    return succeeded.length > 0;
  }

  let commonRulePendingInject = $derived.by(() => {
    if (commonRuleContent !== commonRuleOriginal) return false;
    const rule = defaultRulesList.find((/** @type {any} */ item) => item.id === "common_rule");
    if (!rule) return Boolean(defaultRuleBaselines.common_rule);
    return !defaultRuleBaselineMatches(
      rule,
      defaultRuleBaselines.common_rule,
      $managedTools.map((/** @type {any} */ tool) => tool.id),
    );
  });
  let customPendingRuleIds = $derived.by(() => getCustomPendingRuleIds(defaultRulesList));
  let customPendingRuleIdSet = $derived.by(() => new Set(customPendingRuleIds));
  /** @param {any} tool */
  function toolHasWritableGlobalRuleFile(tool) {
    return (tool?.capabilities || []).some((/** @type {any} */ capability) => isInjectableGlobalRuleFileCapability(tool, capability));
  }
  let injectableRuleToolIds = $derived.by(() => {
    const ids = new Set();
    for (const target of managedRulesState?.targets || []) {
      if (target?.target_path && target?.can_write) {
        ids.add(String(target.tool_id));
      }
    }
    for (const tool of $managedTools) {
      if (toolHasWritableGlobalRuleFile(tool)) {
        ids.add(String(tool.id));
      }
    }
    return ids;
  });
  /** @param {string} toolId */
  function isInjectableRuleTool(toolId) {
    return injectableRuleToolIds.has(String(toolId));
  }

  $effect(() => {
    if (ruleIssueVisible) {
      if (!ruleIssueWasVisible) {
        ruleIssueWasVisible = true;
      }
      return;
    }
    if (ruleIssueWasVisible) {
      ruleIssueDetailsOpen = false;
      ruleIssueExpandedTargets = new Set();
      invalidateRuleIssueDiffs();
      ruleIssueWasVisible = false;
    }
  });

  $effect(() => {
    if (!ruleIssueDetailsOpen) return;
    const expandedTargetsMissingDiff = ruleIssueDetailTargets.filter((/** @type {any} */ target) => {
      const key = ruleIssueTargetKey(target);
      return key && ruleIssueExpandedTargets.has(key) && shouldShowRuleIssueDiff(target) && !ruleIssueDiffs[key];
    });
    if (expandedTargetsMissingDiff.length > 0) {
      void Promise.all(expandedTargetsMissingDiff.map((/** @type {any} */ target) => loadRuleIssueTargetDiff(target)));
    }
  });

  async function applyRuleIssueToTools() {
    if (ruleIssueApplyDisabled) return;
    const requested = new Set(ruleIssueDetailTargets.map(ruleIssueTargetKey));
    managedRulesBusy = true;
    try {
      await refreshManagedRulesState();
      const remaining = ruleIssueDetailTargets.filter((target) => requested.has(ruleIssueTargetKey(target)));
      if (remaining.length) await openRulesInjectPreview(remaining);
    } finally {
      managedRulesBusy = false;
    }
  }

  let visualInjectPreviewOpened = $state(false);
  $effect(() => {
    if (visualInjectPreviewOpened) return;
    if (visualRulesState !== "inject-confirm") return;
    if ($managedTools.length === 0) return;
    visualInjectPreviewOpened = true;
    const tools = $managedTools;
    void getInjectionTargets().then((paths) => openRulesInjectPreview(
      tools.map((/** @type {any} */ tool) => ({ tool_id: tool.id, target_path: paths[tool.id] })),
    ));
  });

  $effect(() => {
    if (rulesTab === "global") {
      untrack(() => {
        refreshDefaultRules({
          syncGlobalEditor: true,
          initializeMissingBaselines: true,
          reason: "entry",
        }).catch(() => {});
      });
    }
  });

  async function saveCommonRule() {
    commonRuleSaving = true;
    try {
      await saveDefaultRule({ id: "common_rule", name: $t("rules.global.title"), content: commonRuleContent, inject_to: [] }, commonRuleEditSnapshot);
      await logAppEvent({
        level: "info",
        category: "rules",
        action: "global_rule_save",
        result: "ok",
      });
      commonRuleOriginal = commonRuleContent;
      commonRuleEditSnapshot = commonRuleContent;
      isCommonRuleEditing = false;
      dismissedRuleIssueTargetKeys = new Set();
      await refreshDefaultRules();
    } catch (e) {
      await logAppEvent({
        level: "error",
        category: "rules",
        action: "global_rule_save",
        result: "failed",
        error: String(e),
      });
      commonRuleMsg = String(e) === "configuration_changed" ? $t("rules.msg.source_changed") : $t("global.msg.save_failed", { err: e });
    }
    finally { commonRuleSaving = false; }
  }
  // New/Edit rule
  function openNewRule() {
    editingDefaultRule = null;
    ruleEditorName = "";
    ruleEditorContent = "";
    ruleEditorTargets = $managedTools.map((/** @type {any} */ t) => t.id);
    crmEditSnapshot = { name: "", content: "", targets: [...ruleEditorTargets] };
    ruleEditorMdPreview = true;
    isCrmContentEditing = true;
    ruleEditorTargetsTouched = false;
    showRuleEditor = true;
  }
  /** @param {any} rule */
  function editDefaultRule(rule) {
    editingDefaultRule = rule;
    ruleEditorName = rule.name;
    ruleEditorContent = rule.content;
    const to = rule.inject_to;
    if (to && to.length > 0) {
      ruleEditorTargets = [...new Set(to.map(String))];
    } else {
      ruleEditorTargets = $managedTools.map((/** @type {any} */ t) => t.id);
    }
    ruleEditorMdPreview = true;
    isCrmContentEditing = false;
    crmEditSnapshot = { name: rule.name, content: rule.content, targets: [...ruleEditorTargets] };
    ruleEditorTargetsTouched = false;
    showRuleEditor = true;
  }
  function closeRuleEditor() {
    isCrmContentEditing = false;
    ruleEditorTargetsTouched = false;
    showRuleEditor = false;
  }
  function enterCrmContentEdit() {
    crmEditSnapshot = { name: ruleEditorName, content: ruleEditorContent, targets: [...ruleEditorTargets] };
    ruleEditorTargetsTouched = false;
    isCrmContentEditing = true;
  }
  function cancelCrmContentEdit() {
    if (!editingDefaultRule) {
      closeRuleEditor();
      return;
    }
    ruleEditorName = crmEditSnapshot.name;
    ruleEditorContent = crmEditSnapshot.content;
    ruleEditorTargets = [...crmEditSnapshot.targets];
    ruleEditorTargetsTouched = false;
    isCrmContentEditing = false;
  }
  function deleteRuleEditorRule() {
    const id = editingDefaultRule?.id;
    if (!id) return;
    closeRuleEditor();
    deleteRule(id);
  }
  /** @param {string} toolId */
  function toggleRuleTarget(toolId) {
    ruleEditorTargetsTouched = true;
    if (ruleEditorTargets.includes(toolId)) {
      ruleEditorTargets = ruleEditorTargets.filter(t => t !== toolId);
    } else {
      ruleEditorTargets = [...ruleEditorTargets, toolId];
    }
  }
  function toggleRuleEditorTargetSelectAll() {
    const tools = $managedTools;
    if (tools.length === 0) return;
    ruleEditorTargetsTouched = true;
    if (ruleEditorAllTargetsSelected) {
      ruleEditorTargets = [];
    } else {
      ruleEditorTargets = [...new Set(tools.map((/** @type {any} */ t) => t.id))];
    }
  }
  /** 全选 → 保存为 inject_to: []，否则为显式 id；无工具时允许空 */
  function getRuleEditorInjectToForSave() {
    const tools = $managedTools;
    const allIds = tools.map((/** @type {any} */ t) => t.id);
    const set = new Set(ruleEditorTargets);
    // Existing rules may still target tools that are currently not managed/detected.
    const hiddenTargetIds = ruleEditorTargets.filter((id) => !allIds.includes(id));
    if (allIds.length === 0) {
      return { ok: true, injectTo: [...new Set(ruleEditorTargets)] };
    }
    const allSelected = allIds.length === ruleEditorTargets.length && allIds.every((id) => set.has(id));
    const visibleSelected = allIds.filter((id) => set.has(id));
    if (allSelected && hiddenTargetIds.length === 0) return { ok: true, injectTo: [] };
    const preservedHiddenTargetIds = ruleEditorTargetsTouched ? [] : hiddenTargetIds;
    const injectTo = [...new Set([...visibleSelected, ...preservedHiddenTargetIds])];
    if (injectTo.length === 0) return { ok: false, injectTo: [] };
    return { ok: true, injectTo };
  }
  async function finalizeRuleEditorSave() {
    if (!ruleEditorName.trim()) return;
    const payload = getRuleEditorInjectToForSave();
    if (!payload.ok) return;
    ruleEditorSaving = true;
    try {
      /** @type {any} */
      const edRule = editingDefaultRule;
      const id = edRule?.id || `rule_${Date.now()}`;
      const savedRule = {
        id,
        name: ruleEditorName.trim(),
        content: ruleEditorContent,
        inject_to: payload.injectTo,
        managed_targets: payload.injectTo.length === 0
          ? $managedTools.map((/** @type {any} */ tool) => tool.id)
          : payload.injectTo,
      };
      await saveDefaultRule(savedRule);
      await logAppEvent({
        level: "info",
        category: "rules",
        action: edRule ? "custom_rule_update" : "custom_rule_create",
        result: "ok",
        message: `targets=${payload.injectTo.length === 0 ? "all" : payload.injectTo.length}`,
      });
      closeRuleEditor();
      await refreshDefaultRules();
      const main = defaultRulesList.find((/** @type {any} */ x) => x.id === "common_rule");
      const mainContent = main ? main.content : "";
      if (commonRuleContent === commonRuleOriginal) {
        commonRuleContent = mainContent;
        commonRuleOriginal = mainContent;
      }
      const pendingTargets = getMergedRuleTargetIds([edRule, savedRule].filter(Boolean));
      await markCustomRulePendingTargets(id, pendingTargets);
      openCustomInjectConfirm("save", pendingTargets);
    } catch (e) {
      await logAppEvent({
        level: "error",
        category: "rules",
        action: editingDefaultRule ? "custom_rule_update" : "custom_rule_create",
        result: "failed",
        error: String(e),
      });
      console.error("save rule failed:", e);
    }
    finally { ruleEditorSaving = false; }
  }

  async function saveRuleEditor() {
    if (!canSaveRuleEditor) return;
    await finalizeRuleEditorSave();
  }
  /** @param {string} ruleId */
  async function deleteRule(ruleId) {
    const removed = defaultRulesList.find((/** @type {any} */ r) => r.id === ruleId);
    try {
      await deleteDefaultRule(ruleId);
      await logAppEvent({
        level: "info",
        category: "rules",
        action: "custom_rule_delete",
        result: "ok",
      });
      defaultRulesList = defaultRulesList.filter(r => r.id !== ruleId);
      if (ruleId === "common_rule") { commonRuleContent = ""; commonRuleOriginal = ""; }
      await refreshDefaultRules();
      if (removed && ruleId !== "common_rule") {
        const pendingTargets = getRuleTargetIds(removed);
        await markCustomRulePendingTargets(ruleId, pendingTargets);
        openCustomInjectConfirm("delete", pendingTargets);
      }
    } catch (e) {
      await logAppEvent({
        level: "error",
        category: "rules",
        action: "custom_rule_delete",
        result: "failed",
        error: String(e),
      });
      console.error("delete rule failed:", e);
    }
  }

  // Additional rules: all except common_rule
  let additionalRules = $derived(defaultRulesList.filter((/** @type {any} */ r) => r.id !== "common_rule"));
  let filteredAdditionalRules = $derived.by(() =>
    globalSearchQuery.trim() ? additionalRules.filter((/** @type {any} */ r) => matchSearch(r, globalSearchQuery)) : additionalRules
  );


</script>

        <div class="view-panel">
          <div class="view-fixed-header" class:view-fixed-header--search-popover={searchOpen && rulesTab === "tool"}>
            <div
              class="view-header management-header-row"
              class:management-header-row--search-open={searchOpen}
              data-tauri-drag-region
            >
              <h2 class="management-header-title" data-tauri-drag-region>{$t("rules.title")}</h2>
              <div use:slidingPill class="content-tabs" aria-label={$t("rules.title")}>
                <button
                  type="button"
                  class="content-tab"
                  class:active={rulesTab === "global"}
                  aria-current={rulesTab === "global" ? "page" : undefined}
                  onclick={async () => { if (await leaveToolRuleDraft()) setRulesTab("global"); }}
                >{$t("rules.tab.global")}</button>
                <button
                  type="button"
                  class="content-tab"
                  class:active={rulesTab === "tool"}
                  aria-current={rulesTab === "tool" ? "page" : undefined}
                  onclick={() => { setRulesTab("tool"); }}
                >{$t("rules.tab.tool")}</button>
              </div>
              <div class="header-actions management-header-actions">
                {#if searchOpen}
                  <div class="workspace-search-anchor" bind:this={toolRuleSearchAnchor}>
                    <div class="search-input-wrap">
                      <span class="search-input-wrap__icon" aria-hidden="true"><Search size={13} strokeWidth={1.8} /></span>
                      <input
                        bind:this={ruleSearchInput}
                        class="search-input" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"
                        type="text"
                        placeholder={rulesTab === "tool"
                          ? $t("file_workspace_search.placeholder_tree")
                          : (rulesTab === "global" ? $t("file_workspace_search.placeholder_current_content") : $t("global.search.placeholder"))}
                        bind:value={globalSearchQuery}
                        onpointerdown={() => { if (rulesTab === "tool") toolRuleSearchResultsOpen = true; }}
                        onfocus={() => { if (rulesTab === "tool") toolRuleSearchResultsOpen = true; }}
                        oninput={() => { if (rulesTab === "tool") toolRuleSearchResultsOpen = true; }}
                      />
                      {#if showCommonRuleSearchControls}
                        <span class="search-match-count">
                          {commonRuleSearchMatchCount > 0 ? `${commonRuleSearchMatchIndex + 1}/${commonRuleSearchMatchCount}` : "0/0"}
                        </span>
                        <button
                          class="icon-btn-tiny search-nav-btn"
                          onclick={() => moveCommonRuleContentSearch("previous")}
                          disabled={commonRuleSearchMatchCount <= 0}
                          aria-label={$t("editor.search.previous")}
                        >
                          <ChevronUp size={13} strokeWidth={1.8} />
                        </button>
                        <button
                          class="icon-btn-tiny search-nav-btn"
                          onclick={() => moveCommonRuleContentSearch("next")}
                          disabled={commonRuleSearchMatchCount <= 0}
                          aria-label={$t("editor.search.next")}
                        >
                          <ChevronDown size={13} strokeWidth={1.8} />
                        </button>
                      {/if}
                      <button class="icon-btn-tiny" onclick={() => { searchOpen = false; globalSearchQuery = ""; toolRuleSearchResultsOpen = false; }} aria-label={$t("global.search.close")}>
                        <X size={12} strokeWidth={1.8} />
                      </button>
                    </div>
                    <FileWorkspaceSearchResults
                      query={globalSearchQuery}
                      groups={toolRuleSearchGroups}
                      visible={canShowToolRuleSearchResults}
                      dismissRoot={toolRuleSearchAnchor}
                      onActivate={activateToolRuleSearchResult}
                      onDismiss={() => (toolRuleSearchResultsOpen = false)}
                    />
                  </div>
                {:else}
                  <button
                    type="button"
                    class="refresh-btn"
                    onclick={() => (searchOpen = true)}
                    aria-label={$t("global.search.title")}
                  >
                    <Search size={14} strokeWidth={1.8} />
                  </button>
                {/if}
                {#if rulesTab === "tool" && toolRuleCreateOptions.length > 0}
                  <Tooltip label={$t("rules.tool.create_rule_file")} placement="bottom-end" maxWidth="240px">
                    <button
                      type="button"
                      class="refresh-btn"
                      onclick={openToolRuleCreate}
                      disabled={isSingleToolRuleEditing || ruleCreateDialogOpen}
                      aria-label={$t("rules.tool.create_rule_file")}
                    >
                      <Plus size={14} strokeWidth={1.8} />
                    </button>
                  </Tooltip>
                {/if}
                <button
                  type="button"
                  class="refresh-btn"
                  onclick={refreshRulesPage}
                  disabled={refreshing}
                  aria-label={$t("global.action.refresh")}
                >
                  <RefreshCw size={14} strokeWidth={1.8} class={refreshing ? "spin" : ""} />
                </button>
              </div>
            </div>
          </div>
          {#if rulesTab === "tool" || ruleStatusBandVisible}
            <div class="view-pinned-toolbar rules-pinned-toolbar">
              {#if rulesTab === "tool"}
                <ProtectedToolSelector
                  tools={$managedTools}
                  activeToolId={currentToolId}
                  ariaLabel={$t("rules.title")}
                  onSelect={selectTool}
                />
              {/if}
              {#if ruleStatusBandVisible}
                <div class="rules-status-band">
                  {#if ruleIssueVisible}
                    <div class="managed-state-inline pending-inject-inline--band rule-issue-band" data-locate="rule-issues">
                      <div class="managed-state-inline__top">
                        <div class="pending-inject-inline__left">
                          <div class="pending-inject-hint managed-state-hint">
                            <AlertTriangle size={14} />
                            {#if ruleIssues.changes.length}
                              <span>{$t(ruleIssues.changes.length === 1 ? "rules.issue.summary_one_tool" : "rules.issue.summary_tools", { count: ruleIssues.changes.length })}</span>
                            {/if}
                            {#if ruleIssues.creates.length}
                              <span>{$t(ruleIssues.creates.length === 1 ? "rules.issue.create_one_tool" : "rules.issue.create_tools", { count: ruleIssues.creates.length })}</span>
                            {/if}
                            {#if ruleIssues.exceptions.length}
                              <span>{$t(ruleIssues.exceptions.length === 1 ? "rules.issue.attention_one_tool" : "rules.issue.attention_tools", { count: ruleIssues.exceptions.length })}</span>
                            {/if}
                          </div>
                        </div>
                        <div class="pending-inject-inline__actions">
                          <button
                            type="button"
                            class="btn btn-secondary btn-sm pending-inject-inline__btn"
                            onclick={toggleRuleIssueDetails}
                            aria-expanded={ruleIssueDetailsOpen}
                          >
                            <Eye size={14} strokeWidth={1.8} />
                            <span>{$t(ruleIssueDetailsOpen ? "rules.issue.hide_details" : "rules.issue.view_details")}</span>
                          </button>
                          <button
                            type="button"
                            class="btn btn-primary btn-sm pending-inject-inline__btn"
                            onclick={applyRuleIssueToTools}
                            disabled={ruleIssueApplyDisabled}
                          >
                            <Check size={14} />
                            <span>{$t("rules.issue.inject")}</span>
                          </button>
                        </div>
                      </div>
                      {#if ruleIssueDetailsOpen}
                        <div class="rule-issue-details">
                          {#each ruleIssueDetailTargets as target}
                            {@const targetExpandable = isRuleIssueTargetExpandable(target)}
                            <div class="rule-issue-target">
                              <button
                                type="button"
                                class="rule-issue-target__header"
                                class:rule-issue-target__header--open={targetExpandable && isRuleIssueTargetExpanded(target)}
                                class:rule-issue-target__header--static={!targetExpandable}
                                onclick={() => toggleRuleIssueTarget(target)}
                                aria-expanded={targetExpandable ? isRuleIssueTargetExpanded(target) : undefined}
                              >
                                <span
                                  class="rule-issue-target__chevron"
                                  class:rule-issue-target__chevron--open={targetExpandable && isRuleIssueTargetExpanded(target)}
                                  class:rule-issue-target__chevron--placeholder={!targetExpandable}
                                >
                                  {#if targetExpandable}
                                    <ChevronRight size={14} />
                                  {/if}
                                </span>
                                <span class="rule-issue-target__name">{target.tool_name || target.tool_id}</span>
                                <span class="rule-issue-target__reason">{targetReasonLabel(target)}</span>
                                {#if target.target_path}
                                  <span class="rule-issue-target__path">{formatPath(target.target_path)}</span>
                                {/if}
                              </button>
                              {#if targetExpandable && isRuleIssueTargetExpanded(target)}
                                <div class="rule-issue-target__body">
                                  {#if shouldShowRuleIssueDiff(target)}
                                    {@const diffEntry = getRuleIssueDiffEntry(target)}
                                    {#if diffEntry?.status === "loaded" || diffEntry?.status === "failed"}
                                      <div class="diff-content rule-issue-diff-content">
                                        {#if diffEntry.status === "failed"}
                                          <div class="rule-issue-diff-empty">{$t("rules.issue.diff_failed")}</div>
                                        {:else if diffEntry.diff.length}
                                          <div class="diff-lines rule-issue-diff-lines">
                                            {#each diffEntry.diff as line}
                                              <div class="diff-line {line.tag}" class:diff-fold={line.tag === "fold"}>
                                                <span class="diff-sign">{line.tag === "delete" ? "-" : line.tag === "insert" ? "+" : line.tag === "fold" ? "" : " "}</span>
                                                <span class="diff-text">{line.content}</span>
                                              </div>
                                            {/each}
                                          </div>
                                        {:else}
                                          <div class="rule-issue-diff-empty">{$t("rules.issue.diff_empty")}</div>
                                        {/if}
                                      </div>
                                    {:else}
                                      <div class="rule-issue-diff-empty">{$t("common.loading")}</div>
                                    {/if}
                                  {:else}
                                    <div class="rule-issue-detail-text">{targetDetailText(target)}</div>
                                  {/if}
                                </div>
                              {/if}
                            </div>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  {/if}
                  {#if rulesInjectStatusMsg}
                    <div class="inject-msg inject-msg--band">{rulesInjectStatusMsg}</div>
                  {/if}
                  {#if managedRulesMsg}
                    <div class="inject-msg inject-msg--band">{managedRulesMsg}</div>
                  {/if}
                </div>
              {/if}
            </div>
          {/if}
          <div class="view-scroll-content rules-scroll-content">
            <div class="management-content-shell rules-content-shell">
              <ModulePerformanceBar moduleId="rules" />

              {#if rulesTab === "global"}
                <!-- Global Rules: single editor -->
                <div class="common-rule-card">
                  {#if commonRuleMsg}
                    <div class="inject-msg">{commonRuleMsg}</div>
                  {/if}

                  <FileViewerShell
                    title={$t("rules.global.title")}
                    subtitle={$t("rules.global.desc")}
                    subtitleMonospace={false}
                    modeLabel={isCommonRuleEditing ? $t("rules.editor.editing") : ""}
                  >
                    {#snippet actions()}
                      {#if isCommonRuleEditing}
                        <span class="file-viewer-inline-status">
                          {#if isCommonRuleDirty}{$t("rules.editor.unsaved")} · {/if}{$t("rules.editor.lines", { count: commonRuleLineCount })}
                        </span>
                        <button type="button" class="file-viewer-btn" onclick={cancelCommonRuleEdit} disabled={commonRuleSaving}>
                          {$t("rules.editor.cancel")}
                        </button>
                        <button type="button" class="file-viewer-primary-btn" onclick={saveCommonRule} disabled={commonRuleSaving || !isCommonRuleDirty}>
                          {commonRuleSaving ? $t("rules.global.saving") : $t("rules.global.save")}
                        </button>
                      {:else}
                        <SourceReadModeToggle
                          bind:preview={commonRuleMdPreview}
                          editing={isCommonRuleEditing}
                          sourceLabel={$t("rules.editor.mode_src")}
                          readLabel={$t("rules.editor.mode_read")}
                        />
                        {#if managedRulesState && defaultRulesList.some((item) => item.id === "common_rule")}
                          <button class="file-viewer-btn" type="button" onclick={() => showTargets = true}>
                            {$t("rules.preview.targets")}
                          </button>
                        {/if}
                        <button
                          type="button"
                          class="file-viewer-btn"
                          onclick={() => {
                            commonRuleEditSnapshot = commonRuleContent;
                            isCommonRuleEditing = true;
                          }}
                        >
                          <Pencil size={14} strokeWidth={1.8} /> {$t("rules.editor.edit")}
                        </button>
                      {/if}
                    {/snippet}

                    <ContentEditor
                      bind:value={commonRuleContent}
                      bind:preview={commonRuleMdPreview}
                      originalValue={commonRuleOriginal}
                      editing={isCommonRuleEditing}
                      markdown={isCommonRuleMarkdown}
                      filename="common-rule.md"
                      placeholder={$t("rules.global.placeholder")}
                      emptyPreviewLabel={$t("rules.global.empty")}
                      fill={true}
                      minHeight="0"
                      sourceLabel={$t("rules.editor.mode_src")}
                      readLabel={$t("rules.editor.mode_read")}
                      editLabel={$t("rules.editor.edit")}
                      cancelLabel={$t("rules.editor.cancel")}
                      saveLabel={$t("rules.global.save")}
                      savingLabel={$t("rules.global.saving")}
                      unsavedLabel={$t("rules.editor.unsaved")}
                      saving={commonRuleSaving}
                      showModeToggle={false}
                      showActions={false}
                      showFooter={false}
                      framed={false}
                      formatLineLabel={(/** @type {number} */ count) => $t("rules.editor.lines", { count })}
                      onEdit={() => {
                        commonRuleEditSnapshot = commonRuleContent;
                        isCommonRuleEditing = true;
                      }}
                      onCancel={cancelCommonRuleEdit}
                      onSave={saveCommonRule}
                      externalSearchQuery={commonRuleExternalSearchQuery}
                      externalSearchMatchIndex={commonRuleSearchMatchIndex}
                      externalSearchVersion={commonRuleSearchVersion}
                    />
                  </FileViewerShell>
                </div>
              {:else if rulesTab === "custom"}
              <!-- Custom rules -->
              <div class="custom-rules-section">
                {#if customRuleMsg}
                  <div class="inject-msg">{customRuleMsg}</div>
                {/if}
                {#if showRuleEditor}
                  <div class="custom-rule-detail">
                    <FileViewerShell
                      variant="collection-detail"
                      title={ruleEditorName.trim() || $t("settings.rules.name_placeholder")}
                      modeLabel={!isCreatingCustomRule && isCrmContentEditing ? $t("rules.editor.editing") : ""}
                      backLabel={$t("settings.rules.back_to_list")}
                      backDisabled={ruleEditorSaving}
                      onBack={closeRuleEditor}
                    >
                      {#snippet titleContent()}
                        {#if !editingDefaultRule || isCrmContentEditing}
                          <input
                            class="text-field file-viewer-title-input"
                            bind:value={ruleEditorName}
                            placeholder={$t("settings.rules.name_placeholder")}
                            aria-label={$t("settings.rules.label_name")}
                          />
                        {:else}
                          <span class="file-viewer-title" class:crm-title-ph={!ruleEditorName.trim()}>
                            {ruleEditorName.trim() || $t("settings.rules.name_placeholder")}
                          </span>
                        {/if}
                      {/snippet}

                      {#snippet actions()}
                        {#if !isCrmContentEditing && editingDefaultRule}
                          <SourceReadModeToggle
                            bind:preview={ruleEditorMdPreview}
                            editing={isCrmContentEditing}
                            sourceLabel={$t("rules.editor.mode_src")}
                            readLabel={$t("rules.editor.mode_read")}
                          />
                          <button type="button" class="file-viewer-btn danger" onclick={deleteRuleEditorRule}>
                            {$t("settings.tools.delete")}
                          </button>
                          <button type="button" class="file-viewer-btn" onclick={enterCrmContentEdit}>
                            <Pencil size={14} strokeWidth={1.8} />
                            {$t("rules.editor.edit")}
                          </button>
                        {:else}
                          {#if isCreatingCustomRule}
                            {#if isRuleEditorContentDirty}
                              <span class="file-viewer-inline-status">{$t("rules.editor.unsaved")}</span>
                            {/if}
                          {:else}
                            <span class="file-viewer-inline-status">
                              {#if isRuleEditorContentDirty}{$t("rules.editor.unsaved")} · {/if}{$t("rules.editor.lines", { count: ruleEditorLineCount })}
                            </span>
                          {/if}
                          <button type="button" class="file-viewer-btn" onclick={cancelCrmContentEdit} disabled={ruleEditorSaving}>
                            {$t("rules.editor.cancel")}
                          </button>
                          <button
                            type="button"
                            class="file-viewer-primary-btn"
                            onclick={saveRuleEditor}
                            disabled={!canSaveRuleEditor}
                          >
                            <Save size={14} />
                            <span>{$t(ruleEditorSaving ? "settings.rules.saving" : "settings.rules.save")}</span>
                          </button>
                        {/if}
                      {/snippet}

                      {#if isCrmContentEditing}
                        <div class="custom-rule-edit-body">
                          <ContentEditor
                            bind:value={ruleEditorContent}
                            bind:preview={ruleEditorMdPreview}
                            originalValue={crmEditSnapshot.content}
                            editing={isCrmContentEditing}
                            markdown={true}
                            filename="custom-rule.md"
                            ariaLabel={$t("settings.rules.label_content")}
                            placeholder={$t("settings.rules.content_placeholder")}
                            fill={true}
                            minHeight="0"
                            showModeToggle={false}
                            showFooter={false}
                            framed={false}
                            sourceLabel={$t("rules.editor.mode_src")}
                            readLabel={$t("rules.editor.mode_read")}
                            onSave={saveRuleEditor}
                          />
                          {#if $managedTools.length > 0}
                            <div class="crm-fields-well custom-rule-targets-panel">
                              <div class="crm-targets-section">
                                <div class="crm-targets-header">
                                  <div class="crm-section-label">{$t("skills.viewer.select_tools")}</div>
                                  <button
                                    type="button"
                                    class="file-viewer-btn"
                                    onclick={toggleRuleEditorTargetSelectAll}
                                    disabled={ruleEditorSaving}
                                  >
                                    {ruleEditorAllTargetsSelected ? $t("skills.viewer.cancel_all") : $t("skills.viewer.select_all")}
                                  </button>
                                </div>
                                <div class="crm-targets">
                                  {#each $managedTools as tool}
                                    <button
                                      type="button"
                                      class="l2-tab"
                                      class:active={ruleEditorTargets.includes(tool.id)}
                                      onclick={() => toggleRuleTarget(tool.id)}
                                    >
                                      <ToolIcon toolId={tool.id} size={14} />
                                      {tool.name}
                                    </button>
                                  {/each}
                                </div>
                              </div>
                            </div>
                          {/if}
                        </div>
                      {:else}
                        <ContentEditor
                          bind:value={ruleEditorContent}
                          bind:preview={ruleEditorMdPreview}
                          originalValue={crmEditSnapshot.content}
                          editing={isCrmContentEditing}
                          markdown={true}
                          filename="custom-rule.md"
                          ariaLabel={$t("settings.rules.label_content")}
                          placeholder={$t("settings.rules.content_placeholder")}
                          fill={true}
                          minHeight="0"
                          showModeToggle={false}
                          showFooter={false}
                          framed={false}
                          sourceLabel={$t("rules.editor.mode_src")}
                          readLabel={$t("rules.editor.mode_read")}
                          onSave={saveRuleEditor}
                        />
                      {/if}
                    </FileViewerShell>
                  </div>
                {:else if additionalRules.length === 0}
                  <div class="custom-rules-empty">{$t("rules.custom.empty")}</div>
                {:else if filteredAdditionalRules.length === 0}
                  <div class="custom-rules-empty">{$t("global.search.no_results")}</div>
                {:else}
                  <div class="item-list">
                    {#each filteredAdditionalRules as rule}
                      <BaseCard
                        icon={ScrollText}
                        title={rule.name}
                        description={rule.content?.length
                          ? `${rule.content.slice(0, 160)}${rule.content.length > 160 ? "..." : ""}`
                          : ""}
                        stats={$t("rules.editor.lines", { count: rule.content ? rule.content.split("\n").length : 0 })}
                        badges={buildDefaultRuleTargetBadges(rule)}
                        warning={customPendingRuleIdSet.has(rule.id)
                          ? { title: $t("rules.custom.pending_tooltip") }
                          : null}
                        onclick={() => editDefaultRule(rule)}
                      />
                    {/each}
                  </div>
                {/if}
              </div>
            {:else}
              <!-- Tool rules content -->
              {#if $managedTools.length === 0}
                <div class="empty">{$t("rules.empty.no_managed_tools")}</div>
              {:else if !currentTool}
                <div class="empty">{$t("settings.tools.status_missing")}</div>
              {:else}
                {#if accountUnknown && (activeToolRule || toolRuleTreeRows.length > 0)}
                  <div class="rule-account-notice" role="status">{$t("rules.tool.account_unknown")}</div>
                {/if}
                {#if toolRuleCreateMsg}
                  <div class="inject-msg">{toolRuleCreateMsg}</div>
                {/if}
                {#if activeToolRule}
                  <div class="tool-rule-single-card">
                    {#if singleToolRuleMsg}
                      <div class="inject-msg">{singleToolRuleMsg}
                        {#if conflict}<button class="btn btn-secondary btn-sm" onclick={compareRuleDraft}>{$t("rules.preview.compare")}</button>{/if}
                      </div>
                    {/if}
                    <FileViewerShell
                      variant="navigation-backed"
                      title={baseName(activeToolRule.path) || activeToolRule.label}
                      subtitle={activeToolRule.path}
                      filePath={isSingleToolRuleEditing || activeToolRule.isNewlyCreated ? "" : activeToolRule.path}
                      badge={ruleClientLabels.get(activeToolRule.path) || ""}
                      modeLabel={isSingleToolRuleEditing ? $t("rules.editor.editing") : ""}
                      navigationVisible={toolRuleNavigationItems.length > 0}
                      navigationCollapsible={toolRuleNavigationItems.length > 0}
                      bind:navigationCollapsed={toolRuleNavigationCollapsed}
                      navigationResizeLabel={$t("global.a11y.resize_skill_file_tree")}
                      navigationCollapseLabel={$t("global.a11y.collapse_file_tree")}
                      navigationExpandLabel={$t("global.a11y.expand_file_tree")}
                    >
                      {#snippet navigation()}
                        <FileWorkspaceNavigation
                          title={$t("rules.tool.files")}
                          items={toolRuleNavigationItems}
                          onToggle={toggleToolRuleNavigationItem}
                          onSelect={selectToolRuleNavigationItem}
                          onContextMenu={openToolRuleContextMenu}
                          suppressBlankContextMenu={true}
                        />
                      {/snippet}

                      {#snippet actions()}
                        {#if isRuleUnreadable(activeToolRule)}
                          <span class="file-viewer-inline-status">{$t("rules.tool.unreadable")}</span>
                        {:else if isSingleToolRuleEditing}
                          <span class="file-viewer-inline-status">
                            {#if isSingleToolRuleDirty}{$t("rules.editor.unsaved")} · {/if}{$t("rules.editor.lines", { count: singleToolRuleLineCount })}
                          </span>
                          <button type="button" class="file-viewer-btn" onclick={cancelSingleToolRuleEdit} disabled={singleToolRuleSaving}>
                            {$t("rules.editor.cancel")}
                          </button>
                          <button type="button" class="file-viewer-primary-btn" onclick={saveSingleToolRule} disabled={singleToolRuleSaving || (!isSingleToolRuleDirty && !activeToolRule?.isNewlyCreated)}>
                            {singleToolRuleSaving ? $t("rules.editor.saving") : $t("rules.editor.save")}
                          </button>
                        {:else}
                          {#if isSingleToolRuleMarkdown}
                            <SourceReadModeToggle
                              bind:preview={singleToolRuleMdPreview}
                              editing={isSingleToolRuleEditing}
                              sourceLabel={$t("rules.editor.mode_src")}
                              readLabel={$t("rules.editor.mode_read")}
                            />
                          {/if}
                          {#if !singleToolRuleReadOnly}
                            <button type="button" class="file-viewer-btn" onclick={() => (isSingleToolRuleEditing = true)}>
                              <Pencil size={14} strokeWidth={1.8} /> {$t("rules.editor.edit")}
                            </button>
                          {/if}
                        {/if}
                      {/snippet}

                      {#if isRuleUnreadable(activeToolRule)}
                        <PrimaryState message={$t("rules.tool.unreadable")} detail={activeToolRule.path || $t("rules.tool.unreadable_detail")} tone="warning" />
                      {:else}
                        <ContentEditor
                          bind:value={singleToolRuleContent}
                          bind:preview={singleToolRuleMdPreview}
                          originalValue={singleToolRuleOriginal}
                          editing={isSingleToolRuleEditing}
                          markdown={isSingleToolRuleMarkdown}
                          filename={activeToolRule.path || ""}
                          fill={true}
                          minHeight="0"
                          sourceLabel={$t("rules.editor.mode_src")}
                          readLabel={$t("rules.editor.mode_read")}
                          editLabel={$t("rules.editor.edit")}
                          cancelLabel={$t("rules.editor.cancel")}
                          saveLabel={$t("rules.editor.save")}
                          savingLabel={$t("rules.editor.saving")}
                          unsavedLabel={$t("rules.editor.unsaved")}
                          emptyPreviewLabel={$t("rules.editor.empty_file")}
                          saving={singleToolRuleSaving}
                          showModeToggle={false}
                          showActions={false}
                          showFooter={false}
                          framed={false}
                          formatLineLabel={(/** @type {number} */ count) => $t("rules.editor.lines", { count })}
                          externalSearchQuery={activeToolRuleExternalSearchQuery}
                          externalSearchMatchIndex={activeToolRuleExternalSearchMatchIndex}
                          externalSearchVersion={activeToolRuleExternalSearchVersion}
                          onEdit={() => { if (!singleToolRuleReadOnly) isSingleToolRuleEditing = true; }}
                          onCancel={cancelSingleToolRuleEdit}
                          onSave={saveSingleToolRule}
                        />
                      {/if}
                    </FileViewerShell>
                  </div>
                {:else if toolRuleTreeRows.length === 0}
                  <div class="tool-rule-empty">
                    {#if accountUnknown || needsRulePath}
                      <div class="tool-rule-empty__title" role="status">
                        {$t(accountUnknown ? "rules.tool.location_unknown" : "rules.tool.path_missing")}
                      </div>
                      {#if accountUnknown}
                        <div class="tool-rule-empty__desc">{$t("rules.tool.account_detail", { tool: currentTool.name })}</div>
                      {/if}
                      <div class="tool-rule-empty__actions">
                        {#if accountUnknown}
                          <button class="file-viewer-btn" onclick={refreshRulesPage} disabled={refreshing}>
                            <RefreshCw size={13} class={refreshing ? "spin" : ""} />{$t("global.action.refresh")}
                          </button>
                        {/if}
                        <button class="file-viewer-primary-btn" onclick={openRuleSettings}>{$t("rules.tool.open_settings")}</button>
                      </div>
                    {:else if toolRuleCreateOptions.length}
                      <div class="tool-rule-empty__title">{$t("rules.tool.empty_title")}</div>
                      <button class="file-viewer-primary-btn" onclick={openToolRuleCreate} disabled={ruleCreateDialogOpen}>
                        <Plus size={14} />{$t("rules.tool.new_rule")}
                      </button>
                    {:else}
                      <div class="tool-rule-empty__title">{rulePromptText(currentToolRulePromptDecision) || $t("rules.tool.empty_title")}</div>
                    {/if}
                  </div>
                {:else}
                  <div class="tool-rule-single-card">
                    <FileViewerShell
                      variant="navigation-backed"
                      title={$t("rules.tool.select_file_title")}
                      subtitle={currentTool.name || ""}
                      subtitleMonospace={false}
                      navigationVisible={true}
                      navigationCollapsible={true}
                      bind:navigationCollapsed={toolRuleNavigationCollapsed}
                      navigationResizeLabel={$t("global.a11y.resize_skill_file_tree")}
                      navigationCollapseLabel={$t("global.a11y.collapse_file_tree")}
                      navigationExpandLabel={$t("global.a11y.expand_file_tree")}
                    >
                      {#snippet navigation()}
                        <FileWorkspaceNavigation
                          title={$t("rules.tool.files")}
                          items={toolRuleNavigationItems}
                          onToggle={toggleToolRuleNavigationItem}
                          onSelect={selectToolRuleNavigationItem}
                          onContextMenu={openToolRuleContextMenu}
                          suppressBlankContextMenu={true}
                        />
                      {/snippet}
                      <PrimaryState message={$t("rules.tool.select_file_title")} />
                    </FileViewerShell>
                  </div>
                {/if}
              {/if}
              {/if}
            </div>
          </div>
        </div>

{#if visualRulesState === "copy-modal"}
  <CopyModal rule={visualCopyRule} sourceToolId="codex" onClose={() => {}} />
{/if}
{#if ruleTreeContextMenu}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="rule-tree-context-menu app-context-menu"
    style={`left: ${ruleTreeContextMenu.x}px; top: ${ruleTreeContextMenu.y}px;`}
    onmousedown={(event) => event.stopPropagation()}
  >
    {#if ruleTreeContextMenu.actions.includes("new_file")}
      <button type="button" class="rule-tree-context-menu__item app-context-menu__item" onclick={() => openRuleTreeNameDialog(ruleTreeContextMenu.item, "new_file")}>
        <FilePlus size={14} strokeWidth={1.8} />
        <span>{$t("rules.tool.context_new_file")}</span>
      </button>
    {/if}
    {#if ruleTreeContextMenu.actions.includes("new_directory")}
      <button type="button" class="rule-tree-context-menu__item app-context-menu__item" onclick={() => openRuleTreeNameDialog(ruleTreeContextMenu.item, "new_directory")}>
        <FolderPlus size={14} strokeWidth={1.8} />
        <span>{$t("rules.tool.context_new_directory")}</span>
      </button>
    {/if}
    {#if ruleTreeContextMenu.actions.includes("set_global_rule_file")}
      <button type="button" class="rule-tree-context-menu__item app-context-menu__item" onclick={() => changeGlobalRuleFile(ruleTreeContextMenu.item)}>
        <FileCheck2 size={14} strokeWidth={1.8} />
        <span>{$t("rules.tool.context_set_global_rule_file")}</span>
      </button>
    {/if}
    {#if ruleTreeContextMenu.actions.includes("reset_global_rule_file")}
      <button type="button" class="rule-tree-context-menu__item app-context-menu__item" onclick={() => changeGlobalRuleFile(ruleTreeContextMenu.item)}>
        <RotateCcw size={14} strokeWidth={1.8} />
        <span>{$t("rules.tool.context_reset_global_rule_file")}</span>
      </button>
    {/if}
    {#if ruleTreeContextMenu.actions.includes("rename")}
      <button type="button" class="rule-tree-context-menu__item app-context-menu__item" onclick={() => openRuleTreeNameDialog(ruleTreeContextMenu.item, "rename")}>
        <Pencil size={14} strokeWidth={1.8} />
        <span>{$t("rules.tool.context_rename")}</span>
      </button>
    {/if}
    {#if ruleTreeContextMenu.actions.includes("reveal")}
      <button type="button" class="rule-tree-context-menu__item app-context-menu__item" onclick={() => revealToolRuleItem(ruleTreeContextMenu.item)}>
        <FolderOpen size={14} strokeWidth={1.8} />
        <span>{$t("skills.ui.reveal")}</span>
      </button>
    {/if}
    {#if ruleTreeContextMenu.actions.includes("delete")}
      <button type="button" class="rule-tree-context-menu__item app-context-menu__item rule-tree-context-menu__item--danger app-context-menu__item--danger" onclick={() => deleteToolRuleTreeItem(ruleTreeContextMenu.item)}>
        <Trash2 size={14} strokeWidth={1.8} />
        <span>{$t("rules.tool.context_delete")}</span>
      </button>
    {/if}
  </div>
{/if}
{#if ruleTreeNameDialog}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" onmousedown={(event) => { if (event.target === event.currentTarget) closeRuleTreeNameDialog(); }}>
    <div
      class="modal rule-tree-name-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="rule-tree-name-title"
      tabindex="-1"
      onmousedown={(event) => event.stopPropagation()}
    >
      <div class="modal-header">
        <div class="modal-title" id="rule-tree-name-title">
          {$t(ruleTreeNameDialog.mode === "new_file"
            ? "rules.tool.context_new_file_title"
            : ruleTreeNameDialog.mode === "new_directory"
              ? "rules.tool.context_new_directory_title"
              : "rules.tool.context_rename_title")}
        </div>
        <button type="button" class="icon-btn" aria-label={$t("rules.editor.close")} onclick={closeRuleTreeNameDialog}>
          <X size={18} strokeWidth={1.8} />
        </button>
      </div>
      <div class="modal-body rule-tree-name-body">
        <label class="rule-create-field">
          <span class="rule-create-label">
            {$t(ruleTreeNameDialog.mode === "new_file" || ruleTreeNameDialog.item?.kind === "file" ? "rules.tool.context_file_name" : "rules.tool.context_directory_name")}
          </span>
          <input
            class="text-field mono"
            bind:value={ruleTreeNameDialogValue}
            placeholder={ruleTreeNameDialog.mode === "new_file" || ruleTreeNameDialog.item?.kind === "file" ? $t("rules.tool.create_name_placeholder") : $t("rules.tool.create_dialog_folder_placeholder")}
            aria-label={$t(ruleTreeNameDialog.mode === "new_file" || ruleTreeNameDialog.item?.kind === "file" ? "rules.tool.context_file_name" : "rules.tool.context_directory_name")}
            onkeydown={(event) => { if (event.key === "Enter" && canConfirmRuleTreeNameDialog) confirmRuleTreeNameDialog(); }}
          />
        </label>
        {#if ruleTreeNameDialogTargetPath}
          <div class="rule-create-target">{ruleTreeNameDialogTargetPath}</div>
        {/if}
        {#if ruleTreeNameDialogInvalid}
          <div class="rule-create-validation">{ruleTreeNameDialogInvalid}</div>
        {/if}
      </div>
      <div class="modal-footer rule-create-footer">
        <button type="button" class="file-viewer-btn" onclick={closeRuleTreeNameDialog} disabled={ruleTreeActionBusy}>
          {$t("rules.editor.cancel")}
        </button>
        <button type="button" class="file-viewer-primary-btn" onclick={confirmRuleTreeNameDialog} disabled={!canConfirmRuleTreeNameDialog}>
          {$t("confirm.ok")}
        </button>
      </div>
    </div>
  </div>
{/if}
{#if ruleCreateDialogOpen}
  {@const location = selectedToolRuleCreateOption}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" onmousedown={(e) => { if (e.target === e.currentTarget) closeRuleCreateDialog(); }}>
    <div
      class="modal rule-create-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="rule-create-dialog-title"
      tabindex="-1"
      onmousedown={(e) => e.stopPropagation()}
    >
      <div class="modal-header">
        <div class="modal-title" id="rule-create-dialog-title">{$t("rules.tool.create_dialog_title")}</div>
        <button type="button" class="icon-btn" aria-label={$t("rules.editor.close")} onclick={closeRuleCreateDialog}>
          <X size={18} strokeWidth={1.8} />
        </button>
      </div>
      <div class="modal-body rule-create-body">
        <div class="rule-create-tool">
          <ToolIcon toolId={ruleCreateDialogToolId} size={22} />
          <strong>{currentTool?.name || ruleCreateDialogToolId}</strong>
        </div>
        {#if toolRuleCreateOptions.length > 1}
          <select
            class="select-field mono"
            value={ruleCreateDialogLocationId}
            onchange={(event) => selectToolRuleCreateOption(event.currentTarget.value)}
            aria-label={$t("rules.tool.create_target")}
          >
            {#each toolRuleCreateOptions as option}
              <option value={option.id}>{formatPath(option.path)}</option>
            {/each}
          </select>
        {:else if location}
          <div class="rule-create-path">{formatPath(ruleCreateDraftPath || location.path)}</div>
        {/if}

        {#if location?.kind === "directory"}
          <label class="rule-create-field">
            <span class="rule-create-label">{$t("rules.tool.create_name")}</span>
            <span class="text-field-group mono rule-create-filename">
              <input
                bind:value={ruleCreateDialogFileName}
                placeholder={$t("rules.tool.create_name_placeholder")}
                aria-label={$t("rules.tool.create_name")}
                aria-describedby="rule-create-suffix"
                spellcheck="false"
              />
              <span id="rule-create-suffix" hidden={ruleCreateDialogFileName.trim().endsWith(location.fileSuffix)}>{location.fileSuffix}</span>
            </span>
          </label>
          {#if !location.flat}
            {#if ruleCreateDialogUseChildDir}
              <div class="rule-create-field">
                <div class="rule-folder-heading">
                  <label class="rule-create-label" for="rule-child-dir">{$t("rules.tool.create_dialog_folder_name")}</label>
                  <button
                    type="button"
                    class="rule-folder-action"
                    aria-label={$t("rules.tool.cancel_child_dir")}
                    onclick={() => toggleRuleChildDir(false)}
                  >
                    <X size={14} strokeWidth={1.8} />
                  </button>
                </div>
                <input
                  id="rule-child-dir"
                  class="text-field mono"
                  bind:this={childDirInput}
                  bind:value={ruleCreateDialogChildDirName}
                  placeholder={$t("rules.tool.create_dialog_folder_placeholder")}
                />
              </div>
            {:else}
              <button
                type="button"
                class="rule-folder-action"
                bind:this={addChildDirButton}
                onclick={() => toggleRuleChildDir(true)}
              >
                <FolderPlus size={15} strokeWidth={1.7} />
                {$t("rules.tool.create_dialog_child_dir")}
              </button>
            {/if}
          {/if}
        {/if}
        {#if toolRuleCreateOptions.length > 1 && ruleCreateDraftPath && ruleCreateDraftPath !== location?.path}
          <div class="rule-create-path">{formatPath(ruleCreateDraftPath)}</div>
        {/if}
        {#if ruleCreateValidationMessage}
          <div class="rule-create-error" role="alert">{ruleCreateValidationMessage}</div>
        {/if}
      </div>
      <div class="modal-footer rule-create-footer">
        <button type="button" class="file-viewer-btn" onclick={closeRuleCreateDialog}>
          {$t("rules.editor.cancel")}
        </button>
        <button type="button" class="file-viewer-primary-btn" onclick={createSelectedToolRule} disabled={!canCreateSelectedToolRuleDraft}>
          {$t("rules.tool.create_dialog_confirm")}
        </button>
      </div>
    </div>
  </div>
{/if}
<ConfirmDialog bind:this={ruleFileConfirmDialog} layer="nested" />
{#snippet diffLines(/** @type {any[]} */ changes)}
  <div class="diff-lines">
    {#each changes as line}
      <div class="diff-line {line.tag}">
        <span class="diff-sign">{line.tag === "delete" ? "-" : line.tag === "insert" ? "+" : " "}</span>
        <span class="diff-text">{line.content}</span>
      </div>
    {/each}
  </div>
{/snippet}
{#if showRulesInjectPreview}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay inject-files-overlay" onmousedown={(e) => { if (e.target === e.currentTarget) closeRulesInjectPreview(); }}>
    <div class="modal inject-preview-modal inject-files-modal" class:expanded={injectDetail} onmousedown={(e) => e.stopPropagation()}>
      <div class="modal-header inject-preview-header">
        <div class="modal-title">{$t("rules.inject.preview_title")}</div>
        <button type="button" class="icon-btn" aria-label={$t("rules.editor.close")} onclick={closeRulesInjectPreview} disabled={rulesInjectPreviewBusy}>
          <X size={18} strokeWidth={1.8} />
        </button>
      </div>
      <div class="modal-body inject-preview-body">
        <div class="inject-preview-section-note">{$t("rules.inject.preview_change_note")}</div>
        {#if rulesInjectPreview.changes.length === 0}
          <div class="inject-preview-empty">{$t("rules.inject.preview_no_changes")}</div>
        {/if}
        {#each [false, true] as creates}
          {@const items = rulesInjectPreview.changes.filter((item) => Boolean(item.willCreate) === creates)}
          {#if items.length > 0}
            <section class="inject-preview-section">
              <div class="inject-preview-section-title">{injectCountText(creates ? "rules.inject.preview_create" : "rules.inject.preview_update", "file", items.length)}</div>
              <div class="inject-preview-list inject-file-list">
                {#each items as item (item.path)}
                  <div class="inject-preview-row inject-file-row" class:skipped={!item.selected}>
                    <label class="inject-preview-tool inject-file-tool">
                      <input class="check-field" type="checkbox" bind:checked={item.selected} disabled={rulesInjectPreviewBusy} />
                      <span>{item.toolName}</span>
                    </label>
                    <Tooltip label={formatPath(item.path)} placement="bottom" maxWidth="420px" class="inject-file-tip">
                      <span class="inject-file-path">
                        <span class="inject-file-dir">{splitFilePath(item.path).dir}</span><span class="inject-file-name">{splitFilePath(item.path).name}</span>
                      </span>
                    </Tooltip>
                    <span class="inject-file-side">
                      {#if item.preview.manual}<span class="inject-preview-section-note">{$t("rules.preview.manual_source")}</span>{/if}
                      {#if item.preview.expected_block}
                        <button type="button" class="inject-file-action" aria-expanded={injectDetail?.path === item.path} onclick={() => toggleInjectDetail(item)}>{$t(injectDetail?.path === item.path ? "rules.inject.preview_collapse" : creates ? "rules.inject.preview_content" : "rules.preview.diff")}</button>
                      {/if}
                    </span>
                    {#each item.preview.warnings || [] as warning}
                      <div class="inject-preview-reason inject-file-warning">{$t("rules.preview." + warning)}</div>
                    {/each}
                    {#if injectDetail?.path === item.path && (creates || injectDetail.changes)}
                      <div class="inject-file-detail" use:revealDetail>
                        {#if creates}
                          <pre class="diff-lines inject-file-content">{injectDetail.text}</pre>
                        {:else if injectDetail.changes?.length}
                          {@render diffLines(injectDetail.changes)}
                        {:else}
                          <div class="inject-file-content">{$t("confirm.preview.diff_load_failed")}</div>
                        {/if}
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
            </section>
          {/if}
        {/each}
        {#if rulesInjectPreview.exceptions.length > 0}
          <section class="inject-preview-section">
            <div class="inject-preview-section-title">{injectCountText("rules.inject.preview_blocked", "tool", rulesInjectPreview.exceptions.length)}</div>
            <div class="inject-preview-list">
              {#each rulesInjectPreview.exceptions as item}
                <div class="inject-preview-row inject-blocked-row">
                  <span class="inject-preview-tool">{item.toolName}</span>
                  <span class="inject-blocked-reason">
                    {item.reason}
                    {#if item.path}<span class="inject-preview-path">{formatPath(item.path)}</span>{/if}
                  </span>
                </div>
              {/each}
            </div>
          </section>
        {/if}
      </div>
      <div class="modal-footer inject-confirm-actions">
        <button class="btn btn-cancel" onclick={closeRulesInjectPreview} disabled={rulesInjectPreviewBusy}>
          {$t("confirm.cancel")}
        </button>
        <button
          type="button"
          class="btn btn-primary"
          onclick={confirmRulesInjectPreview}
          disabled={rulesInjectPreviewBusy || (!rulesInjectPreview.changes.some(item => item.selected) && (rulesInjectPreview.changes.length > 0 || !rulesInjectPreview.exceptions.length))}
        >
          <Check size={14}/> {rulesInjectPreviewBusy ? $t("global.msg.injecting") : selectedInjectToolCount ? injectCountText("rules.inject.preview_confirm", "tool", selectedInjectToolCount) : $t("rules.issue.inject")}
        </button>
      </div>
    </div>
  </div>
{/if}
{#if inspectManagedTarget}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" onmousedown={(e) => { if (e.target === e.currentTarget) closeManagedInspect(); }}>
    <div class="managed-inspect-modal" onmousedown={(e) => e.stopPropagation()}>
      <div class="crm-header">
        <div class="crm-header-left">
          <div class="crm-icon-box"><Eye size={18} strokeWidth={1.8} /></div>
          <div class="crm-meta">
            <div class="crm-title-row">
              <span class="crm-title">{$t("rules.preview.compare")}</span>
            </div>
            <div class="managed-inspect-subtitle">
              {inspectManagedTarget.tool_name}
            </div>
          </div>
        </div>
        <button type="button" class="icon-btn" aria-label={$t("rules.editor.close")} onclick={closeManagedInspect}>
          <X size={18} strokeWidth={1.8} />
        </button>
      </div>
      <div class="managed-inspect-body">
        {#if inspectManagedDiff}
          {#if inspectManagedTarget.identity}
            <button type="button" class="btn btn-secondary btn-sm" onclick={() => {
              if (activeToolRule?.path !== inspectManagedTarget.tool_name) return;
              singleToolRuleOriginal = inspectManagedTarget.disk;
              activeToolRule.content = singleToolRuleOriginal;
              activeToolRule.identity = inspectManagedTarget.identity;
              conflict = false;
              singleToolRuleMsg = "";
              closeManagedInspect();
            }}>{$t("rules.preview.rebase")}</button>
          {/if}
          <div class="diff-content managed-diff-content">
            <div class="diff-header">
              <span class="diff-label">{inspectManagedDiff.left_label}</span>
              <span class="diff-label">{inspectManagedDiff.right_label}</span>
            </div>
            {@render diffLines(inspectManagedDiff.changes)}
          </div>
        {:else}
          <div class="empty">{$t("common.loading")}</div>
        {/if}
      </div>
    </div>
  </div>
{/if}
{#if showTargets && !leaveManagedContext && rulesTab === "global"}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" onmousedown={(e) => { if (e.target === e.currentTarget && !managedRulesBusy) showTargets = false; }}>
    <div class="modal inject-preview-modal" role="dialog" aria-modal="true" aria-labelledby="rule-targets-title">
      <div class="modal-header inject-preview-header">
        <div class="modal-title" id="rule-targets-title">{$t("rules.preview.targets")}</div>
        <button type="button" class="icon-btn" aria-label={$t("rules.editor.close")} onclick={() => showTargets = false} disabled={managedRulesBusy}>
          <X size={18} />
        </button>
      </div>
      <div class="modal-body inject-preview-body">
        <div class="inject-preview-section-note">{$t("rules.preview.targets_hint")}</div>
        <div class="inject-preview-list target-list">
          {#each $managedTools as tool (tool.id)}
            {@const target = findManagedRuleTarget(tool.id)}
            {@const managed = target && target.classification !== "unmanaged"}
            {#if isWorkBuddy(tool.id) && !target && !effectiveGlobalRuleTargetPath(tool)}
              <div class="inject-preview-row target-row">
                <span class="inject-preview-tool">{tool.name}</span>
                <span class="inject-preview-path">{$t("rules.tool.account_unknown")}</span>
              </div>
            {:else if managed || isInjectableRuleTool(tool.id)}
              <div class="inject-preview-row target-row">
                <span class="inject-preview-tool">{tool.name}</span>
                <span class="inject-preview-path">
                  {managed ? $t("rules.preview.state." + target.classification) : $t("rules.preview.state.unmanaged")}
                  {#if target?.target_path || effectiveGlobalRuleTargetPath(tool)}<br/>{formatPath(target?.target_path || effectiveGlobalRuleTargetPath(tool))}{/if}
                </span>
                {#if managed && target.can_write}
                  <button type="button" class="btn btn-secondary btn-sm" disabled={managedRulesBusy} onclick={() => openLeaveManaged(target)}>{$t("rules.managed.leave")}</button>
                {:else if !managed}
                  <button type="button" class="btn btn-secondary btn-sm" disabled={managedRulesBusy} onclick={() => resumeManagement(tool.id)}>{$t("rules.preview.resume")}</button>
                {:else}
                  <span class="inject-preview-reason">{targetReasonLabel(target)}</span>
                {/if}
              </div>
            {/if}
          {/each}
          {#if !managedRulesState?.targets?.length && !injectableRuleToolIds.size && !$managedTools.some(tool => isWorkBuddy(tool.id))}
            <div class="inject-preview-empty">{$t("rules.inject.preview_no_changes")}</div>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
{#if leaveManagedContext}
  {#key leaveManagedContext}
    <StopRuleSyncDialog context={leaveManagedContext} busy={leaveManagedBusy}
      onClose={closeLeaveManaged} onConfirm={confirmLeaveManaged} />
  {/key}
{/if}
<svelte:window onpointerdown={handleToolRuleSearchOutsidePointerDown} onkeydown={(e) => {
  if (e.key !== "Escape") return;
  if (inspectManagedTarget) { closeManagedInspect(); return; }
  if (showRulesInjectPreview) { closeRulesInjectPreview(); return; }
  if (leaveManagedContext) { closeLeaveManaged(); return; }
  if (showTargets) { if (!managedRulesBusy) showTargets = false; return; }
  if (ruleCreateDialogOpen) { closeRuleCreateDialog(); return; }
  if (rulesTab === "tool" && selectedToolRule) {
    if (isSingleToolRuleEditing) {
      cancelSingleToolRuleEdit();
      return;
    }
    closeToolRuleDetail();
    return;
  }
  if (showRuleEditor) {
    if (isCrmContentEditing) {
      if (editingDefaultRule) {
        cancelCrmContentEdit();
        return;
      }
      closeRuleEditor();
      return;
    }
    closeRuleEditor();
    return;
  }
  if (searchOpen) { searchOpen = false; globalSearchQuery = ""; toolRuleSearchResultsOpen = false; return; }
}} />

<style>
  /* Match app.css control height — 与顶栏 36px 控件对齐；固定高度避免「保存 / 注入」因图标基线看起来一高一矮 */
  .btn { display: inline-flex; align-items: center; justify-content: center; gap: 6px; font-size: 12px; min-height: var(--control-height); padding: 0 14px; border: none; border-radius: 8px; cursor: pointer; transition: background 0.15s, color 0.15s, opacity 0.15s; font-weight: 500; box-sizing: border-box; line-height: 1; }
  .btn:hover { box-shadow: none; }
  .btn-cancel { background: var(--bg-subtle); color: var(--color-text-muted); border: none; }
  .btn-cancel:hover { background: var(--bg-hover); color: var(--color-text-main); }

  /* Tabs — defined in app.css (level1-tabs, l1-tab, level2-tabs, l2-tab) */

  /* Common Rules */
  .rules-content-shell {
    flex: 1 1 0;
    min-height: 0;
    max-width: none;
    display: flex;
    flex-direction: column;
    overflow: visible;
  }
  .rules-scroll-content {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow-y: auto;
    padding-bottom: 20px;
  }
  .rules-pinned-toolbar {
    gap: 10px;
    padding-top: 14px;
    max-height: none;
    overflow: visible;
  }
  .rules-status-band {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: min(46vh, 420px);
    overflow-y: auto;
  }
  .common-rule-card {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .rule-account-notice {
    margin: 0 0 10px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--color-text-muted);
  }
  .tool-rule-single-card {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .rule-create-modal {
    width: min(420px, calc(100vw - 32px));
  }
  .rule-create-modal .modal-header {
    padding: 14px 20px 0;
    border: 0;
    background: transparent;
  }
  .rule-create-modal .modal-footer {
    padding: 0 20px 18px;
    border: 0;
    background: transparent;
    gap: 8px;
  }
  .rule-create-body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 20px 22px;
  }
  .rule-create-tool {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
    color: var(--color-text-main);
  }
  .rule-create-tool strong {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .rule-create-path {
    font: 11px/1.5 var(--font-mono);
    overflow-wrap: anywhere;
    color: var(--color-text-muted);
  }
  .rule-create-body .rule-create-field {
    grid-template-columns: minmax(0, 1fr);
    gap: 7px;
  }
  .rule-create-body .rule-create-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--color-text-main);
  }
  .rule-create-field {
    display: grid;
    grid-template-columns: 88px minmax(0, 1fr);
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .rule-create-label {
    color: var(--color-text-muted);
    font-size: 11px;
    font-weight: 600;
    line-height: 1.2;
  }
  .rule-create-filename span {
    color: var(--color-text-muted);
  }
  .rule-create-error {
    color: var(--color-danger);
    font-size: 12px;
  }
  .rule-create-target {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rule-folder-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .rule-folder-action {
    display: inline-flex;
    align-items: center;
    align-self: flex-start;
    gap: 6px;
    min-height: 24px;
    margin: -3px -5px;
    padding: 0 5px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--color-text-muted);
    font-size: 12px;
    cursor: pointer;
  }
  .rule-folder-action:hover,
  .rule-folder-action:focus-visible {
    color: var(--color-text-main);
    background: var(--bg-hover);
  }
  .rule-create-validation {
    box-sizing: border-box;
    border-radius: 8px;
    padding: 8px 10px;
    font-size: 12px;
    line-height: 1.45;
  }
  .rule-create-validation {
    color: var(--color-warning);
    background: color-mix(in srgb, var(--color-warning) 10%, transparent);
  }
  .rule-create-target {
    margin-left: 100px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    font-size: 11px;
    line-height: 1.5;
  }
  .rule-create-footer .file-viewer-btn,
  .rule-create-footer .file-viewer-primary-btn {
    min-height: var(--control-height);
    padding: 0 14px;
  }
  .tool-rule-empty {
    flex: 1 1 0;
    min-height: 180px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 24px;
    border-radius: 12px;
    color: var(--color-text-muted);
    text-align: center;
    background: var(--bg-group);
    box-sizing: border-box;
  }
  .tool-rule-empty__title {
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-main);
  }
  .tool-rule-empty__actions {
    display: flex;
    gap: 8px;
  }
  .tool-rule-empty__desc {
    max-width: 360px;
    font-size: 12px;
    line-height: 1.5;
  }
  .pending-inject-inline {
    display: flex;
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    box-sizing: border-box;
    margin-bottom: 0;
  }
  .pending-inject-inline--band {
    background: var(--bg-group);
    border-radius: 12px;
    padding: 10px 12px;
  }
  .pending-inject-inline__left {
    display: flex;
    flex-direction: row;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    min-width: 0;
  }
  .pending-inject-hint {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--color-warning);
  }
  .pending-inject-hint span + span {
    border-left: 1px solid color-mix(in srgb, var(--color-warning) 35%, transparent);
    margin-left: 4px;
    padding-left: 8px;
  }
  .pending-inject-inline__btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }
  .pending-inject-inline__actions {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }
  .rule-issue-details {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: min(52vh, 460px);
    overflow-y: auto;
    padding-right: 2px;
  }
  .rule-issue-target {
    flex: 0 0 auto;
    border-radius: 8px;
    background: var(--bg-group);
    overflow: hidden;
  }
  .rule-issue-target__header {
    width: 100%;
    min-height: 34px;
    display: grid;
    grid-template-columns: 18px minmax(82px, 140px) 88px minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    border: none;
    background: transparent;
    color: var(--color-text-main);
    text-align: left;
    cursor: pointer;
  }
  .rule-issue-target__header--static {
    cursor: default;
  }
  .rule-issue-target__header:not(.rule-issue-target__header--static):hover,
  .rule-issue-target__header--open {
    background: var(--bg-hover);
  }
  .rule-issue-target__chevron {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--color-text-muted);
    transition: transform 0.15s ease;
  }
  .rule-issue-target__chevron--open {
    transform: rotate(90deg);
  }
  .rule-issue-target__chevron--placeholder {
    visibility: hidden;
  }
  .rule-issue-target__name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
  }
  .rule-issue-target__reason {
    flex-shrink: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 11px;
    color: var(--color-warning);
  }
  .rule-issue-target__path {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-muted);
  }
  .rule-issue-target__body {
    border-top: 1px solid var(--border-color);
  }
  .rule-issue-target__body .rule-issue-diff-content {
    border-radius: 0;
    border: none;
    background: transparent;
    overflow: visible;
  }
  .rule-issue-target__body .rule-issue-diff-lines {
    background: transparent;
    border-radius: 0;
    max-height: none;
    overflow-y: visible;
    overflow-x: hidden;
  }
  .rule-issue-diff-lines .diff-line {
    padding: 1px 0;
    width: 100%;
    box-sizing: border-box;
  }
  .rule-issue-diff-lines .diff-sign {
    width: 26px;
    text-align: center;
    padding-left: 0;
  }
  .rule-issue-diff-lines .diff-text {
    min-width: 0;
    padding-right: 8px;
  }
  .rule-issue-diff-lines .diff-fold {
    color: var(--color-text-muted);
    background: var(--bg-group);
  }
  .rule-issue-diff-lines .diff-fold .diff-sign {
    display: none;
  }
  .rule-issue-diff-lines .diff-fold .diff-text {
    padding-left: 26px;
  }
  .rule-issue-diff-lines .diff-fold .diff-text {
    opacity: 0.75;
  }
  .rule-issue-diff-empty {
    min-height: 38px;
    display: flex;
    align-items: center;
    padding: 0 14px;
    font-size: 12px;
    color: var(--color-text-muted);
  }
  .rule-issue-detail-text {
    padding: 10px 14px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--color-text-muted);
  }
  .managed-state-inline {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
    box-sizing: border-box;
  }
  .managed-state-inline__top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
  }
  .managed-state-hint {
    color: var(--color-warning);
  }
  .managed-target-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .managed-target-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 28px;
    padding: 3px 4px 3px 10px;
    border-radius: 999px;
    background: var(--bg-subtle);
    font-size: 11px;
    color: var(--color-text-main);
  }
  .managed-target-chip__name {
    font-weight: 600;
  }
  .managed-target-chip__reason {
    color: var(--color-text-muted);
  }
  .managed-target-chip__action {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    min-height: 22px;
    padding: 0 8px;
    border: none;
    border-radius: 999px;
    background: var(--bg-active);
    color: var(--color-text-main);
    cursor: pointer;
    font-size: 11px;
  }
  .managed-target-chip__action:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .inject-tool-list { width: 100%; display: flex; flex-wrap: wrap; gap: 8px; box-sizing: border-box; padding: 8px 0; }
  .inject-tool-list-title { width: 100%; text-align: left; font-size: 11px; font-weight: 600; color: var(--color-text-main); }
  .inject-tool-chip { font-size: 11px; color: var(--color-text-main); background: var(--bg-group); border-radius: 999px; padding: 4px 8px; }
  .inject-tool-empty { font-size: 11px; color: var(--color-text-muted); }
  .inject-confirm-actions { display: flex; gap: 12px; justify-content: flex-end; }
  .inject-preview-modal {
    width: min(640px, 92vw);
    text-align: left;
  }
  .inject-preview-header {
    justify-content: space-between;
  }
  .inject-preview-body {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .inject-preview-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .inject-preview-section-title {
    flex-shrink: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--color-text-main);
  }
  .inject-preview-section-note {
    min-width: 0;
    font-size: 11px;
    line-height: 1.4;
    color: var(--color-text-muted);
  }
  .inject-preview-list {
    display: flex;
    flex-direction: column;
    gap: 0;
    padding: 10px 14px;
    border-radius: 8px;
    background: var(--bg-group);
    overflow: hidden;
  }
  .inject-preview-row {
    display: grid;
    grid-template-columns: minmax(88px, 128px) minmax(0, 1fr);
    gap: 10px;
    align-items: center;
    min-height: 30px;
    padding: 5px 0;
  }
  .inject-file-list { overflow: visible; }
  .inject-file-row :global(.inject-file-tip) { justify-content: flex-start; }
  .inject-file-row { grid-template-columns: 124px minmax(0, 1fr) auto; row-gap: 2px; }
  /* Keep the top edge fixed so expanding a row does not move it away from the pointer. */
  .inject-files-overlay { align-items: flex-start; padding-top: 10vh; box-sizing: border-box; }
  .inject-files-modal { max-height: 80vh; transition: width 0.18s ease; }
  .inject-files-modal.expanded { width: min(960px, 92vw); max-height: 84vh; }
  @media (prefers-reduced-motion: reduce) { .inject-files-modal { transition: none; } }
  .inject-file-row.skipped .inject-file-tool span, .inject-file-row.skipped .inject-file-path { opacity: 0.5; }
  /* The reserved 8px gutter keeps rows still when expanding makes the list scroll. */
  .inject-files-modal .inject-preview-body { padding: 0 12px 8px 20px; scrollbar-gutter: stable; }
  .inject-files-modal .inject-preview-list { padding-block: 4px; }
  .inject-files-modal .inject-confirm-actions { padding-top: 12px; }
  .inject-file-detail { grid-column: 1 / -1; margin: 6px 0 6px 24px; border-radius: 8px; background: var(--bg-modal); overflow: hidden; scroll-margin: 12px; }
  /* Follows the window height and leaves room for the dialog frame and the next rows. */
  .inject-file-detail .diff-lines { max-height: max(220px, calc(84vh - 280px)); padding: 6px 0; }
  /* Keeps blank unchanged lines at full height. */
  .inject-file-detail .diff-line { min-height: calc(1.6em + 2px); padding: 1px 12px; }
  .inject-file-detail .inject-file-content { margin: 0; padding: 8px 12px; color: var(--color-text-main); white-space: pre-wrap; overflow-wrap: anywhere; }
  .inject-blocked-row { grid-template-columns: 124px minmax(0, 1fr); }
  .inject-blocked-row .inject-preview-tool { padding-left: 24px; }
  .inject-blocked-reason { display: flex; flex-direction: column; gap: 2px; min-width: 0; font-size: 12px; color: var(--color-text-muted); overflow-wrap: anywhere; }
  .inject-file-tool { display: flex; align-items: center; gap: 8px; white-space: normal; }
  .inject-file-path { display: flex; min-width: 0; font-family: var(--font-mono); font-size: 11px; color: var(--color-text-muted); white-space: nowrap; }
  .inject-file-dir { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .inject-file-name { flex-shrink: 0; }
  .inject-file-side { display: flex; align-items: center; gap: 10px; }
  .inject-file-action { padding: 4px 0; border: none; background: none; font: inherit; font-size: 12px; color: var(--color-text-muted); cursor: pointer; }
  .inject-file-action:hover, .inject-file-action:focus-visible { color: var(--color-text-main); text-decoration: underline; text-underline-offset: 3px; }
  .inject-file-warning { grid-column: 1 / -1; padding-left: 24px; line-height: 1.5; overflow-wrap: anywhere; }
  .target-list { overflow-y:auto; max-height:60vh; }
  .target-row { grid-template-columns:minmax(88px, 128px) minmax(0, 1fr) auto; min-height:fit-content; }
  .inject-preview-row + .inject-preview-row {
    border-top: 1px solid color-mix(in srgb, var(--border-color) 70%, transparent);
  }
  .inject-preview-tool {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
    color: var(--color-text-main);
  }
  .inject-preview-path {
    min-width: 0;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-muted);
  }
  .inject-preview-reason {
    flex-shrink: 0;
    font-size: 11px;
    color: var(--color-warning);
  }
  .inject-preview-empty {
    min-height: 34px;
    display: flex;
    align-items: center;
    padding: 0 10px;
    border-radius: 8px;
    color: var(--color-text-muted);
    background: var(--bg-group);
    font-size: 12px;
  }
  .inject-msg { font-size: 11px; color: var(--accent); padding: 6px 10px; background: color-mix(in srgb, var(--accent) 8%, transparent); border-radius: 8px; margin-bottom: 10px; }
  .inject-msg--band { margin-bottom: 0; }
  .managed-inspect-modal {
    background: var(--bg-modal);
    border-radius: var(--radius-window);
    width: min(860px, 92vw);
    max-height: 82vh;
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .managed-inspect-subtitle {
    font-size: 12px;
    color: var(--color-text-muted);
  }
  .managed-inspect-body {
    padding: 0 20px 20px;
    min-height: 0;
    overflow: auto;
  }
  .managed-diff-content {
    border: 1px solid var(--border-color);
  }
  .diff-content { background: var(--bg-card); border-radius: 8px; overflow: hidden; }
  .diff-header { display: flex; justify-content: space-between; padding: 10px 16px; border-bottom: 1px solid var(--border-color); }
  .diff-label { font-size: 11px; color: var(--color-text-muted); }
  .diff-lines { font-family: var(--font-mono); font-size: 12px; line-height: 1.6; max-height: 55vh; overflow-y: auto; }
  .diff-line { display: flex; padding: 1px 16px; }
  .diff-line.delete { background: color-mix(in srgb, var(--color-danger) 8%, transparent); color: var(--color-danger); }
  .diff-line.insert { background: color-mix(in srgb, var(--color-success) 8%, transparent); color: var(--color-success); }
  .diff-line.equal { color: var(--color-text-muted); }
  .diff-sign { width: 16px; flex-shrink: 0; user-select: none; }
  .diff-text { white-space: pre-wrap; word-break: break-all; }

  /* 页头 .header-actions 间距见 app.css --header-actions-gap（勿在此用 gap:10 覆盖） */
  /* Refresh btn & spin — defined in app.css */
  :global(.lucide) { display: block; flex-shrink: 0; }
  @keyframes spin { 100% { transform: rotate(360deg); } }
  /* Overlay */


  /* Custom rules section */
  .custom-rules-section {
    flex: 1 1 0;
    min-height: 0;
    margin-top: 0;
    padding-top: 0;
    display: flex;
    flex-direction: column;
  }
  .custom-rules-empty { font-size: 12px; color: var(--color-text-muted); opacity: 0.5; padding: 20px 0; text-align: center; }
  .custom-rule-detail {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .crm-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 20px 20px 16px 20px;
    flex-shrink: 0;
  }
  .crm-header-left { display: flex; gap: 16px; min-width: 0; align-items: flex-start; }
  /* 中性色块 */
  .crm-icon-box {
    width: 40px;
    height: 40px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    background: var(--bg-hover);
    color: var(--color-text-muted);
  }
  .crm-meta { min-width: 0; display: flex; flex-direction: column; gap: 6px; margin-top: 2px; }
  .crm-title-row { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .crm-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--color-text-main);
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .crm-title-ph { color: var(--color-text-muted); opacity: 0.65; font-weight: 500; }
  .file-viewer-title-input {
    max-width: 320px;
    font-weight: 600;
  }
  .custom-rule-detail .file-viewer-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-main);
  }
  .file-viewer-inline-status {
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
  .custom-rule-edit-body {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .crm-fields-well.custom-rule-targets-panel {
    flex: 0 0 auto;
    min-height: 0;
    margin: 0 18px 14px;
    overflow: hidden;
    border-top: 1px solid var(--border-color);
    border-radius: 0;
    background: transparent;
    padding: 10px 0 0;
    gap: 8px;
  }
  .crm-targets-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .crm-targets-header .crm-section-label {
    margin-bottom: 0;
  }
  .crm-targets-header .file-viewer-btn {
    flex-shrink: 0;
  }
  .crm-fields-well {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    background: var(--bg-group);
    border-radius: 12px;
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .crm-section-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--color-text-muted);
    margin-bottom: 8px;
  }
  .crm-targets-section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 8px;
  }
  .crm-targets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-height: 62px;
    overflow-y: auto;
    padding-right: 4px;
    align-content: flex-start;
  }
  .custom-rule-targets-panel .l2-tab {
    min-height: 28px;
    padding: 0 9px;
    gap: 4px;
    border-radius: 8px;
    font-size: 11px;
  }

  .rule-tree-context-menu {
    position: fixed;
    z-index: 2600;
    width: 190px;
    padding: 4px;
    border-radius: 12px;
    background: var(--bg-menu);
    box-shadow: var(--shadow-popover);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rule-tree-context-menu__item {
    width: 100%;
    min-height: 30px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--color-text-main);
    font-size: 12px;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }

  .rule-tree-context-menu__item:hover {
    background: var(--bg-hover);
  }

  .rule-tree-context-menu__item--danger {
    color: var(--color-danger);
  }

  .rule-tree-context-menu__item--danger:hover {
    background: color-mix(in srgb, var(--color-danger) 10%, transparent);
  }

  .rule-tree-name-modal {
    width: min(420px, calc(100vw - 32px));
  }

  .rule-tree-name-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

</style>
