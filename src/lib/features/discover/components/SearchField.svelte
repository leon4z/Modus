<script>
  // Purpose: The search box of the current tab, in the window toolbar like the search of the other pages.
  import { Search, X } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";

  /** @type {{ value: string, input?: HTMLInputElement, label: string, oninput?: () => void, onpaste?: (event: ClipboardEvent) => void, onClear: () => void, onSubmit?: () => void, action?: import("svelte").Snippet }} */
  let { value = $bindable(), input = $bindable(), label, oninput = undefined, onpaste = undefined, onClear, onSubmit = undefined, action = undefined } = $props();

  /** @param {SubmitEvent} event */
  function submit(event) {
    event.preventDefault();
    onSubmit?.();
  }
</script>

<form class="workspace-search-anchor" onsubmit={submit}>
  <div class="search-input-wrap">
    <span class="search-input-wrap__icon" aria-hidden="true"><Search size={13} strokeWidth={1.8} /></span>
    <input bind:value bind:this={input} {oninput} {onpaste} class="search-input" type="text" placeholder={label} aria-label={label} autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" />
    {@render action?.()}
    {#if value}
      <button type="button" class="icon-btn-tiny" aria-label={$t("discover.clear")} onclick={onClear}><X size={12} strokeWidth={1.8} /></button>
    {/if}
  </div>
</form>
