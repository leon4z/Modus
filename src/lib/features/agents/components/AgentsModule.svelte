<script>
  // Purpose: Show what one agent loads, with or without a project, without changing any file.
  import { RefreshCw } from "lucide-svelte";
  import { onMount, tick, untrack } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ProtectedToolSelector from "$lib/shared/components/ProtectedToolSelector.svelte";
  import { activeToolId, activeView, managedToolIds, managedTools, pendingSubTab } from "$lib/features/tools/index.js";
  import { requestedSkill } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { requestedServer } from "$lib/features/mcp/index.js";
  import { requestedRule } from "$lib/features/rules/index.js";
  import AttentionList from "./AttentionList.svelte";
  import ContextFileDialog from "./ContextFileDialog.svelte";
  import ContextSection from "./ContextSection.svelte";
  import HookSection from "./HookSection.svelte";
  import PluginSection from "./PluginSection.svelte";
  import ProjectPicker from "./ProjectPicker.svelte";
  import { getAgentContext, listAgentProjects } from "../api/agents.js";
  import { getDashboard, scanProblemSources } from "../api/overview.js";
  import { folderName, hasAgentPage, skillFolder } from "../domain/agentContext.js";
  import { collectProblems, ignoreProblem, ignoredProblems, problemsOf } from "../domain/attention.js";
  import { agentProject, forgetProject, recentProjects, rememberProject } from "../stores/agentProject.js";
  import { compareCopies, openProblem } from "../stores/openProblem.js";
  import { keepOverview, lastOverview } from "../stores/overview.js";

  let agents = $derived($managedTools.filter((tool) => hasAgentPage(tool.id)));
  let agent = $derived(agents.find((tool) => tool.id === $activeToolId) || agents[0] || null);
  let agentId = $derived(agent?.id || "");
  let projectName = $derived($agentProject ? folderName($agentProject) : "");

  /** @type {any} */
  let context = $state(null);
  let error = $state("");
  let refreshing = $state(false);
  let projects = $state(/** @type {string[]} */ ([]));
  let request = 0;
  let pageLoad = Promise.resolve();
  /** @type {any} */
  let showing = $state.raw(null);

  let managedKey = $derived($managedToolIds.join("|"));
  let overview = $state.raw(lastOverview($managedToolIds.join("|")));
  let overviewRequest = 0;
  let ignored = $state(ignoredProblems());
  let allProblems = $derived(overview
    ? collectProblems({ tools: overview.data.tools, skills: overview.skills, ruleTargets: overview.ruleTargets }) : []);
  let problems = $derived(allProblems.filter((problem) => !ignored.includes(problem.key)));
  // The same list Home counts on the card of this agent, whatever project is chosen here.
  let agentProblems = $derived(problemsOf(problems, agentId));
  let differing = $derived(new Map(problems.flatMap((problem) => (problem.paths || []).map((/** @type {string} */ path) => [path, problem]))));

  /** @param {string} toolId @param {string | null} project */
  async function load(toolId, project) {
    const current = ++request;
    try {
      const next = await getAgentContext(toolId, project);
      if (current !== request) return;
      context = next;
      error = "";
      if (project) rememberProject(project);
    } catch (cause) {
      if (current !== request) return;
      context = null;
      const unavailable = String(cause) === "project_unavailable";
      error = unavailable ? $t("agents.project.unavailable") : $t("agents.failed", { err: cause });
      if (unavailable && project) forgetProject(project);
    }
  }

  /** Reads every agent, so it follows what the page itself needs. @param {string} key @param {boolean} [force] */
  async function loadOverview(key, force = false) {
    const current = ++overviewRequest;
    try {
      const [data, sources] = await Promise.all([getDashboard(), scanProblemSources(force)]);
      if (current !== overviewRequest) return;
      overview = { managedKey: key, data, ...sources };
      keepOverview(overview);
    } catch (cause) {
      console.error("Agent problems error:", cause);
    }
  }

  async function loadProjects() {
    projects = await listAgentProjects().catch(() => projects);
  }

  onMount(() => {
    pendingSubTab.set(null);
    void loadProjects();
  });

  $effect(() => {
    if (!agentId) return;
    context = null;
    showing = null;
    pageLoad = load(agentId, $agentProject);
  });

  $effect(() => {
    const key = managedKey;
    untrack(() => {
      overview = lastOverview(key);
      void pageLoad.then(() => { if (key === managedKey) return loadOverview(key); });
    });
    // An answer that arrives after leaving must not replace what a later visit has kept.
    return () => { overviewRequest += 1; };
  });

  export async function refreshModule() {
    if (refreshing || !agentId) return;
    refreshing = true;
    try {
      await Promise.all([load(agentId, $agentProject).then(() => loadOverview(managedKey, true)), loadProjects()]);
    } finally {
      setTimeout(() => (refreshing = false), 400);
    }
  }

  /** Leaves this page for the one that can edit the file. */
  function editShown() {
    const { kind, item } = showing;
    if (kind === "rules") requestedRule.set({ toolId: agentId, path: item.path });
    else requestedServer.set({ toolId: agentId, path: item.path, name: item.name });
    activeToolId.set(agentId);
    pendingSubTab.set("tool");
    activeView.set(kind);
  }

  /** @param {any} item @param {string} [tab] @param {string} [action] */
  function openSkill(item, tab = "content", action = "") {
    requestedSkill.set({ path: skillFolder(item), name: folderName(skillFolder(item)), tab, action });
  }

  // Only the user's own files open. Everything else has a menu to find the file.
  /** @param {string} kind @param {any} item */
  function openerFor(kind, item) {
    if (kind === "skills") {
      const own = item.origin === "personal" || item.origin === "shared";
      return own && item.path.endsWith("/SKILL.md") ? () => openSkill(item) : null;
    }
    return item.origin === "personal" ? () => (showing = { kind, item }) : null;
  }

  /** @param {any} item */
  function skillAction(item) {
    if (item.reason === "shared_not_read" && item.origin === "shared") {
      return { label: $t("agents.action.add"), run: () => openSkill(item, "install", `add:${agentId}`) };
    }
    if (item.reason === "broken_link" && (item.origin === "personal" || item.origin === "shared")) {
      return { label: $t("agents.action.resolve"), run: () => openSkill(item, "install") };
    }
    return null;
  }

  /** @param {any} item */
  function compareFor(item) {
    const problem = differing.get(skillFolder(item));
    return problem ? () => compareCopies(problem) : null;
  }

  /** @type {HTMLElement | null} */
  let content = $state(null);

  /** @param {any} problem */
  async function resolve(problem) {
    if (problem.kind !== "hooks") return openProblem(problem);
    await tick();
    content?.querySelector("[data-hook-problem]")?.scrollIntoView({ block: "center" });
  }

  /** Whether the plugin list shows it. Anything else must stay visible in its own section. @param {any} item */
  function isListedWithPlugin(item) {
    return Boolean(item.plugin) && (context.plugins || []).some((/** @type {any} */ plugin) => plugin.name === item.plugin);
  }

  /** @param {any[]} items */
  function apart(items) {
    return { items: items.filter((item) => !isListedWithPlugin(item)), fromPlugins: items.filter(isListedWithPlugin) };
  }

  /** @param {string} section */
  function unknownFor(section) {
    return context.unknown.filter((/** @type {any} */ source) => source.section === section);
  }

  /** @param {string} name */
  function pluginContent(name) {
    /** @param {any[]} items */
    const of = (items) => items.filter((item) => item.plugin === name);
    return { skills: of(context.skills), mcp: of(context.mcp), hooks: of(context.hooks || []) };
  }
</script>

<div class="view-panel">
  <div class="view-fixed-header">
    <div class="view-header" data-tauri-drag-region>
      <h2 data-tauri-drag-region>{$t("sidebar.agents")}</h2>
      <div class="header-actions">
        <button type="button" class="refresh-btn" disabled={refreshing} onclick={refreshModule} aria-label={$t("global.action.refresh")}>
          <RefreshCw size={14} strokeWidth={1.8} class={refreshing ? "spin" : ""} />
        </button>
      </div>
    </div>
  </div>

  {#if agent}
    <div class="view-pinned-toolbar">
      <div class="context-bar">
        <div class="agent-choice">
          <ProtectedToolSelector
            tools={agents}
            activeToolId={agentId}
            ariaLabel={$t("sidebar.agents")}
            onSelect={(/** @type {string} */ id) => activeToolId.set(id)}
          />
        </div>
        <ProjectPicker {projects} recent={$recentProjects} value={$agentProject} onSelect={(path) => agentProject.set(path)} />
      </div>
    </div>
  {/if}

  <div class="view-scroll-content" bind:this={content}>
    {#if !agent}
      <PrimaryState message={$t("agents.unsupported")} detail={$t("agents.unsupported_detail")} />
    {:else if error}
      <PrimaryState message={error} tone="error" />
    {:else if !context}
      <PrimaryState message={$t("common.loading")} />
    {:else}
      {#if agentProblems.length}
        <AttentionList
          problems={agentProblems} toolName={() => agent.name} single onOpen={resolve}
          onIgnore={(problem) => (ignored = ignoreProblem(problem.key, allProblems))}
        />
      {/if}
      {#key `${agentId}:${$agentProject}`}
        <ContextSection kind="rules" items={context.rules} unknown={unknownFor("rules")} agent={agent.name} {projectName} onOpen={openerFor} />
        <ContextSection
          kind="skills" {...apart(context.skills)} unknown={unknownFor("skills")} agent={agent.name} {projectName}
          hidesBuiltin={agentId === "claude-code"} listFull={context.skillListFull} onOpen={openerFor} actionFor={skillAction} {compareFor}
        />
        <ContextSection kind="mcp" {...apart(context.mcp)} unknown={unknownFor("mcp")} agent={agent.name} {projectName} onOpen={openerFor} />
        {#if context.hooks}
          {@const { items, fromPlugins } = apart(context.hooks)}
          <HookSection hooks={items} {fromPlugins} unknown={unknownFor("hooks")} agent={agent.name} />
        {/if}
        {#if context.plugins}
          <PluginSection plugins={context.plugins} unknown={unknownFor("plugins")} agent={agent.name} contentOf={pluginContent} />
        {/if}
      {/key}
      <p class="footnote">{$t("agents.footnote", { agent: agent.name })}</p>
    {/if}
  </div>
</div>

{#if showing}
  <ContextFileDialog kind={showing.kind} item={showing.item} {agent} onClose={() => (showing = null)} onEdit={editShown} />
{/if}

<style>
  .context-bar { display: flex; align-items: flex-start; gap: 12px; }
  .agent-choice { flex: 1; min-width: 0; }
  .footnote { margin: 0 2px; font-size: 11px; color: var(--color-text-muted); }
</style>
