<script>
  // Purpose: List the agent's plugins, unfold what each one brings, and uninstall or delete one as a whole.
  import { ChevronRight } from "lucide-svelte";
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import ContextRow from "./ContextRow.svelte";
  import FoldedRows from "./FoldedRows.svelte";
  import HookRow from "./HookRow.svelte";
  import StatusTag from "./StatusTag.svelte";
  import UnknownRow from "./UnknownRow.svelte";
  import { formatTokens, isHookProblem, sortHooks, splitItems, totalTokens } from "../domain/agentContext.js";

  /**
   * @type {{
   *   plugins: { id: string | null, name: string, path: string, enabled: boolean | null, apps: number, everyone?: boolean, own?: boolean, missing?: string }[], unknown: any[], agent: string,
   *   contentOf: (plugin: any) => { skills: any[], mcp: any[], hooks: any[] },
   *   onOpen: (kind: string, item: any) => (() => void) | null, onRemove: (plugin: any) => void,
   * }}
   */
  let { plugins, unknown, agent, contentOf, onOpen, onRemove } = $props();

  let expanded = $state(/** @type {Record<string, boolean>} */ ({}));

  /** A plugin with a problem starts unfolded, so the problem is in sight. @param {any} row */
  function isOpen(row) {
    return expanded[`${row.name}:${row.path}`] ?? Boolean(row.problems || row.missing);
  }

  /** @param {any} row */
  function foldable(row) {
    return Boolean(row.groups.length || row.id || row.own || row.missing);
  }

  let rows = $derived(plugins.map((plugin) => {
    const { skills, mcp, hooks } = contentOf(plugin);
    const groups = [
      { kind: "skills", items: inOrder(skills) },
      { kind: "mcp", items: inOrder(mcp) },
      { kind: "hooks", items: sortHooks(hooks) },
    ].filter((group) => group.items.length);
    const detail = [...groups.map(({ kind, items }) => ({ kind, count: items.length })), { kind: "apps", count: plugin.apps }]
      .filter(({ count }) => count)
      .map(({ kind, count }) => $t(`agents.plugins.${kind}`, { count }))
      .join(" · ");
    return { ...plugin, groups, detail, tokens: totalTokens(splitItems(skills).usable), problems: hooks.filter(isHookProblem).length };
  }));

  /** The costliest first, and what does not work last. @param {any[]} items */
  function inOrder(items) {
    const { usable, broken, blocked } = splitItems(items);
    return [...broken, ...usable.sort((a, b) => (b.tokens || 0) - (a.tokens || 0)), ...blocked];
  }

  let inUse = $derived(rows.filter((row) => row.enabled !== false));
  let off = $derived(rows.filter((row) => row.enabled === false));
</script>

{#snippet text(/** @type {{ name: string, detail: string }} */ row)}
  <span class="name">{row.name}</span>
  {#if row.detail}<span class="detail">{row.detail}</span>{/if}
{/snippet}

{#snippet plugin(/** @type {any} */ row, nested = false)}
  <div class="row" class:nested class:openable={foldable(row)} data-locate={row.missing ? "plugin-missing" : undefined}>
    {#if foldable(row)}
      <button type="button" class="body" aria-expanded={isOpen(row)} onclick={() => (expanded[`${row.name}:${row.path}`] = !isOpen(row))}>
        <ChevronRight size={14} strokeWidth={1.8} />{@render text(row)}
      </button>
    {:else}
      <div class="body plain">{@render text(row)}</div>
    {/if}
    {#if row.everyone}<span class="tag">{$t("tools.member.all")}</span>{/if}
    {#if row.missing}<span class="tag warning">{$t("agents.plugins.missing")}</span>{/if}
    {#if row.problems}<span class="tag warning">{$t("agents.hooks.problems", { count: row.problems })}</span>{/if}
    {#if row.enabled === null}<Tooltip label={$t("agents.unknown.plugin_tip", { agent })} placement="left"><span class="tag">{$t("agents.unknown.tag")}</span></Tooltip>{:else if !row.enabled}<StatusTag item={{ reason: "turned_off" }} {agent} />{/if}
    <span class="tokens">{row.tokens ? $t("agents.tokens_short", { count: formatTokens(row.tokens) }) : ""}</span>
    <span class="end"><FileLocationMenu path={row.path} /></span>
  </div>
  {#if foldable(row) && isOpen(row)}
    {#each row.groups as group (group.kind)}
      {#if row.groups.length > 1}<div class="kind">{$t(`agents.${group.kind}.title`)}</div>{/if}
      {#each group.items as item, position (position)}
        {#if group.kind === "hooks"}
          <HookRow hook={item} {agent} nested showOrigin={false} showStatus={item.reason !== "plugin_off"} onOpen={() => onOpen("hooks", item)?.()} />
        {:else}
          <ContextRow {item} {agent} detail={item.description} nested showOrigin={false} showStatus={item.reason !== "plugin_off"} showTokens={group.kind === "skills"} onOpen={onOpen(group.kind, item)} />
        {/if}
      {/each}
    {/each}
    {#if row.id || row.own || row.missing}
      <div class="whole">
        <span>{row.missing ? $t("agents.plugins.missing_hint", { path: formatPath(row.missing) }) : $t(row.groups.length ? "agents.plugins.whole" : "agents.plugins.empty")}</span>
        {#if row.id || row.own}<button type="button" class="file-viewer-btn" aria-label={$t(row.own ? "agents.plugins.delete_named" : "agents.plugins.remove_named", { name: row.name })} onclick={() => onRemove(row)}>{$t(row.own ? "agents.plugins.delete" : "agents.plugins.remove")}</button>{/if}
      </div>
    {/if}
  {/if}
{/snippet}

<section data-section="plugins">
  <h3>{$t("agents.plugins.title")} {#if rows.length}<span>{$t("agents.plugins.count", { count: inUse.filter((row) => !row.missing).length })}</span>{/if}</h3>
  {#if rows.length || unknown.length}
    <div class="item-list">
      {#each inUse as row, index (index)}{@render plugin(row)}{/each}
      {#if off.length}
        <FoldedRows title={$t("agents.blocked")} detail={off.length}>
          {#each off as row, index (index)}{@render plugin(row, true)}{/each}
        </FoldedRows>
      {/if}
      {#each unknown as source (`${source.reason}:${source.path || ""}`)}<UnknownRow {source} {agent} />{/each}
    </div>
  {:else}
    <p class="none">{$t("agents.plugins.none")}</p>
  {/if}
</section>

<style>
  /* One step further than the names of the plugins, which line up at 32px. */
  section { margin-bottom: 20px; scroll-margin-top: 16px; --nested-indent: 48px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .none { margin: 0 2px; font-size: 12px; color: var(--color-text-muted); }
  .row { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 8px 0 10px; }
  .row.nested { padding-left: 32px; }
  .row.openable:hover { background: var(--bg-hover); }
  .body {
    flex: 1; min-width: 0; align-self: stretch; display: flex; align-items: center; gap: 8px; padding: 0;
    border: 0; background: transparent; color: inherit; font: inherit; text-align: left;
  }
  button.body { cursor: pointer; }
  .body.plain { padding-left: 22px; }
  .body :global(svg) { flex: none; color: var(--color-text-muted); transition: transform 0.15s ease; }
  .body[aria-expanded="true"] :global(svg) { transform: rotate(90deg); }
  .name { font-size: 13px; }
  .detail { font-size: 12px; color: var(--color-text-muted); }
  .name, .detail { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .kind { padding: 10px 14px 4px 48px; font-size: 11px; font-weight: 600; color: var(--color-text-muted); }
  .whole { display: flex; align-items: center; gap: 12px; min-height: 44px; padding: 0 14px 0 48px; font-size: 11px; color: var(--color-text-muted); }
  .whole span { flex: 1; min-width: 0; }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  .tag.warning { color: var(--color-warning); background: color-mix(in srgb, var(--color-warning) 12%, transparent); }
  .tokens { flex: none; min-width: 56px; text-align: right; font-size: 11px; color: var(--color-text-muted); font-variant-numeric: tabular-nums; }
  .end { display: inline-flex; justify-content: center; width: 36px; flex: none; }
  @media (prefers-reduced-motion: reduce) { .body :global(svg) { transition: none; } }
</style>
