<script>
  // Purpose: Cards for skills, MCP servers and plugins, with a color for what they are for.
  import {
    AppWindow, Blocks, BookOpen, Cloud, Code, Database, FileText, ListChecks, Palette, Rocket, Search, ShieldCheck, Users,
  } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";

  /**
   * A row needs `id`, `name`, `by`, `text` and `category`. With a `publisher`, its name leads to its page.
   * `actionOf` can name another action than adding, or none.
   * @type {{
   *   rows: any[], tagOf: (row: any) => string, onView: (row: any) => void, onAction: (row: any) => void,
   *   actionOf?: (row: any) => { label: string, title: string } | null, onPublisher?: (id: string) => void,
   * }}
   */
  let {
    rows, tagOf, onView, onAction,
    actionOf = (row) => ({ label: $t("discover.add"), title: $t("discover.add_named", { name: row.name }) }), onPublisher = undefined,
  } = $props();

  const ICONS = /** @type {Record<string, any>} */ ({
    documents: FileText, design: Palette, development: Code, quality: ShieldCheck, deploy: Rocket, data: Database, workflow: ListChecks,
    code: Code, browser: AppWindow, database: Database, cloud: Cloud, teamwork: Users, search: Search,
    work: ListChecks, security: ShieldCheck, creative: Palette, knowledge: BookOpen,
  });
</script>

<ul>
  {#each rows as row (row.id)}
    {@const Icon = ICONS[row.category] || Blocks}
    {@const tag = tagOf(row)}
    {@const action = actionOf(row)}
    <li>
      <div class="head">
        <span class="mark" data-category={row.category}><Icon size={17} strokeWidth={1.8} /></span>
        <div class="titles">
          <button type="button" class="name" onclick={() => onView(row)}>{row.name}</button>
          {#if row.publisher && onPublisher}
            <button type="button" class="by publisher" title={row.by} onclick={() => onPublisher(row.publisher.id)}>{row.publisher.name}</button>
          {:else}
            <span class="by">{row.by}</span>
          {/if}
        </div>
      </div>
      <p>{row.text}</p>
      <div class="foot">
        <span class="tag">{tag}</span>
        {#if action}<button type="button" class="file-viewer-btn" aria-label={action.title} onclick={() => onAction(row)}>{action.label}</button>{/if}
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
  .mark:is([data-category="design"], [data-category="creative"]) { --tint: #db2777; }
  .mark:is([data-category="development"], [data-category="code"]) { --tint: #7c5cf0; }
  .mark:is([data-category="quality"], [data-category="security"]) { --tint: #16a34a; }
  .mark:is([data-category="deploy"], [data-category="cloud"]) { --tint: #ea7317; }
  .mark:is([data-category="data"], [data-category="database"]) { --tint: #0d9aa8; }
  .mark:is([data-category="workflow"], [data-category="teamwork"], [data-category="work"]) { --tint: #b98500; }
  .titles { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .name, .by { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { padding: 0; border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 13px; font-weight: 600; text-align: left; cursor: pointer; }
  .name::after { content: ""; position: absolute; inset: 0; border-radius: var(--radius-panel); }
  .name:focus-visible { outline: none; }
  .name:focus-visible::after { box-shadow: var(--focus-ring); }
  .by, .tag { font-size: 11px; color: var(--color-text-muted); }
  .publisher { position: relative; z-index: 1; align-self: flex-start; max-width: 100%; padding: 0; border: 0; background: transparent; font: inherit; font-size: 11px; cursor: pointer; }
  .publisher:hover, .publisher:focus-visible { color: var(--color-text-main); text-decoration: underline; }
  p { flex: 1; min-height: 38px; margin: 10px 0 8px; font-size: 12px; line-height: 1.6; color: var(--color-text-main);
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 28px; }
  .foot button { position: relative; z-index: 1; flex: none; }
  @media (prefers-reduced-motion: reduce) { li::before { transition: none; } }
</style>
