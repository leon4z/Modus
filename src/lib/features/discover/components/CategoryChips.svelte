<script>
  // Purpose: Choose one group, or all of them.
  import { t } from "$lib/shared/i18n/index.js";

  /** @type {{ options: { id: string, label: string }[], value: string, label?: string }} */
  let { options, value = $bindable(), label = $t("discover.categories") } = $props();
</script>

<div class="categories" role="group" aria-label={label}>
  {#each [{ id: "", label: $t("discover.category.all") }, ...options] as option (option.id)}
    <button type="button" class:active={value === option.id} aria-pressed={value === option.id} onclick={() => (value = option.id)}>{option.label}</button>
  {/each}
</div>

<style>
  .categories { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 14px; }
  button { min-height: 28px; padding: 0 12px; border: 0; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font: inherit; font-size: 12px; cursor: pointer; }
  button:hover { background: var(--bg-active); color: var(--color-text-main); }
  button.active { background: var(--color-text-main); color: var(--bg-main); }
</style>
