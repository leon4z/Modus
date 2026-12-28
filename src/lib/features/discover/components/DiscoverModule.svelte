<script>
  // Purpose: Find publishers, skills, MCP servers and plugins. Each has a tab that keeps its place.
  import { untrack } from "svelte";
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import { t } from "$lib/shared/i18n/index.js";
  import PluginsTab from "./PluginsTab.svelte";
  import PublishersTab from "./PublishersTab.svelte";
  import ServersTab from "./ServersTab.svelte";
  import SkillsTab from "./SkillsTab.svelte";

  /** `shown` is off while another page is open. This one stays as it was. @type {{ shown?: boolean }} */
  let { shown = true } = $props();

  const TABS = [
    { id: "publishers", label: "discover.tab.publishers" },
    { id: "skills", label: "discover.tab.skills" },
    { id: "servers", label: "discover.tab.servers" },
    { id: "plugins", label: "discover.tab.plugins" },
  ];

  let tab = $state("publishers");
  // A tab is built when it is first needed, and then stays.
  let visited = $state(["publishers"]);
  /** @type {Record<string, any>} */
  let refs = $state({});
  let publisher = $state("");
  let searchBox = $derived(refs[tab]?.searchBox());
  /** The tab that "back" on a publisher's page leads to. */
  let origin = "publishers";

  /** @param {string} id */
  function build(id) {
    if (!visited.includes(id)) visited.push(id);
  }

  /** @param {string} id */
  function open(id) {
    build(id);
    // Once more on the tab leads from a publisher's page to the list.
    if (id === "publishers" && tab === id) publisher = "";
    tab = id;
  }

  /** @param {string} id */
  function openPublisher(id) {
    // The page uses what the other tabs know and their windows.
    TABS.forEach((item) => build(item.id));
    origin = tab;
    publisher = id;
    tab = "publishers";
  }

  function leavePublisher() {
    publisher = "";
    tab = origin;
  }

  /** @param {string} address */
  function browse(address) {
    open("skills");
    void refs.skills.open(address, () => (tab = "publishers"));
  }

  let away = false;
  $effect(() => {
    if (!shown) away = true;
    else if (away) {
      away = false;
      // Something may have been installed or uninstalled on the other pages.
      untrack(() => { refs.skills?.recheck(); refs.plugins?.recheck(); });
    }
  });

  /** @type {HTMLDivElement | undefined} */
  let page = $state();

  /** Whether a window is open. Hidden, it would still take the keyboard. */
  export function hasWindow() {
    return Boolean(page?.querySelector('[aria-modal="true"]'));
  }

  /** The box stays in view while the list scrolls, so what it finds may start above. */
  function showTop() {
    page?.querySelector(".view-scroll-content:not([hidden])")?.scrollTo?.({ top: 0 });
  }

  export function focusModuleSearch() {
    refs[tab]?.focusSearch();
  }

  export function refreshModule() {
    refs[tab]?.refresh();
  }
</script>

<div class="view-panel" hidden={!shown} bind:this={page}>
  <div class="view-fixed-header">
    <div class="view-header management-header-row" class:management-header-row--search-open={searchBox} data-tauri-drag-region>
      <h2 class="management-header-title" data-tauri-drag-region>{$t("sidebar.discover")}</h2>
      <div use:slidingPill class="content-tabs" aria-label={$t("sidebar.discover")}>
        {#each TABS as item (item.id)}
          <button type="button" class="content-tab" class:active={tab === item.id} aria-current={tab === item.id ? "page" : undefined} onclick={() => open(item.id)}>{$t(item.label)}</button>
        {/each}
      </div>
      {#if searchBox}
        <div class="header-actions management-header-actions" oninputcapture={showTop} onpastecapture={showTop} onsubmitcapture={showTop}>{@render searchBox()}</div>
      {/if}
    </div>
  </div>
  <PublishersTab
    bind:this={refs.publishers} active={shown && tab === "publishers"} chosen={publisher} skills={refs.skills} servers={refs.servers} plugins={refs.plugins}
    onChoose={openPublisher} onLeave={leavePublisher} onBrowse={browse}
  />
  {#if visited.includes("skills")}<SkillsTab bind:this={refs.skills} active={shown && tab === "skills"} onPublisher={openPublisher} />{/if}
  {#if visited.includes("servers")}<ServersTab bind:this={refs.servers} active={shown && tab === "servers"} onPublisher={openPublisher} />{/if}
  {#if visited.includes("plugins")}<PluginsTab bind:this={refs.plugins} active={shown && tab === "plugins"} />{/if}
</div>

<style>
  /* Always open here, so it takes less room than a search somebody opened. */
  .view-header { --management-header-right-search-rail-px: 300px; }
  .view-panel[hidden], .view-panel > :global([hidden]) { display: none; }
</style>
