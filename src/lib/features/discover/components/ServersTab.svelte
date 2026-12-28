<script>
  // Purpose: Find MCP servers by purpose or in GitHub's directory, then read about or add them.
  import { onDestroy } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import InstallServerDialog from "./InstallServerDialog.svelte";
  import CatalogCards from "./CatalogCards.svelte";
  import CategoryChips from "./CategoryChips.svelte";
  import ResultRows from "./ResultRows.svelte";
  import SearchField from "./SearchField.svelte";
  import ServerDetail from "./ServerDetail.svelte";
  import { searchServers } from "../api/discover.js";
  import { errorKey, isAddress } from "../domain/discover.js";
  import { publisherOfServer } from "../domain/publishers.js";
  import { SERVER_CATEGORIES, serverRow, SERVERS } from "../domain/serverCatalog.js";
  import { serverName, serverTags } from "../domain/servers.js";

  /** @type {{ active: boolean, onPublisher: (id: string) => void }} */
  let { active, onPublisher } = $props();

  const SEARCH_DELAY_MS = 500;

  let query = $state("");
  let category = $state("");
  let results = $state.raw(/** @type {{ query: string, rows: any[] } | null} */ (null));
  let searching = $state(false);
  let error = $state("");
  /** @type {any} */
  let viewing = $state.raw(null);
  /** @type {any} */
  let adding = $state.raw(null);
  /** @type {HTMLInputElement | undefined} */
  let input = $state();
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let timer;
  let request = 0;

  let catalog = $derived(SERVERS.filter((server) => !category || server.category === category)
    .map((server) => ({ ...serverRow(server, $locale), publisher: publisherOfServer(server.id) })));

  /** @param {any} row */
  export function tagOf(row) {
    return serverTags(row.server).map((tag) => $t(tag)).join(" · ");
  }

  function cancel() {
    clearTimeout(timer);
    request += 1;
    searching = false;
    error = "";
    return request;
  }

  onDestroy(cancel);

  function onInput() {
    cancel();
    const text = query.trim();
    if (text.length < 2) {
      results = null;
      return;
    }
    timer = setTimeout(() => void search(text), SEARCH_DELAY_MS);
  }

  /** @param {string} text */
  async function search(text) {
    const current = cancel();
    if (isAddress(text)) {
      results = null;
      error = $t("discover.server.not_a_link");
      return;
    }
    searching = true;
    try {
      const servers = await searchServers(text);
      if (current !== request) return;
      results = {
        query: text,
        rows: servers.map((/** @type {any} */ server) => ({
          server: { ...server, name: serverName(server) }, address: server.id, name: server.title, hint: server.repo, description: server.description,
        })),
      };
    } catch (cause) {
      if (current !== request) return;
      results = null;
      error = $t(errorKey(cause), { err: String(cause) });
    } finally {
      if (current === request) searching = false;
    }
  }

  function submit() {
    if (query.trim().length >= 2) void search(query.trim());
  }

  function clear() {
    query = "";
    results = null;
    cancel();
    input?.focus();
  }

  /** @param {any} row */
  export function view(row) {
    viewing = row.server;
  }

  /** @param {any} row */
  export function startAdding(row) {
    // The keyboard can still reach the list behind the window.
    if (!adding) adding = row.server;
  }

  function addViewed() {
    adding = viewing;
    viewing = null;
  }

  /** The search box, which the page puts in its toolbar. */
  export function searchBox() {
    return searchField;
  }

  export function focusSearch() {
    input?.focus();
  }

  export function refresh() {
    if (results) void search(results.query);
  }
</script>

{#snippet searchField()}
  <SearchField bind:value={query} bind:input label={$t("discover.server.placeholder")} oninput={onInput} onClear={clear} onSubmit={submit} />
{/snippet}

<div class="view-scroll-content" hidden={!active}>
  {#if error}
    <PrimaryState message={error} tone="error" />
  {:else if searching && !results}
    <PrimaryState message={$t("discover.searching")} />
  {:else if results}
    {#if results.rows.length}
      <h4>{$t("discover.results")} <span>{$t("discover.server.results_from", { query: results.query })}</span></h4>
      <ResultRows rows={results.rows} stale={searching} {tagOf} canAdd={(row) => row.server.ways.length > 0} onView={view} onAdd={startAdding} />
    {:else}
      <PrimaryState message={$t("discover.no_results", { query: results.query })} detail={$t("discover.server.no_results_detail")} />
    {/if}
  {:else}
    <CategoryChips options={SERVER_CATEGORIES.map((id) => ({ id, label: $t(`discover.server.category.${id}`) }))} bind:value={category} />
    <CatalogCards rows={catalog} {tagOf} onView={view} onAction={startAdding} {onPublisher} />
  {/if}
  <p class="footnote">{$t("discover.server.footnote")}</p>
</div>

{#if viewing}
  <ServerDetail server={viewing} onClose={() => (viewing = null)} onInstall={addViewed} />
{:else if adding}
  <InstallServerDialog server={adding} onClose={() => (adding = null)} />
{/if}

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h4 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .footnote { margin: 14px 2px 0; font-size: 11px; line-height: 1.6; color: var(--color-text-muted); }
</style>
