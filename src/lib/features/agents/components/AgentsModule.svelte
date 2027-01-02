<script>
  // Purpose: Show what one agent loads, with or without a project.
  import { RefreshCw } from "lucide-svelte";
  import { onMount, tick, untrack } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ProtectedToolSelector from "$lib/shared/components/ProtectedToolSelector.svelte";
  import { activeToolId, activeView, chosenMembers, findMember, loadTools, managedToolIds, managedTools, MemberPicker, pendingSubTab, shownMember } from "$lib/features/tools/index.js";
  import { requestedSkill } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { RemovePluginDialog } from "$lib/features/discover/index.js";
  import { requestedServer } from "$lib/features/mcp/index.js";
  import { requestedRule } from "$lib/features/rules/index.js";
  import AttentionList from "./AttentionList.svelte";
  import ConfigSection from "./ConfigSection.svelte";
  import ContextFileDialog from "./ContextFileDialog.svelte";
  import ContextSection from "./ContextSection.svelte";
  import DeletePluginDialog from "./DeletePluginDialog.svelte";
  import HookSection from "./HookSection.svelte";
  import PluginSection from "./PluginSection.svelte";
  import ProjectPicker from "./ProjectPicker.svelte";
  import { getAgentContext, listAgentProjects } from "../api/agents.js";
  import { listConfigFiles } from "../api/configFiles.js";
  import { getDashboard, scanProblemSources } from "../api/overview.js";
  import { folderName, hasAgentPage, hookName, markShared, skillFolder } from "../domain/agentContext.js";
  import { collectProblems, ignoreProblem, ignoredProblems, problemsOf } from "../domain/attention.js";
  import { configItems } from "../domain/configFiles.js";
  import { agentProject, forgetProject, recentProjects, rememberProject } from "../stores/agentProject.js";
  import { compareCopies, openBrokenLink, openProblem } from "../stores/openProblem.js";
  import { keepOverview, lastOverview } from "../stores/overview.js";

  let agents = $derived($managedTools);
  let agent = $derived(agents.find((tool) => tool.id === $activeToolId) || agents[0] || null);
  let agentId = $derived(agent?.id || "");
  // `hermes-agent:coder` for a member with files of its own, and the id of the agent otherwise.
  let address = $derived(shownMember(agent, $chosenMembers));
  let member = $derived(agent && findMember([agent], address));
  // The members of OpenClaw share their servers, plugins and configuration, which belong to the agent.
  let settingsId = $derived(member && !member.own_settings ? agentId : address);
  let several = $derived((agent?.members?.length || 0) > 1);
  let shownName = $derived(member && several ? `${agent.name} · ${member.name}` : agent?.name || "");
  let ownFolder = $derived(member && several && !member.own_settings ? member.root : "");
  // What an agent the user added loads is unknown. Its configuration files can still be edited.
  let known = $derived(hasAgentPage(agentId));
  let projectName = $derived($agentProject ? folderName($agentProject) : "");

  /** @type {any} */
  let context = $state(null);
  let error = $state("");
  let configs = $state.raw(/** @type {any[] | null} */ (null));
  let configError = $state("");
  let configRequest = 0;
  let refreshing = $state(false);
  let projects = $state(/** @type {string[]} */ ([]));
  let request = 0;
  let pageLoad = Promise.resolve();
  /** @type {any} */
  let showing = $state.raw(null);
  /** @type {any} */
  let dialog = $state(null);
  /** The plugin somebody may uninstall. @type {{ id: string, name: string, path: string, own?: boolean } | null} */
  let removing = $state.raw(null);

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
    const folder = ownFolder, common = agent?.config_dir || "";
    try {
      const next = await getAgentContext(toolId, project);
      if (current !== request) return;
      context = {
        ...next, rules: markShared(next.rules, folder, common), skills: markShared(next.skills, folder, common), mcp: markShared(next.mcp, folder, common),
        hooks: next.hooks && markShared(next.hooks, folder, common), plugins: next.plugins && markShared(next.plugins, folder, common),
      };
      error = "";
      if (project) rememberProject(project);
    } catch (cause) {
      if (current !== request) return;
      context = null;
      const unavailable = String(cause) === "project_unavailable";
      // The member was deleted, and the list of agents does not say so yet.
      if (String(cause) === "member_gone") void loadTools().catch(() => {});
      error = String(cause) === "member_gone" ? $t("tools.member.gone") : unavailable ? $t("agents.project.unavailable") : $t("agents.failed", { err: cause });
      if (unavailable && project) forgetProject(project);
    }
  }

  /** @param {string} toolId */
  async function loadConfigs(toolId) {
    const current = ++configRequest;
    const folder = ownFolder, common = agent?.config_dir || "";
    try {
      const found = await listConfigFiles(toolId);
      if (current !== configRequest) return;
      configs = markShared(configItems(agentId, found), folder, common);
      configError = "";
    } catch (cause) {
      if (current !== configRequest) return;
      configs = null;
      configError = String(cause);
    }
  }

  /** @param {string | null} project */
  async function loadPage(project) {
    await Promise.all([known ? load(address, project) : null, loadConfigs(settingsId)]);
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
    // Home names the section whose number was selected.
    const section = $pendingSubTab;
    pendingSubTab.set(null);
    void loadProjects();
    if (section) void tick().then(() => pageLoad).then(tick).then(() => content?.querySelector(`[data-section="${section}"]`)?.scrollIntoView({ block: "start" }));
  });

  $effect(() => {
    if (!agentId) return;
    void [address, settingsId];
    // An answer for the agent before must not appear under this one.
    request += 1;
    context = null;
    error = "";
    configs = null;
    configError = "";
    showing = null;
    removing = null;
    pageLoad = loadPage($agentProject);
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
      await Promise.all([loadPage($agentProject).then(() => loadOverview(managedKey, true)), loadProjects()]);
    } finally {
      setTimeout(() => (refreshing = false), 400);
    }
  }

  /** The window stays open. What is behind it follows the file. */
  function afterSave() {
    // The Rules page takes its files from the list of tools, and the settings of OpenCode can name some.
    const listed = showing.kind === "rules" ? showing.item.origin === "personal" : showing.kind === "config" && agentId === "opencode";
    if (listed) void loadTools().catch(() => {});
    void loadPage($agentProject).then(() => loadOverview(managedKey, true));
  }

  /** What a plugin brings goes with it, so it is removed as a whole. @param {any} item */
  function pluginOf(item) {
    const same = item.plugin ? (context?.plugins || []).filter((/** @type {any} */ plugin) => plugin.name === item.plugin) : [];
    const own = same.length === 1 ? same[0] : same.find((/** @type {any} */ plugin) => item.path === plugin.path || item.path.startsWith(`${plugin.path}/`));
    return own?.id || own?.own ? own : null;
  }

  /** @param {any} plugin */
  function startRemoving(plugin) {
    // The keyboard can still reach the list behind the window, whose command may be running.
    if (removing) return;
    showing = null;
    removing = plugin;
  }

  function afterRemoving() {
    void loadTools().catch(() => {});
    void loadPage($agentProject).then(() => loadOverview(managedKey, true));
  }

  /** Leaves this page for the one that can also create, share or remove. */
  function manageShown() {
    const { kind, item } = showing;
    if (kind === "rules") requestedRule.set({ toolId: address, path: item.path });
    else requestedServer.set({ toolId: settingsId, path: item.path, name: item.name });
    activeToolId.set(agentId);
    pendingSubTab.set("tool");
    activeView.set(kind);
  }

  /** @param {any} item @param {string} [tab] @param {string} [action] */
  function openSkill(item, tab = "content", action = "") {
    requestedSkill.set({ path: skillFolder(item), name: folderName(skillFolder(item)), tab, action });
  }

  // The user's own skills open where they can be changed. Everything else opens for reading.
  /** @param {string} kind @param {any} item */
  function openerFor(kind, item) {
    if (kind === "hooks") return () => (showing = { kind, item: { ...item, name: hookName($t, item) } });
    if (item.reason === "broken_link") return null;
    const managed = kind === "skills" && (item.origin === "personal" || item.origin === "shared")
      && item.path.endsWith("/SKILL.md") && !["nested", "missing_header"].includes(item.reason);
    return managed ? () => openSkill(item) : () => (showing = { kind, item });
  }

  /** @param {any} item */
  function openConfig(item) {
    showing = { kind: "config", item };
  }

  export function focusModuleSearch() {
    dialog?.focusSearch();
  }

  /** @param {any} item */
  function skillAction(item) {
    if (item.reason === "shared_not_read" && item.origin === "shared") {
      return { label: $t("agents.action.add"), run: () => openSkill(item, "install", `add:${address}`) };
    }
    if (item.reason === "broken_link" && (item.origin === "personal" || item.origin === "shared")) {
      return { label: $t("agents.action.resolve"), run: () => openBrokenLink(skillFolder(item), folderName(skillFolder(item))) };
    }
    return null;
  }

  /** @param {any} item */
  function compareFor(item) {
    const problem = differing.get(skillFolder(item));
    return problem ? () => compareCopies(problem) : null;
  }

  /** Who the change is for: the member, or the agent for what its members share. @param {string} kind @param {any} item */
  function ownerOf(kind, item) {
    return kind === "config" || kind === "mcp" && item.origin === "personal" || item.everyone ? settingsId : address;
  }

  /** @param {any} problem */
  function memberWith(problem) {
    return problem.toolIds.length === 1 && findMember([agent], problem.toolIds[0])?.name || "";
  }

  /** @type {HTMLElement | null} */
  let content = $state(null);

  /** @param {any} problem */
  function resolve(problem) {
    const config = problem.view === "config" && problem.toolIds[0] === settingsId && configs?.find((item) => item.path === problem.path);
    if (config) return openConfig(config);
    openProblem(problem);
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

  /** Two marketplaces may offer a plugin with the same name, told apart by their folders. @param {any} plugin */
  function pluginContent({ name, path }) {
    const alone = context.plugins.filter((/** @type {any} */ plugin) => plugin.name === name).length === 1;
    /** @param {any[]} items */
    const of = (items) => items.filter((item) => item.plugin === name && (alone || item.path === path || item.path.startsWith(`${path}/`)));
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
        <MemberPicker {agent} />
        {#if known}<ProjectPicker {projects} recent={$recentProjects} value={$agentProject} onSelect={(path) => agentProject.set(path)} />{/if}
      </div>
    </div>
  {/if}

  <div class="view-scroll-content" bind:this={content}>
    {#if !agent}
      <PrimaryState message={$t("agents.unsupported")} detail={$t("agents.unsupported_detail")} />
    {:else if known ? !context && !error : !configs && !configError}
      <PrimaryState message={$t("common.loading")} />
    {:else}
      {#if agentProblems.length}
        <AttentionList
          problems={agentProblems} toolName={() => agent.name} member={memberWith} single onOpen={resolve}
          onIgnore={(problem) => (ignored = ignoreProblem(problem.key, allProblems))}
        />
      {/if}
      {#if !known}
        <p class="note">{$t("agents.custom", { agent: agent.name })}</p>
      {:else if error}
        <PrimaryState message={error} tone="error" />
      {:else}
        {#key `${address}:${$agentProject}`}
          <ContextSection kind="rules" items={context.rules} unknown={unknownFor("rules")} agent={agent.name} {projectName} onOpen={openerFor} />
          <ContextSection
            kind="skills" {...apart(context.skills)} unknown={unknownFor("skills")} agent={agent.name} {projectName}
            hidesBuiltin={agentId === "claude-code"} listFull={context.skillListFull} onOpen={openerFor} actionFor={skillAction} {compareFor}
          />
          <ContextSection kind="mcp" {...apart(context.mcp)} unknown={unknownFor("mcp")} agent={agent.name} {projectName} onOpen={openerFor} />
          {#if context.hooks}
            {@const { items, fromPlugins } = apart(context.hooks)}
            <HookSection hooks={items} {fromPlugins} unknown={unknownFor("hooks")} agent={agent.name} onOpen={openerFor} />
          {/if}
          {#if context.plugins}
            <PluginSection plugins={context.plugins} unknown={unknownFor("plugins")} agent={agent.name} contentOf={pluginContent} onOpen={openerFor} onRemove={startRemoving} />
          {/if}
        {/key}
      {/if}
      <ConfigSection items={configs} error={configError} {agent} inProject={known && Boolean($agentProject)} onOpen={openConfig} />
      {#if context}<p class="footnote">{$t("agents.footnote", { agent: agent.name })}</p>{/if}
    {/if}
  </div>
</div>

{#if showing}
  {@const plugin = pluginOf(showing.item)}
  {@const owner = ownerOf(showing.kind, showing.item)}
  <ContextFileDialog
    bind:this={dialog} kind={showing.kind} item={showing.item} agent={{ ...agent, name: shownName }} {owner} project={$agentProject} onRemovePlugin={plugin && (() => startRemoving(plugin))} ownPlugin={Boolean(plugin?.own)}
    onClose={() => (showing = null)} onManage={manageShown} onSaved={afterSave}
  />
{/if}

{#if removing?.own}
  <DeletePluginDialog agent={settingsId} agentName={shownName} plugin={removing} onClose={() => (removing = null)} onChanged={afterRemoving} />
{:else if removing}
  <RemovePluginDialog agent={settingsId} agentName={shownName} id={removing.id} name={removing.name} onClose={() => (removing = null)} onChanged={afterRemoving} />
{/if}

<style>
  .context-bar { display: flex; align-items: flex-start; gap: 12px; }
  .agent-choice { flex: 1; min-width: 0; }
  .note { margin: 0 2px 20px; font-size: 12px; color: var(--color-text-muted); }
  .footnote { margin: 0 2px; font-size: 11px; color: var(--color-text-muted); }
</style>
