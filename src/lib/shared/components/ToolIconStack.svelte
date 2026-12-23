<script>
  // Purpose: Show which tools can use an item, with the full list in the tooltip.
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";

  /** @type {{ tools?: { id: string, name?: string }[], hint?: string, max?: number, empty?: string }} */
  let { tools = [], hint = "", max = 4, empty = "" } = $props();

  let names = $derived(tools.map((tool) => tool.name || tool.id).join(" · "));
  let label = $derived([hint, names].filter(Boolean).join("\n"));
</script>

{#if !tools.length && empty}
  <span class="tool-icon-stack tool-icon-stack__empty">{empty}</span>
{:else}
  <Tooltip class="skill-tip" {label} placement="left" maxWidth="280px">
    <span class="tool-icon-stack" role="img" aria-label={label}>
      {#each tools.slice(0, max) as tool (tool.id)}
        <ToolIcon toolId={tool.id} size={16} />
      {/each}
      {#if tools.length > max}<span class="tool-icon-stack__more">+{tools.length - max}</span>{/if}
    </span>
  </Tooltip>
{/if}

<style>
  .tool-icon-stack { display: inline-flex; align-items: center; gap: 9px; min-height: 20px; }
  .tool-icon-stack__empty { color: var(--color-text-muted); font-size: 11px; }
  .tool-icon-stack__more {
    min-width: 2ch;
    color: var(--color-text-muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
</style>
