<script>
  // Purpose: A line in a list that unfolds more rows. It starts folded.
  import { ChevronRight } from "lucide-svelte";

  /** @type {{ title: string, detail: string | number, end?: string, children: import("svelte").Snippet }} */
  let { title, detail, end = "", children } = $props();
  let open = $state(false);
</script>

<div class="fold">
  <button type="button" aria-expanded={open} onclick={() => (open = !open)}>
    <ChevronRight size={14} strokeWidth={1.8} />{title} <span>{detail}</span>
  </button>
  {#if end}<span class="end">{end}</span>{/if}
</div>
{#if open}{@render children()}{/if}

<style>
  .fold { display: flex; align-items: center; gap: 10px; min-height: 44px; padding-right: 54px; }
  .fold:hover { background: var(--bg-hover); }
  button {
    flex: 1; min-width: 0; align-self: stretch; display: flex; align-items: center; gap: 8px; padding: 0 0 0 10px;
    border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 13px; text-align: left; cursor: pointer;
  }
  button :global(svg) { flex: none; color: var(--color-text-muted); transition: transform 0.15s ease; }
  button[aria-expanded="true"] :global(svg) { transform: rotate(90deg); }
  span { color: var(--color-text-muted); font-size: 12px; font-variant-numeric: tabular-nums; }
  .end { min-width: 56px; text-align: right; font-size: 11px; }
  @media (prefers-reduced-motion: reduce) { button :global(svg) { transition: none; } }
</style>
