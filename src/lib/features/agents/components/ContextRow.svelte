<script>
  // Purpose: One rule file, skill or MCP server with its source and state.
  import { ChevronRight } from "lucide-svelte";
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatTokens } from "../domain/agentContext.js";

  /**
   * @type {{
   *   item: any, detail: string, agent: string, nested?: boolean, showOrigin?: boolean, showTokens?: boolean,
   *   onOpen?: (() => void) | null, action?: { label: string, run: () => void } | null,
   *   onPlugin?: ((plugin: string) => void) | null,
   * }}
   */
  let { item, detail, agent, nested = false, showOrigin = true, showTokens = false, onOpen = null, action = null, onPlugin = null } = $props();
</script>

{#snippet text()}
  <span class="name">{item.name}</span>
  {#if detail}<span class="detail">{detail}</span>{/if}
{/snippet}

<div class="context-row" class:nested class:openable={onOpen}>
  {#if onOpen}
    <button type="button" class="body" onclick={onOpen}>{@render text()}</button>
  {:else}
    <div class="body">{@render text()}</div>
  {/if}
  {#if item.state === "manual" || item.state === "conditional"}
    <Tooltip label={$t(`agents.state.${item.state}_hint`, { agent })} placement="left">
      <span class="tag">{$t(`agents.state.${item.state}`)}</span>
    </Tooltip>
  {:else if item.state === "active" && item.reason}
    <Tooltip label={$t(`agents.reason.${item.reason}`, { agent })} placement="left">
      <span class="tag warning">{$t(`agents.state.${item.reason}`)}</span>
    </Tooltip>
  {/if}
  {#if showOrigin}
    {#if item.plugin && onPlugin}
      <Tooltip label={$t("agents.plugin.show", { name: item.plugin })} placement="left">
        <button type="button" class="tag tag-button" onclick={() => onPlugin?.(item.plugin)}>{$t("agents.origin.plugin")}</button>
      </Tooltip>
    {:else}
      <span class="tag">{$t(`agents.origin.${item.origin}`)}</span>
    {/if}
  {/if}
  {#if showTokens}<span class="tokens">{item.tokens ? $t("agents.tokens_short", { count: formatTokens(item.tokens) }) : ""}</span>{/if}
  {#if action}
    <button type="button" class="file-viewer-btn" onclick={action.run}>{action.label}</button>
  {/if}
  <span class="end">
    {#if onOpen}<ChevronRight size={14} strokeWidth={1.8} />{:else}<FileLocationMenu path={item.path} />{/if}
  </span>
</div>

<style>
  .context-row { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 8px 0 14px; }
  .context-row.nested { padding-left: 32px; }
  .context-row.openable:hover { background: var(--bg-hover); }
  .body {
    flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; padding: 8px 0;
    border: 0; background: transparent; color: inherit; font: inherit; text-align: left;
  }
  button.body { cursor: pointer; }
  .name, .detail { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { font-size: 13px; font-weight: 500; }
  .detail { font-size: 11px; color: var(--color-text-muted); }
  .tag {
    flex: none; padding: 2px 8px; border: 0; border-radius: 999px; background: var(--bg-subtle);
    color: var(--color-text-muted); font: inherit; font-size: 11px; white-space: nowrap;
  }
  .tag.warning { color: var(--color-warning); background: color-mix(in srgb, var(--color-warning) 12%, transparent); }
  .tag-button { cursor: pointer; }
  .tag-button:hover { background: var(--bg-active); color: var(--color-text-main); }
  .tokens { flex: none; min-width: 56px; text-align: right; font-size: 11px; color: var(--color-text-muted); font-variant-numeric: tabular-nums; }
  .end { display: inline-flex; justify-content: center; width: 36px; flex: none; }
  .end > :global(svg) { color: var(--color-text-muted); opacity: 0.6; }
</style>
