<script>
  // Purpose: One line about a result or a problem inside a window.
  import { AlertTriangle, CheckCircle2, Info } from "lucide-svelte";

  /** `info` is for what is not a problem. @type {{ done?: boolean, info?: boolean, children: import("svelte").Snippet, action?: import("svelte").Snippet }} */
  let { done = false, info = false, children, action = undefined } = $props();
</script>

<div class="notice" class:done class:info role={done || info ? "status" : "alert"}>
  {#if done}<CheckCircle2 size={14} strokeWidth={1.8} />{:else if info}<Info size={14} strokeWidth={1.8} />{:else}<AlertTriangle size={14} strokeWidth={1.8} />{/if}
  <span>{@render children()}</span>
  {@render action?.()}
</div>

<style>
  .notice { display: flex; align-items: center; gap: 8px; margin-bottom: 12px; padding: 9px 12px; border-radius: 10px; background: var(--bg-group); font-size: 13px; }
  span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .notice > :global(svg) { flex: none; color: var(--color-warning); }
  .notice.done > :global(svg) { color: var(--color-success); }
  .notice.info > :global(svg) { color: var(--color-text-muted); }
</style>
