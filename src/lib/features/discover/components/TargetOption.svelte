<script>
  // Purpose: One agent to choose in an install window, and why it may not be available.
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";

  /** @type {{ toolId: string, name: string, label?: string, value: string, group: string[], hint?: string, tag?: string, taken?: boolean, busy?: boolean, nested?: boolean, inside?: boolean }} */
  let { toolId, name, label = undefined, value, group = $bindable(), hint = "", tag = "", taken = false, busy = false, nested = false, inside = false } = $props();

  // `bind:group` only knows the boxes of its own component.
  function toggle() {
    group = group.includes(value) ? group.filter((other) => other !== value) : [...group, value];
  }
</script>

<label class:taken class:nested class:inside>
  <input type="checkbox" class="check-field" aria-label={label} {value} checked={group.includes(value)} onchange={toggle} disabled={busy || taken} />
  {#if !inside}<ToolIcon {toolId} size={16} />{/if}
  <span class="body">
    <span>{name}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </span>
  {#if tag}<span class="tag">{tag}</span>{/if}
</label>

<style>
  label { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 6px 14px; font-size: 13px; cursor: pointer; }
  label:hover { background: var(--bg-hover); }
  label.nested { min-height: 36px; padding-left: 38px; }
  label.inside { min-height: 36px; padding-left: 66px; }
  label.nested.inside { padding-left: 64px; }
  label.taken { cursor: default; }
  .taken .body { color: var(--color-text-muted); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .hint { font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
</style>
