<script>
  // Purpose: Cards for skills, MCP servers and plugins, with a color for what they are for.
  import {
    AppWindow, Blocks, BookOpen, Cloud, Code, Database, FileText, ListChecks, Palette, Rocket, Search, ShieldCheck, Users,
  } from "lucide-svelte";
  import ItemCard from "$lib/shared/components/ItemCard.svelte";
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

<ul class="card-grid">
  {#each rows as row (row.id)}
    {@const Icon = ICONS[row.category] || Blocks}
    {@const action = actionOf(row)}
    <ItemCard name={row.name} by={row.by} text={row.text} note={{ text: tagOf(row) }} onOpen={() => onView(row)} byline={row.publisher && onPublisher ? publisher : undefined} end={action ? button : undefined}>
      {#snippet mark()}<span class="mark" data-category={row.category}><Icon size={17} strokeWidth={1.8} /></span>{/snippet}
    </ItemCard>
    {#snippet publisher()}
      <button type="button" class="publisher" onclick={() => onPublisher?.(row.publisher.id)}>{row.publisher.name}</button>
    {/snippet}
    {#snippet button()}
      <button type="button" class="file-viewer-btn" aria-label={action?.title} onclick={() => onAction(row)}>{action?.label}</button>
    {/snippet}
  {/each}
</ul>

<style>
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
  .publisher { position: relative; z-index: 1; max-width: 100%; padding: 0; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  .publisher:hover, .publisher:focus-visible { color: var(--color-text-main); text-decoration: underline; }
</style>
