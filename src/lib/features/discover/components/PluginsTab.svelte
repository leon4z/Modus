<script>
  // Purpose: Browse the plugins each agent offers, then read, install or uninstall them.
  import { onMount, untrack } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { activeToolId, activeView, managedTools, tools } from "$lib/features/tools/index.js";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import CatalogCards from "./CatalogCards.svelte";
  import CategoryChips from "./CategoryChips.svelte";
  import InstallCliDialog from "./InstallCliDialog.svelte";
  import InstallPluginDialog from "./InstallPluginDialog.svelte";
  import Notice from "./Notice.svelte";
  import PluginDetail from "./PluginDetail.svelte";
  import RemovePluginDialog from "./RemovePluginDialog.svelte";
  import SearchField from "./SearchField.svelte";
  import { listPlugins } from "../api/discover.js";
  import { CLI_ONLY, CLI_SETUP, filterPlugins, PLUGIN_AGENTS, pluginAgents, pluginErrorKey, pluginGroup, pluginGroups, pluginRow } from "../domain/plugins.js";

  /** @type {{ active: boolean }} */
  let { active } = $props();

  let agents = $derived(pluginAgents($managedTools));
  let chosen = $state("");
  let agent = $derived(agents.includes(chosen) ? chosen : agents[0]);
  let query = $state("");
  let group = $state("");
  // Kept per agent, so that switching back shows the list at once.
  let lists = $state.raw(/** @type {Record<string, { program: boolean, read_only: boolean, by_name: boolean, plugins: any[] }>} */ ({}));
  let errors = $state.raw(/** @type {Record<string, string>} */ ({}));
  /** @type {{ step: "read" | "install" | "remove", agent: string, plugin: any } | null} */
  let opened = $state.raw(null);
  /** The agent whose command line is about to be installed. */
  let settingUp = $state("");
  /** @type {HTMLInputElement | undefined} */
  let input = $state();

  let list = $derived(lists[agent]);
  let groups = $derived(pluginGroups(list?.plugins || []));
  let shown = $derived(filterPlugins(list?.plugins || [], group, query).map((plugin) => pluginRow(agent, plugin, $locale)));

  /** @param {string} id */
  function nameOf(id) {
    return $tools.find((/** @type {any} */ tool) => tool.id === id)?.name || PLUGIN_AGENTS[id];
  }

  // The pages of publishers show plugins of these two.
  onMount(() => ["claude-code", "codex"].forEach((id) => void load(id)));

  // The other lists come from the network, so each waits until somebody looks at it.
  $effect(() => {
    const id = agent;
    if (active) untrack(() => { if (!lists[id] && !errors[id]) void load(id); });
  });

  const loading = new Set();
  /** @param {string} id */
  async function load(id) {
    if (loading.has(id)) return;
    loading.add(id);
    try {
      const found = await listPlugins(id);
      lists = { ...lists, [id]: found };
      errors = { ...errors, [id]: "" };
    } catch (cause) {
      errors = { ...errors, [id]: String(cause) };
    } finally {
      loading.delete(id);
    }
  }

  /** @param {string} id */
  function choose(id) {
    chosen = id;
    group = "";
  }

  /** @param {any} row */
  export function tagOf({ plugin }) {
    if (plugin.state === "account") return $t("discover.plugin.from_account");
    if (plugin.state === "yes") return $t("discover.copy.same");
    return plugin.category ? $t(`discover.plugin.group.${pluginGroup(plugin)}`) : "";
  }

  /** @param {string} id @param {any} plugin */
  function canChange(id, plugin) {
    if (!lists[id]?.program || plugin.state === "account") return false;
    return plugin.state === "yes" ? !lists[id].by_name : !lists[id].read_only;
  }

  /** @param {any} row */
  export function actionOf({ name, plugin, agent: id }) {
    if (!canChange(id, plugin)) return null;
    return plugin.state === "yes"
      ? { label: $t("discover.plugin.remove"), title: $t("discover.plugin.remove_named", { name }) }
      : { label: $t("discover.add"), title: $t("discover.add_named", { name }) };
  }

  /** @param {string} agentId @param {string} id @param {string} state */
  function onChanged(agentId, id, state) {
    const list = lists[agentId];
    if (list) lists = { ...lists, [agentId]: { ...list, plugins: list.plugins.map((plugin) => (plugin.id === id ? { ...plugin, state } : plugin)) } };
  }

  /** @param {any} row */
  export function view({ agent: id, plugin }) {
    // The keyboard can still reach the list behind the window, whose command may be running.
    if (!opened) opened = { step: "read", agent: id, plugin };
  }

  /** @param {any} row */
  export function startChanging({ agent: id, plugin }) {
    if (!opened) opened = { step: plugin.state === "yes" ? "remove" : "install", agent: id, plugin };
  }

  /** The named plugins of one agent, as far as its list has them. @param {string} id @param {string[]} names */
  export function find(id, names) {
    const plugins = names.map((name) => lists[id]?.plugins.find((plugin) => plugin.name === name)).filter(Boolean);
    return {
      rows: plugins.map((plugin) => ({ ...pluginRow(id, plugin, $locale), id: `${id}/${plugin.id}`, by: nameOf(id) })),
      error: !lists[id] && errors[id] ? $t(pluginErrorKey(errors[id]), { err: errors[id], agent: nameOf(id) }) : "",
      loading: !lists[id] && !errors[id],
    };
  }

  /** @param {string} id */
  function openAgent(id) {
    opened = null;
    activeToolId.set(id);
    activeView.set("agents");
  }

  /** The search box, which the page puts in its toolbar. */
  export function searchBox() {
    return search;
  }

  export function focusSearch() {
    input?.focus();
  }

  /** Looks again at what is installed, in every list that was opened. */
  export function recheck() {
    new Set([...Object.keys(lists), ...Object.keys(errors)]).forEach((id) => void load(id));
  }

  export function refresh() {
    // Shows that something happens when the last try failed.
    errors = { ...errors, [agent]: "" };
    void load(agent);
  }
</script>

{#snippet search()}
  <SearchField bind:value={query} bind:input label={$t("discover.plugin.placeholder")} onClear={() => { query = ""; input?.focus(); }} />
{/snippet}

<div class="view-scroll-content" hidden={!active}>
  <div class="agents" role="group" aria-label={$t("discover.agents")}>
    {#each agents as id (id)}
      <button type="button" class:active={agent === id} aria-pressed={agent === id} onclick={() => choose(id)}>
        <ToolIcon toolId={id} size={16} />{nameOf(id)}
      </button>
    {/each}
  </div>
  {#if list}
    {#if list.read_only}<p class="hint">{$t("discover.plugin.read_only", { agent: nameOf(agent) })}</p>
    {:else if !list.program}
      <Notice info>
        {$t(CLI_SETUP[agent] ? "discover.cli.shared" : CLI_ONLY.has(agent) ? "discover.cli.only" : "discover.cli.needed", { agent: nameOf(agent) })}
        {#snippet action()}
          {#if CLI_SETUP[agent]}<button type="button" class="file-viewer-btn" onclick={() => (settingUp = agent)}>{$t("discover.cli.install")}</button>{/if}
        {/snippet}
      </Notice>
    {/if}
    {#if groups.length > 1}<CategoryChips options={groups.map((id) => ({ id, label: $t(`discover.plugin.group.${id}`) }))} bind:value={group} />{/if}
    {#if shown.length}
      <CatalogCards rows={shown} {tagOf} {actionOf} onView={view} onAction={startChanging} />
    {:else}
      <PrimaryState message={$t("discover.plugin.no_match")} />
    {/if}
  {:else if errors[agent]}
    <PrimaryState message={$t(pluginErrorKey(errors[agent]), { err: errors[agent], agent: nameOf(agent) })} tone="error" />
    <p class="retry"><button type="button" class="btn btn-secondary" onclick={refresh}>{$t("discover.retry")}</button></p>
  {:else}
    <PrimaryState message={$t("discover.plugin.loading")} />
  {/if}
  <p class="footnote">{$t("discover.plugin.footnote")}</p>
</div>

{#if settingUp}
  <InstallCliDialog agent={settingUp} agentName={nameOf(settingUp)} onClose={() => (settingUp = "")} onInstalled={() => (lists = { ...lists, [settingUp]: { ...lists[settingUp], program: true } })} />
{/if}

{#if opened}
  {@const { step, agent: id, plugin } = opened}
  {#if step === "read"}
    <PluginDetail
      agent={id} agentName={nameOf(id)} {plugin} canChange={canChange(id, plugin)} onOpenAgent={lists[id]?.by_name ? () => openAgent(id) : null} onClose={() => (opened = null)}
      onInstall={() => (opened = { step: "install", agent: id, plugin })} onRemove={() => (opened = { step: "remove", agent: id, plugin })}
    />
  {:else if step === "install"}
    <InstallPluginDialog agent={id} {plugin} {nameOf} onClose={() => (opened = null)} onChanged={(target, state) => onChanged(target, plugin.id, state)} onOpenAgent={openAgent} />
  {:else}
    <RemovePluginDialog agent={id} agentName={nameOf(id)} id={plugin.id} name={plugin.title} onClose={() => (opened = null)} onChanged={(state) => onChanged(id, plugin.id, state)} />
  {/if}
{/if}

<style>
  .agents { display: flex; flex-wrap: wrap; gap: 8px; margin-bottom: 14px; }
  .agents button { display: inline-flex; align-items: center; gap: 8px; min-height: 34px; padding: 0 14px; border: 0; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font: inherit; font-size: 13px; cursor: pointer; }
  .agents button:hover { color: var(--color-text-main); }
  .agents button.active { background: var(--bg-active); color: var(--color-text-main); font-weight: 500; }
  .hint { margin: 0 2px 14px; font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
  .retry { display: flex; justify-content: center; margin: 0 0 24px; }
  .footnote { margin: 14px 2px 0; font-size: 11px; line-height: 1.6; color: var(--color-text-muted); }
</style>
