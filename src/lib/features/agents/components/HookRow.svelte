<script>
  // Purpose: One app or script an agent runs by itself, and when. Without a clear source, the command says what it is.
  import { ChevronRight } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import StatusTag from "./StatusTag.svelte";
  import { hookName, hookTitle, isHookProblem } from "../domain/agentContext.js";

  /** @type {{ hook: any, agent: string, nested?: boolean, showOrigin?: boolean, showStatus?: boolean, onOpen: () => void }} */
  let { hook, agent, onOpen, nested = false, showOrigin = true, showStatus = true } = $props();
</script>

<div class="row" data-locate={isHookProblem(hook) ? "hook-problem" : undefined} class:nested>
  <button type="button" class="body" title={hookTitle($t, hook, Infinity)} onclick={onOpen}>
    <span class="name">{hookName($t, hook)}</span>
    <span class="detail">{#if hook.source}{hookTitle($t, hook)}{:else}<code>{hook.command}</code>{/if}</span>
  </button>
  {#if showStatus}<StatusTag item={hook} {agent} />{/if}
  {#if hook.everyone}<span class="tag">{$t("tools.member.all")}</span>{/if}
  {#if showOrigin && hook.origin !== "personal"}<span class="tag">{$t(`agents.origin.${hook.origin}`)}</span>{/if}
  <span class="end"><ChevronRight size={14} strokeWidth={1.8} /></span>
</div>

<style>
  .row { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 8px 0 14px; }
  .row:hover { background: var(--bg-hover); }
  .row.nested { padding-left: var(--nested-indent, 32px); }
  .body {
    flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; padding: 8px 0;
    border: 0; background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer;
  }
  .name, .detail { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { font-size: 13px; font-weight: 500; }
  .detail { font-size: 11px; color: var(--color-text-muted); }
  .detail code { font-family: var(--font-mono, ui-monospace, monospace); font-size: 11px; }
  .tag {
    flex: none; padding: 2px 8px; border: 0; border-radius: 999px; background: var(--bg-subtle);
    color: var(--color-text-muted); font: inherit; font-size: 11px; white-space: nowrap;
  }
  .end { display: inline-flex; justify-content: center; width: 36px; flex: none; color: var(--color-text-muted); opacity: 0.6; }
</style>
