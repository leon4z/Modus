<script>
  // Purpose: Choose one agent. Every name shows when there is room. Otherwise only the selected one does,
  // and the others are icons with a tooltip.
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { capsuleFit } from "$lib/shared/utils/capsuleFit.js";
  import { toolSelectorIconWidth } from "$lib/shared/utils/toolSelectorCapsule.js";

  // An item may carry its own `id` plus a `toolId` for the icon, when one tool appears more than once.
  let {
    /** @type {any[]} */
    tools = [],
    activeToolId = null,
    disabled = false,
    ariaLabel = "Agents",
    class: className = "",
    onSelect = () => {},
  } = $props();

  let compact = $state(false);
  let iconWidth = $state(toolSelectorIconWidth(0, 0, 0));

  /** @param {{ available: number, full: number, longest: number }} size */
  function fit({ available, full, longest }) {
    compact = full > available;
    // Reserve the longest name, so icons keep their width when the selection changes.
    iconWidth = toolSelectorIconWidth(available, tools.length, longest);
  }
</script>

<div
  use:slidingPill
  class="tool-selector-capsule {className}"
  role="group"
  aria-label={ariaLabel}
  style:--tool-icon-width={`${iconWidth}px`}
>
  <div
    use:capsuleFit={fit}
    class="tool-selector-capsule__measure"
    aria-hidden="true"
    style="position: fixed; top: 0; left: 0; transform: translate(-10000px, -10000px); visibility: hidden;"
  >
    {#each tools as tool (tool.id)}
      <div class="tool-selector-capsule__segment tool-selector-capsule__segment--measure">
        <ToolIcon toolId={tool.toolId || tool.id} size={16} />
        <span class="tool-selector-capsule__label">{tool.name}</span>
      </div>
    {/each}
  </div>

  {#each tools as tool (tool.id)}
    <Tooltip label={compact && activeToolId !== tool.id ? tool.name : ""} placement="bottom">
      <button
        type="button"
        class="tool-selector-capsule__segment"
        class:is-active={activeToolId === tool.id}
        class:icon-only={compact && activeToolId !== tool.id}
        aria-pressed={activeToolId === tool.id}
        aria-label={tool.name}
        {disabled}
        onclick={() => onSelect(tool.id)}
      >
        <ToolIcon toolId={tool.toolId || tool.id} size={16} />
        {#if !compact || activeToolId === tool.id}
          <span class="tool-selector-capsule__label">{tool.name}</span>
        {/if}
      </button>
    </Tooltip>
  {/each}
</div>

<style>
  .tool-selector-capsule {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    width: max-content;
    max-width: 100%;
    flex-wrap: wrap;
    min-height: var(--header-ghost-control-size, 32px);
    padding: 2px;
    color: var(--color-text-muted);
    background: var(--toolbar-pill-bg);
    border-radius: 16px;
    box-sizing: border-box;
    overflow: visible;
    flex: 0 0 auto;
    -webkit-app-region: no-drag;
    box-shadow: var(--toolbar-pill-shadow);
  }

  .tool-selector-capsule__measure {
    z-index: -1;
    display: inline-flex;
    gap: 2px;
    width: max-content;
    padding: 2px;
    pointer-events: none;
    box-sizing: border-box;
  }

  .tool-selector-capsule__segment {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    color: var(--color-text-main);
    background: transparent;
    border: 0;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 400;
    line-height: 1;
    white-space: nowrap;
    cursor: pointer;
    transition: background 0.15s ease;
    box-sizing: border-box;
    flex: 0 0 auto;
  }

  .tool-selector-capsule__segment.icon-only {
    width: var(--tool-icon-width);
    padding: 0;
  }

  .tool-selector-capsule__segment:hover {
    background: var(--bg-hover);
  }

  .tool-selector-capsule__segment:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  .tool-selector-capsule__segment.is-active {
    background: var(--toolbar-pill-selected);
  }

  .tool-selector-capsule__segment:disabled {
    cursor: default;
    opacity: 0.55;
  }

  .tool-selector-capsule__segment--measure {
    pointer-events: none;
  }

  .tool-selector-capsule__label {
    min-width: 0;
  }

</style>
