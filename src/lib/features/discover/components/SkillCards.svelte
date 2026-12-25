<script>
  // Purpose: The skills chosen by Modus, by what they are for.
  import { Code, Database, FileText, ListChecks, Palette, Rocket, ShieldCheck } from "lucide-svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";

  /** @type {{ rows: any[], tagOf: (row: any) => string, onView: (row: any) => void, onAdd: (row: any) => void }} */
  let { rows, tagOf, onView, onAdd } = $props();

  const ICONS = /** @type {Record<string, any>} */ ({
    documents: FileText, design: Palette, development: Code, quality: ShieldCheck, deploy: Rocket, data: Database, workflow: ListChecks,
  });
</script>

<ul>
  {#each rows as row (`${row.repo}/${row.skill}`)}
    {@const Icon = ICONS[row.category]}
    {@const tag = tagOf(row)}
    <li>
      <div class="head">
        <span class="mark" data-category={row.category}><Icon size={17} strokeWidth={1.8} /></span>
        <div class="titles">
          <button type="button" class="name" onclick={() => onView(row)}>{row.name}</button>
          <span class="repo">{row.repo}</span>
        </div>
      </div>
      <p>{$locale === "zh" ? row.zh : row.en}</p>
      <div class="foot">
        <span class="tag">{tag}</span>
        <button type="button" class="file-viewer-btn" aria-label={$t("discover.add_named", { name: row.name })} onclick={() => onAdd(row)}>{$t("discover.add")}</button>
      </div>
    </li>
  {/each}
</ul>

<style>
  ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 12px; margin: 0; padding: 0; list-style: none; }
  li { position: relative; display: flex; flex-direction: column; padding: 14px 14px 10px; border-radius: var(--radius-panel); background: var(--bg-group); }
  li::before { content: ""; position: absolute; inset: 0; border-radius: inherit; background: var(--bg-hover); opacity: 0; transition: opacity 0.12s ease; pointer-events: none; }
  li:hover::before { opacity: 1; }
  .head { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .mark {
    --tint: #3b82f6; display: inline-flex; flex: none; align-items: center; justify-content: center; width: 34px; height: 34px; border-radius: 9px;
    background: color-mix(in srgb, var(--tint) 15%, transparent); color: color-mix(in srgb, var(--tint) 78%, var(--color-text-main));
  }
  .mark[data-category="design"] { --tint: #db2777; }
  .mark[data-category="development"] { --tint: #7c5cf0; }
  .mark[data-category="quality"] { --tint: #16a34a; }
  .mark[data-category="deploy"] { --tint: #ea7317; }
  .mark[data-category="data"] { --tint: #0d9aa8; }
  .mark[data-category="workflow"] { --tint: #b98500; }
  .titles { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .name, .repo { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { padding: 0; border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 13px; font-weight: 600; text-align: left; cursor: pointer; }
  .name::after { content: ""; position: absolute; inset: 0; border-radius: var(--radius-panel); }
  .name:focus-visible { outline: none; }
  .name:focus-visible::after { box-shadow: var(--focus-ring); }
  .repo, .tag { font-size: 11px; color: var(--color-text-muted); }
  p { flex: 1; min-height: 38px; margin: 10px 0 8px; font-size: 12px; line-height: 1.6; color: var(--color-text-main); }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .foot button { position: relative; z-index: 1; }
  @media (prefers-reduced-motion: reduce) { li::before { transition: none; } }
</style>
