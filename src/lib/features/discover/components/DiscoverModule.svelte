<script>
  // Purpose: Find skills, MCP servers and plugins. Each has a tab that keeps its place.
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import { t } from "$lib/shared/i18n/index.js";
  import PluginsTab from "./PluginsTab.svelte";
  import ServersTab from "./ServersTab.svelte";
  import SkillsTab from "./SkillsTab.svelte";

  const TABS = [
    { id: "skills", label: "discover.tab.skills", component: SkillsTab },
    { id: "servers", label: "discover.tab.servers", component: ServersTab },
    { id: "plugins", label: "discover.tab.plugins", component: PluginsTab },
  ];

  let tab = $state("skills");
  // A tab is built when it is first opened, and then stays.
  let visited = $state(["skills"]);
  /** @type {Record<string, any>} */
  let refs = $state({});

  /** @param {string} id */
  function open(id) {
    if (!visited.includes(id)) visited.push(id);
    tab = id;
  }

  export function focusModuleSearch() {
    refs[tab]?.focusSearch();
  }

  export function refreshModule() {
    refs[tab]?.refresh();
  }
</script>

<div class="view-panel">
  <div class="view-fixed-header">
    <div class="view-header management-header-row" data-tauri-drag-region>
      <h2 class="management-header-title" data-tauri-drag-region>{$t("sidebar.discover")}</h2>
      <div use:slidingPill class="content-tabs" aria-label={$t("sidebar.discover")}>
        {#each TABS as item (item.id)}
          <button type="button" class="content-tab" class:active={tab === item.id} aria-current={tab === item.id ? "page" : undefined} onclick={() => open(item.id)}>{$t(item.label)}</button>
        {/each}
      </div>
    </div>
  </div>
  {#each TABS as item (item.id)}
    {#if visited.includes(item.id)}
      {@const Tab = item.component}
      <Tab bind:this={refs[item.id]} active={tab === item.id} />
    {/if}
  {/each}
</div>

<style>
  .view-panel > :global([hidden]) { display: none; }
</style>
