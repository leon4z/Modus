<script>
  // Purpose: Find text in the one file on screen.
  import { ChevronDown, ChevronUp, Search, X } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { countCurrentContentMatches, stepCurrentContentMatchIndex } from "$lib/shared/utils/currentContentSearch.js";

  /** `target` is what the editor marks and scrolls to. @type {{ content: string, target: { query: string, index: number, version: number } }} */
  let { content, target = $bindable() } = $props();

  let open = $state(false);
  let query = $state("");
  let index = $state(0);
  let version = $state(0);
  /** @type {HTMLInputElement | undefined} */
  let input = $state();
  let wanted = $derived(open ? query.trim() : "");
  let count = $derived(countCurrentContentMatches(content, wanted));
  let current = $derived(Math.min(index, Math.max(0, count - 1)));

  $effect(() => { target = { query: wanted, index: current, version }; });

  export function focus() {
    open = true;
    setTimeout(() => input?.focus(), 0);
  }

  function close() {
    open = false;
    query = "";
  }

  /** @param {"next" | "previous"} direction */
  function step(direction) {
    index = stepCurrentContentMatchIndex(current, count, direction);
    version += 1;
  }

  /** @param {KeyboardEvent} event */
  function onKeydown(event) {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      // The window behind must stay open.
      event.preventDefault();
      close();
    } else if (event.key === "Enter") {
      event.preventDefault();
      step(event.shiftKey ? "previous" : "next");
    }
  }
</script>

{#if open}
  <div class="search-input-wrap">
    <span class="search-input-wrap__icon" aria-hidden="true"><Search size={13} strokeWidth={1.8} /></span>
    <input
      bind:this={input} bind:value={query} class="search-input" type="text" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" placeholder={$t("file_workspace_search.placeholder_current_content")}
      oninput={() => { index = 0; version += 1; }} onkeydown={onKeydown}
    />
    {#if wanted}
      <span class="matches">{count ? `${current + 1}/${count}` : "0/0"}</span>
      <button type="button" class="icon-btn-tiny" disabled={!count} onclick={() => step("previous")} aria-label={$t("editor.search.previous")}><ChevronUp size={13} strokeWidth={1.8} /></button>
      <button type="button" class="icon-btn-tiny" disabled={!count} onclick={() => step("next")} aria-label={$t("editor.search.next")}><ChevronDown size={13} strokeWidth={1.8} /></button>
    {/if}
    <button type="button" class="icon-btn-tiny" onclick={close} aria-label={$t("global.search.close")}><X size={13} /></button>
  </div>
{:else}
  <button type="button" class="refresh-btn" onclick={focus} aria-label={$t("global.search.title")}><Search size={14} strokeWidth={1.8} /></button>
{/if}

<style>
  .search-input-wrap { width: 260px; }
  .matches { flex: none; font-size: 11px; color: var(--color-text-muted); font-variant-numeric: tabular-nums; }
</style>
