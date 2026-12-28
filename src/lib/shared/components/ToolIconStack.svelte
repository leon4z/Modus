<script>
  // Purpose: Show which tools can use an item, with the full list in the tooltip.
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";

  /** @type {{ tools?: { id: string, name?: string }[], hint?: string, max?: number }} */
  let { tools = [], hint = "", max = 4 } = $props();

  let names = $derived(tools.map((tool) => tool.name || tool.id).join(" · "));
  let label = $derived([hint, names].filter(Boolean).join("\n"));
</script>

  <Tooltip class="skill-tip" {label} placement="top-end" maxWidth="200px">
  <span class="tool-icon-stack" role="img" aria-label={label}>
    {#each tools.slice(0, max) as tool (tool.id)}
      <ToolIcon toolId={tool.id} size={16} />
    {/each}
    {#if tools.length > max}<span class="tool-icon-stack__more">+{tools.length - max}</span>{/if}
  </span>
</Tooltip>

<style>
  .tool-icon-stack { display: inline-flex; align-items: center; gap: 9px; min-height: 20px; }
  .tool-icon-stack__more {
    min-width: 2ch;
    color: var(--color-text-muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
</style>
