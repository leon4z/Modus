<script>
  // Purpose: Show what one agent loads, with or without a project, without changing any file.
  import { RefreshCw, X } from "lucide-svelte";
  import { onMount } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ProtectedToolSelector from "$lib/shared/components/ProtectedToolSelector.svelte";
  import { activeToolId, activeView, managedTools, pendingSubTab } from "$lib/features/tools/index.js";
  import { requestedSkill } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { requestedServer } from "$lib/features/mcp/index.js";
  import { requestedRule } from "$lib/features/rules/index.js";
  import ContextFileDialog from "./ContextFileDialog.svelte";
  import ContextSection from "./ContextSection.svelte";
  import HookSection from "./HookSection.svelte";
  import PluginSection from "./PluginSection.svelte";
  import ProjectPicker from "./ProjectPicker.svelte";
  import { getAgentContext, listAgentProjects } from "../api/agents.js";
  import { folderName, hasAgentPage, skillFolder } from "../domain/agentContext.js";
  import { agentProject, forgetProject, recentProjects, rememberProject } from "../stores/agentProject.js";

  let agents = $derived($managedTools.filter((tool) => hasAgentPage(tool.id)));
  let agent = $derived(agents.find((tool) => tool.id === $activeToolId) || agents[0] || null);
  let agentId = $derived(agent?.id || "");
  let projectName = $derived($agentProject ? folderName($agentProject) : "");

  /** @type {any} */
  let context = $state(null);
  let error = $state("");
  let refreshing = $state(false);
  let plugin = $state("");
  let projects = $state(/** @type {string[]} */ ([]));
  let request = 0;
  /** @type {any} */
  let showing = $state.raw(null);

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
    plugin = "";
    showing = null;
    void load(agentId, $agentProject);
  });

  export async function refreshModule() {
    if (refreshing || !agentId) return;
    refreshing = true;
    try {
      await Promise.all([load(agentId, $agentProject), loadProjects()]);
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

  /** @param {any[]} items */
  function shown(items) {
    return plugin ? items.filter((item) => item.plugin === plugin) : items;
  }

  /** @param {string} section */
  function unknownFor(section) {
    return plugin ? [] : context.unknown.filter((/** @type {any} */ source) => source.section === section);
  }

  /** @param {string} name */
  function showPlugin(name) {
    plugin = name;
  }

  /** @param {string} name */
  function pluginContent(name) {
    /** @param {any[]} items */
    const count = (items) => items.filter((item) => item.plugin === name).length;
    return { skills: count(context.skills), mcp: count(context.mcp), hooks: count(context.hooks || []) };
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

  <div class="view-scroll-content">
    {#if !agent}
      <PrimaryState message={$t("agents.unsupported")} detail={$t("agents.unsupported_detail")} />
    {:else if error}
      <PrimaryState message={error} tone="error" />
    {:else if !context}
      <PrimaryState message={$t("common.loading")} />
    {:else}
      {#key `${agentId}:${$agentProject}:${plugin}`}
        {#if plugin}
          <div class="plugin-filter">
            <span>{$t("agents.plugin.only", { name: plugin })}</span>
            <button type="button" class="file-viewer-btn" onclick={() => (plugin = "")}>
              <X size={12} strokeWidth={1.8} />{$t("agents.plugin.all")}
            </button>
          </div>
        {:else}
          <ContextSection kind="rules" items={context.rules} unknown={unknownFor("rules")} agent={agent.name} {projectName} onOpen={openerFor} />
        {/if}
        <ContextSection
          kind="skills" items={shown(context.skills)} unknown={unknownFor("skills")} agent={agent.name} {projectName}
          hidesBuiltin={agentId === "claude-code"} listFull={!plugin && context.skillListFull} expandAll={Boolean(plugin)} onOpen={openerFor} actionFor={skillAction}
          onPlugin={plugin ? null : showPlugin}
        />
        <ContextSection
          kind="mcp" items={shown(context.mcp)} unknown={unknownFor("mcp")} agent={agent.name} {projectName}
          onOpen={openerFor} onPlugin={plugin ? null : showPlugin}
        />
        {#if context.hooks && (!plugin || shown(context.hooks).length)}
          <HookSection hooks={shown(context.hooks)} unknown={unknownFor("hooks")} agent={agent.name} onPlugin={plugin ? null : showPlugin} />
        {/if}
        {#if !plugin && context.plugins}
          <PluginSection plugins={context.plugins} unknown={unknownFor("plugins")} agent={agent.name} contentOf={pluginContent} onOpen={showPlugin} />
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
  .plugin-filter { display: flex; align-items: center; justify-content: space-between; margin-bottom: 16px; font-size: 13px; }
  .footnote { margin: 0 2px; font-size: 11px; color: var(--color-text-muted); }
</style>
