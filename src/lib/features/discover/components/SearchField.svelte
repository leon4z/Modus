<script>
  // Purpose: The search box above each list.
  import { Search, X } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";

  /** @type {{ value: string, input?: HTMLInputElement, label: string, oninput?: () => void, onpaste?: (event: ClipboardEvent) => void, onClear: () => void }} */
  let { value = $bindable(), input = $bindable(), label, oninput = undefined, onpaste = undefined, onClear } = $props();
</script>

<div class="text-field-group">
  <Search size={14} strokeWidth={1.8} aria-hidden="true" />
  <input bind:value bind:this={input} {oninput} {onpaste} placeholder={label} aria-label={label} autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
  {#if value}
    <button type="button" class="clear" aria-label={$t("discover.clear")} onclick={onClear}><X size={14} strokeWidth={1.8} /></button>
  {/if}
</div>

<style>
  .text-field-group { flex: 1; }
  .text-field-group :global(svg) { flex: none; color: var(--color-text-muted); }
  .clear { display: inline-flex; padding: 4px; border: 0; background: transparent; cursor: pointer; }
</style>
