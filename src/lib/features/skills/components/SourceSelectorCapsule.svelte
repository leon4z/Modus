<script>
  // Purpose: Select a concrete Skill content source with the shared capsule interaction.
  import { capsuleFit } from "$lib/shared/utils/capsuleFit.js";
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import { Blocks } from "lucide-svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";

  let {
    sources = [],
    activeKey = "",
    ariaLabel = "Sources",
    class: className = "",
    onSelect = () => {},
  } = $props();

  let compact = $state(false);

  /** @param {any} source */
  function sourceTitle(source) {
    return [source?.label, source?.path].filter(Boolean).join("\n");
  }

  /** @param {any} source */
  function sourceAriaLabel(source) {
    const suffix = source?.duplicateCount > 1 ? ` ${source.duplicateIndex}` : "";
    return `${source?.label || ""}${suffix}`.trim() || source?.path || "";
  }
</script>

<div
  use:slidingPill
  class="source-selector-capsule {className}"
  role="group"
  aria-label={ariaLabel}
>
  <div class="source-selector-capsule__measure" aria-hidden="true" use:capsuleFit={({ available, full }) => (compact = full > available)}>
    {#each sources as source (source.key)}
      <div class="source-selector-capsule__segment">
        {#if source.pathOrigin === "generic"}
          <Blocks size={16} />
        {:else}
          <ToolIcon toolId={source.toolId} size={16} />
        {/if}
        <span class="source-selector-capsule__label">{source.label}</span>
      </div>
    {/each}
  </div>

  {#each sources as source (source.key)}
    <Tooltip label={compact && activeKey !== source.key ? sourceTitle(source) : ""} placement="bottom" maxWidth="320px">
      <button
        type="button"
        class="source-selector-capsule__segment"
        class:is-active={activeKey === source.key}
        class:icon-only={compact && activeKey !== source.key}
        class:is-abnormal={source.abnormal}
        aria-pressed={activeKey === source.key}
        aria-label={sourceAriaLabel(source)}
        onclick={() => onSelect(source.key)}
      >
        {#if source.pathOrigin === "generic"}
          <Blocks size={16} />
        {:else}
          <ToolIcon toolId={source.toolId} size={16} />
        {/if}
        {#if !compact || activeKey === source.key}
          <span class="source-selector-capsule__label">{source.label}</span>
        {/if}
        {#if source.duplicateCount > 1}
          <span class="source-selector-capsule__badge">{source.duplicateIndex}</span>
        {/if}
      </button>
    </Tooltip>
  {/each}
</div>

<style>
  .source-selector-capsule {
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

  .source-selector-capsule__segment {
    position: relative;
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

  .source-selector-capsule__measure {
    position: fixed;
    top: 0;
    left: 0;
    display: inline-flex;
    gap: 2px;
    width: max-content;
    padding: 2px;
    transform: translate(-10000px, -10000px);
    visibility: hidden;
    pointer-events: none;
  }

  .source-selector-capsule__segment.icon-only {
    width: 36px;
    padding: 0;
  }

  .source-selector-capsule__segment:hover {
    background: var(--bg-hover);
  }

  .source-selector-capsule__segment:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  .source-selector-capsule__segment.is-active {
    background: var(--toolbar-pill-selected);
  }

  .source-selector-capsule__segment.is-abnormal {
    color: var(--color-warning);
  }

  .source-selector-capsule__segment.is-abnormal.is-active {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--color-warning) 34%, transparent);
  }

  .source-selector-capsule__segment:disabled {
    cursor: default;
    opacity: 0.55;
  }

  .source-selector-capsule__label {
    min-width: 0;
  }

  .source-selector-capsule__badge {
    position: absolute;
    top: -4px;
    right: -4px;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    border-radius: 999px;
    border: 1px solid var(--bg-card);
    background: var(--color-warning);
    color: var(--bg-card);
    font-size: 10px;
    font-weight: 600;
    line-height: 12px;
    box-sizing: border-box;
  }

</style>
