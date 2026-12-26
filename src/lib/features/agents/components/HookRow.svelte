<script>
  // Purpose: One command an agent runs by itself, when it runs, and what is wrong with it.
  import { ChevronRight } from "lucide-svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { hookTitle, isHookProblem } from "../domain/agentContext.js";

  /** @type {{ hook: any, agent: string, nested?: boolean, showOrigin?: boolean, onOpen: () => void }} */
  let { hook, agent, onOpen, nested = false, showOrigin = true } = $props();

  /** @param {any} hook */
  function note(hook) {
    if (!hook.reason || hook.state !== "blocked") return "";
    return $t(`agents.reason.${hook.reason}`, { agent, path: formatPath(hook.missing || "") });
  }
</script>

<div class="row" data-hook-problem={isHookProblem(hook) || undefined} class:nested class:off={hook.state === "blocked" && !isHookProblem(hook)}>
  <button type="button" class="body" onclick={onOpen}>
    <span class="name" title={hookTitle($t, hook, Infinity)}>{hookTitle($t, hook)}</span>
    <span class="detail">
      {#if note(hook)}<span class="note" class:warning={isHookProblem(hook)}>{note(hook)}</span>{/if}
      {#if !hook.missing}<code>{hook.command}</code>{/if}
    </span>
  </button>
  {#if hook.state !== "blocked" && hook.reason}
    <Tooltip label={$t(`agents.reason.${hook.reason}`, { agent })} placement="left">
      <span class="tag warning">{$t(`agents.state.${hook.reason}`)}</span>
    </Tooltip>
  {/if}
  {#if showOrigin && hook.origin !== "personal"}<span class="tag">{$t(`agents.origin.${hook.origin}`)}</span>{/if}
  <span class="end"><ChevronRight size={14} strokeWidth={1.8} /></span>
</div>

<style>
  .row { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 8px 0 14px; }
  .row:hover { background: var(--bg-hover); }
  .row.nested { padding-left: var(--nested-indent, 32px); }
  .row.off .name { color: var(--color-text-muted); }
  .body {
    flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; padding: 8px 0;
    border: 0; background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer;
  }
  .name, .detail { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { font-size: 13px; font-weight: 500; }
  .detail { font-size: 11px; color: var(--color-text-muted); }
  .detail code { font-family: var(--font-mono, ui-monospace, monospace); font-size: 11px; }
  .note { margin-right: 6px; }
  .note.warning { color: var(--color-warning); }
  .tag {
    flex: none; padding: 2px 8px; border: 0; border-radius: 999px; background: var(--bg-subtle);
    color: var(--color-text-muted); font: inherit; font-size: 11px; white-space: nowrap;
  }
  .tag.warning { color: var(--color-warning); background: color-mix(in srgb, var(--color-warning) 12%, transparent); }
  .end { display: inline-flex; justify-content: center; width: 36px; flex: none; color: var(--color-text-muted); opacity: 0.6; }
</style>
