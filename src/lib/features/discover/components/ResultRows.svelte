<script>
  // Purpose: Skills or MCP servers found by a search, and skills inside one repository.
  import { locale, t } from "$lib/shared/i18n/index.js";
  import { formatInstalls } from "../domain/discover.js";

  /** @type {{ rows: any[], stale?: boolean, tagOf: (row: any) => string, onView: (row: any) => void, onAdd: (row: any) => void, canAdd?: (row: any) => boolean }} */
  let { rows, stale = false, tagOf, onView, onAdd, canAdd = () => true } = $props();
</script>

<div class="item-list" class:stale>
  {#each rows as row (row.address)}
    {@const tag = tagOf(row)}
    <div class="row">
      <button type="button" class="body" onclick={() => onView(row)}>
        <span class="name">{row.name}{#if row.hint}<span class="muted hint">{row.hint}</span>{/if}</span>
        {#if row.description || row.fromSearch}<span class="muted line">{row.description || row.repo}</span>{/if}
      </button>
      {#if tag}<span class="tag">{tag}</span>{/if}
      {#if row.installs}<span class="muted installs">{$t("discover.installs", { count: formatInstalls(row.installs, $locale) })}</span>{/if}
      {#if canAdd(row)}<button type="button" class="file-viewer-btn" aria-label={$t("discover.add_named", { name: row.name })} onclick={() => onAdd(row)}>{$t("discover.add")}</button>{/if}
    </div>
  {/each}
</div>

<style>
  .stale { opacity: 0.6; }
  .row { display: flex; align-items: center; gap: 12px; min-height: 54px; padding-right: 12px; }
  .row:hover { background: var(--bg-hover); }
  .body {
    flex: 1; min-width: 0; align-self: stretch; display: flex; flex-direction: column; justify-content: center; gap: 2px; padding: 7px 0 7px 14px;
    border: 0; background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer;
  }
  .name { font-size: 13px; font-weight: 500; }
  .name, .line { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .muted { font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .hint { margin-left: 8px; }
  .installs { flex: none; font-variant-numeric: tabular-nums; }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
</style>
