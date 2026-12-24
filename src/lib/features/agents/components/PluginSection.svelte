<script>
  // Purpose: List the agent's plugins and open what each one brings.
  import { ChevronRight } from "lucide-svelte";
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import UnknownRow from "./UnknownRow.svelte";

  /**
   * @type {{
   *   plugins: { name: string, path: string, enabled: boolean | null, apps: number }[], unknown: any[], agent: string,
   *   contentOf: (name: string) => { skills: number, mcp: number, hooks: number }, onOpen: (name: string) => void,
   * }}
   */
  let { plugins, unknown, agent, contentOf, onOpen } = $props();

  let rows = $derived(plugins.map((plugin) => {
    const content = contentOf(plugin.name);
    const detail = Object.entries({ ...content, apps: plugin.apps })
      .filter(([, count]) => count)
      .map(([kind, count]) => $t(`agents.plugins.${kind}`, { count }))
      .join(" · ");
    return { ...plugin, detail, opens: plugin.enabled !== false && content.skills + content.mcp + content.hooks > 0 };
  }));
</script>

{#snippet text(/** @type {{ name: string, detail: string }} */ row)}
  <span class="name">{row.name}</span>
  {#if row.detail}<span class="detail">{row.detail}</span>{/if}
{/snippet}

<section>
  <h3>{$t("agents.plugins.title")} {#if rows.length}<span>{rows.length}</span>{/if}</h3>
  {#if rows.length || unknown.length}
    <div class="item-list">
      {#each rows as row, index (index)}
        <div class="row" class:openable={row.opens}>
          {#if row.opens}
            <button type="button" class="body" onclick={() => onOpen(row.name)}>{@render text(row)}</button>
          {:else}
            <div class="body">{@render text(row)}</div>
          {/if}
          <span class="tag">{$t(row.enabled === null ? "agents.unknown.tag" : row.enabled ? "agents.plugins.on" : "agents.plugins.off")}</span>
          <span class="end">
            {#if row.opens}<ChevronRight size={14} strokeWidth={1.8} />{:else}<FileLocationMenu path={row.path} />{/if}
          </span>
        </div>
      {/each}
      {#each unknown as source (`${source.reason}:${source.path || ""}`)}<UnknownRow {source} {agent} />{/each}
    </div>
  {:else}
    <p class="none">{$t("agents.plugins.none")}</p>
  {/if}
</section>

<style>
  section { margin-bottom: 20px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .none { margin: 0 2px; font-size: 12px; color: var(--color-text-muted); }
  .row { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 8px 0 14px; }
  .row.openable:hover { background: var(--bg-hover); }
  .body {
    flex: 1; min-width: 0; align-self: stretch; display: flex; align-items: center; gap: 10px; padding: 0;
    border: 0; background: transparent; color: inherit; font: inherit; text-align: left;
  }
  button.body { cursor: pointer; }
  .name { font-size: 13px; }
  .detail { font-size: 12px; color: var(--color-text-muted); }
  .name, .detail { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  .end { display: inline-flex; justify-content: center; width: 36px; flex: none; }
  .end > :global(svg) { color: var(--color-text-muted); opacity: 0.6; }
</style>
