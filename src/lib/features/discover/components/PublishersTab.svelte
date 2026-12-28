<script>
  // Purpose: Find people and organizations worth following, then see everything one of them publishes.
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import CategoryChips from "./CategoryChips.svelte";
  import LetterMark from "$lib/shared/components/LetterMark.svelte";
  import PublisherPage from "./PublisherPage.svelte";
  import SearchField from "./SearchField.svelte";
  import { filterPublishers, publisherKinds, PUBLISHERS } from "../domain/publishers.js";

  /**
   * The other tabs keep what is installed and open the windows, so that both places always agree.
   * @type {{ active: boolean, chosen: string, skills: any, servers: any, plugins: any, onChoose: (id: string) => void, onLeave: () => void, onBrowse: (address: string) => void }}
   */
  let { active, chosen, skills, servers, plugins, onChoose, onLeave, onBrowse } = $props();

  const KINDS = ["person", "organization"];

  let query = $state("");
  let kind = $state("");
  /** @type {HTMLInputElement | undefined} */
  let input = $state();
  /** @type {HTMLDivElement | undefined} */
  let scroller = $state();
  let listScroll = 0;

  let publisher = $derived(PUBLISHERS.find((one) => one.id === chosen));
  let shown = $derived(filterPublishers(kind, query));
  let sections = $derived(KINDS.map((id) => ({ id, rows: shown.filter((one) => one.kind === id) })).filter((section) => section.rows.length));

  // The page and the list share one scroll area.
  $effect.pre(() => {
    if (chosen) listScroll = scroller?.scrollTop || 0;
  });
  $effect(() => {
    scroller?.scrollTo?.({ top: chosen ? 0 : listScroll });
  });

  /** The search box, which the page puts in its toolbar. */
  export function searchBox() {
    return chosen ? null : search;
  }

  export function focusSearch() {
    input?.focus();
  }

  export function refresh() {
    skills?.refresh();
    if (chosen) plugins?.refresh();
  }
</script>

{#snippet search()}
  <SearchField bind:value={query} bind:input label={$t("discover.publisher.placeholder")} onClear={() => { query = ""; input?.focus(); }} />
{/snippet}

<div class="view-scroll-content" hidden={!active} bind:this={scroller}>
  {#if publisher}
    <PublisherPage {publisher} {skills} {servers} {plugins} {onLeave} {onBrowse} />
  {:else}
    <CategoryChips options={KINDS.map((id) => ({ id, label: $t(`discover.publisher.${id}`) }))} label={$t("discover.publisher.kind")} bind:value={kind} />
    {#each sections as section (section.id)}
      {#if !kind}<h4>{$t(`discover.publisher.${section.id}`)}</h4>{/if}
      <ul>
        {#each section.rows as one (one.id)}
          <li>
            <LetterMark name={one.name} seed={one.id} size={36} round={one.kind === "person"} />
            <div class="body">
              <button type="button" class="name" onclick={() => onChoose(one.id)}>{one.name}</button>
              <p>{$locale === "zh" ? one.zh : one.en}</p>
              <span class="kinds">{publisherKinds(one).map((key) => $t(key)).join(" · ")}</span>
            </div>
          </li>
        {/each}
      </ul>
    {:else}
      <PrimaryState message={$t("discover.publisher.no_match")} />
    {/each}
  {/if}
  <p class="footnote">{$t("discover.publisher.footnote")}</p>
</div>

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 12px; margin: 0 0 22px; padding: 0; list-style: none; }
  li { position: relative; display: flex; gap: 12px; padding: 14px; border-radius: var(--radius-panel); background: var(--bg-group); }
  li::before { content: ""; position: absolute; inset: 0; border-radius: inherit; background: var(--bg-hover); opacity: 0; transition: opacity 0.12s ease; pointer-events: none; }
  li:hover::before { opacity: 1; }
  .body { display: flex; flex: 1; flex-direction: column; min-width: 0; }
  .name { overflow: hidden; padding: 0; border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 13px; font-weight: 600; text-align: left; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  .name::after { content: ""; position: absolute; inset: 0; border-radius: var(--radius-panel); }
  .name:focus-visible { outline: none; }
  .name:focus-visible::after { box-shadow: var(--focus-ring); }
  li p { flex: 1; margin: 4px 0 8px; font-size: 12px; line-height: 1.6; color: var(--color-text-main); }
  .kinds { font-size: 11px; color: var(--color-text-muted); }
  .footnote { margin: 14px 2px 0; font-size: 11px; line-height: 1.6; color: var(--color-text-muted); }
  @media (prefers-reduced-motion: reduce) { li::before { transition: none; } }
</style>
