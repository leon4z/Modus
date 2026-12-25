<script>
  // Purpose: Browse the plugins Claude Code and Codex offer, then add or remove them.
  import { onMount } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { activeToolId, activeView, tools } from "$lib/features/tools/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import CatalogCards from "./CatalogCards.svelte";
  import CategoryChips from "./CategoryChips.svelte";
  import Notice from "./Notice.svelte";
  import PluginDetail from "./PluginDetail.svelte";
  import PluginDialog from "./PluginDialog.svelte";
  import SearchField from "./SearchField.svelte";
  import { listPlugins } from "../api/discover.js";
  import { filterPlugins, PLUGIN_AGENTS, pluginErrorKey, pluginGroup, pluginGroups } from "../domain/plugins.js";

  /** @type {{ active: boolean }} */
  let { active } = $props();

  const NAMES = /** @type {Record<string, string>} */ ({ "claude-code": "Claude Code", codex: "Codex" });

  let agent = $state(PLUGIN_AGENTS[0]);
  let query = $state("");
  let group = $state("");
  // Kept per agent, so that switching back shows the list at once.
  let lists = $state.raw(/** @type {Record<string, { program: boolean, plugins: any[] }>} */ ({}));
  let errors = $state.raw(/** @type {Record<string, string>} */ ({}));
  /** @type {any} */
  let viewing = $state.raw(null);
  /** @type {{ plugin: any, add: boolean } | null} */
  let changing = $state.raw(null);
  /** @type {HTMLInputElement | undefined} */
  let input = $state();

  let list = $derived(lists[agent]);
  let shown = $derived(filterPlugins(list?.plugins || [], group, query).map((plugin) => ({
    plugin, id: plugin.name, name: plugin.title, by: plugin.author || plugin.name, text: plugin.description, category: pluginGroup(plugin),
  })));

  onMount(() => PLUGIN_AGENTS.forEach((id) => void load(id)));

  /** @param {string} id */
  async function load(id) {
    try {
      const found = await listPlugins(id);
      lists = { ...lists, [id]: found };
      errors = { ...errors, [id]: "" };
    } catch (cause) {
      errors = { ...errors, [id]: String(cause) };
    }
  }

  /** @param {string} id */
  function choose(id) {
    agent = id;
    group = "";
  }

  /** @param {any} row */
  function tagOf({ plugin }) {
    if (plugin.state === "account") return $t("discover.plugin.from_account");
    return plugin.state === "yes" ? $t("discover.copy.same") : $t(`discover.plugin.group.${pluginGroup(plugin)}`);
  }

  /** @param {any} row */
  function actionOf({ name, plugin }) {
    if (!list?.program || plugin.state === "account") return null;
    return plugin.state === "yes"
      ? { label: $t("discover.plugin.remove"), title: $t("discover.plugin.remove_named", { name }) }
      : { label: $t("discover.add"), title: $t("discover.add_named", { name }) };
  }

  /** @param {string} state */
  function onChanged(state) {
    const name = changing?.plugin.name;
    if (!list) return;
    lists = { ...lists, [agent]: { ...list, plugins: list.plugins.map((plugin) => (plugin.name === name ? { ...plugin, state } : plugin)) } };
  }

  function openAgent() {
    changing = null;
    activeToolId.set(agent);
    activeView.set("agents");
  }

  export function focusSearch() {
    input?.focus();
  }

  export function refresh() {
    // Shows that something happens when the last try failed.
    errors = { ...errors, [agent]: "" };
    void load(agent);
  }
</script>

<div class="view-scroll-content" hidden={!active}>
  <div class="agents" role="group" aria-label={$t("discover.agents")}>
    {#each PLUGIN_AGENTS as id (id)}
      <button type="button" class:active={agent === id} aria-pressed={agent === id} onclick={() => choose(id)}>
        <ToolIcon toolId={id} size={16} />{$tools.find((/** @type {any} */ tool) => tool.id === id)?.name || NAMES[id]}
        {#if lists[id]}<span>{lists[id].plugins.length}</span>{/if}
      </button>
    {/each}
  </div>
  {#if list}
    {#if !list.program}<Notice>{$t("discover.plugin.error.no_program", { agent: NAMES[agent] })}</Notice>{/if}
    <div class="search"><SearchField bind:value={query} bind:input label={$t("discover.plugin.placeholder")} onClear={() => { query = ""; input?.focus(); }} /></div>
    <CategoryChips options={pluginGroups(list.plugins).map((id) => ({ id, label: $t(`discover.plugin.group.${id}`) }))} bind:value={group} />
    {#if shown.length}
      <CatalogCards rows={shown} {tagOf} {actionOf} onView={(row) => (viewing = row.plugin)} onAction={(row) => { if (!changing) changing = { plugin: row.plugin, add: row.plugin.state === "no" }; }} />
    {:else}
      <PrimaryState message={$t("discover.plugin.no_match")} />
    {/if}
  {:else if errors[agent]}
    <PrimaryState message={$t(pluginErrorKey(errors[agent]), { err: errors[agent], agent: NAMES[agent] })} tone="error" />
    <p class="retry"><button type="button" class="btn btn-secondary" onclick={refresh}>{$t("discover.retry")}</button></p>
  {:else}
    <PrimaryState message={$t("discover.plugin.loading")} />
  {/if}
  <p class="footnote">{$t("discover.plugin.footnote")}</p>
</div>

{#if viewing}
  <PluginDetail {agent} agentName={NAMES[agent]} plugin={viewing} onClose={() => (viewing = null)} />
{:else if changing}
  <PluginDialog {agent} agentName={NAMES[agent]} plugin={changing.plugin} add={changing.add} onClose={() => (changing = null)} {onChanged} onOpenAgent={openAgent} />
{/if}

<style>
  .agents { display: flex; gap: 8px; margin-bottom: 14px; }
  .agents button { display: inline-flex; align-items: center; gap: 8px; min-height: 34px; padding: 0 14px; border: 0; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font: inherit; font-size: 13px; cursor: pointer; }
  .agents button:hover { color: var(--color-text-main); }
  .agents button.active { background: var(--bg-active); color: var(--color-text-main); font-weight: 500; }
  .agents span { font-size: 11px; font-weight: 400; color: var(--color-text-muted); font-variant-numeric: tabular-nums; }
  .search { display: flex; margin-bottom: 14px; }
  .retry { display: flex; justify-content: center; margin: 0 0 24px; }
  .footnote { margin: 14px 2px 0; font-size: 11px; line-height: 1.6; color: var(--color-text-muted); }
</style>
