<script>
  // Purpose: Shared compact source/read view-mode switch for file-like content.
  import { slidingPill } from "$lib/shared/utils/slidingPill.js";
  import { CodeXml, Eye } from "lucide-svelte";

  let {
    preview = $bindable(true),
    editing = false,
    sourceLabel = "Source",
    readLabel = "Read",
  } = $props();
</script>

{#if editing}
  <span class="source-read-mode-indicator" aria-label={sourceLabel}>
    <CodeXml size={14} strokeWidth={1.8} aria-hidden="true" />
    <span class="sr-only">{sourceLabel}</span>
  </span>
{:else}
  <div use:slidingPill class="source-read-mode-toggle" role="group" aria-label={`${sourceLabel} / ${readLabel}`}>
    <button
      type="button"
      class="mode-btn"
      class:active={!preview}
      onclick={() => (preview = false)}
      aria-label={sourceLabel}
      aria-pressed={!preview}
    >
      <CodeXml size={14} strokeWidth={1.8} aria-hidden="true" />
      <span class="sr-only">{sourceLabel}</span>
    </button>
    <button
      type="button"
      class="mode-btn"
      class:active={preview}
      onclick={() => (preview = true)}
      aria-label={readLabel}
      aria-pressed={preview}
    >
      <Eye size={14} strokeWidth={1.8} aria-hidden="true" />
      <span class="sr-only">{readLabel}</span>
    </button>
  </div>
{/if}

<style>
  .source-read-mode-toggle {
    --toolbar-pill-selected: var(--segmented-selected);
    --pill-radius: var(--segmented-item-radius);
    display: inline-grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    width: 76px;
    height: 30px;
    flex: 0 0 auto;
    align-items: stretch;
    background: var(--bg-subtle);
    border-radius: var(--segmented-track-radius);
    padding: var(--segmented-track-padding);
    overflow: visible;
    box-sizing: border-box;
  }
  .mode-btn {
    width: 100%;
    height: 100%;
    min-width: 0;
    font-size: 11px;
    font-weight: 500;
    padding: 0;
    border: none;
    border-radius: var(--segmented-item-radius);
    cursor: pointer;
    background: transparent;
    color: var(--color-text-main);
    transition: background 0.15s ease;
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .mode-btn:hover { background: var(--bg-hover); }
  .mode-btn.active {
    background: var(--toolbar-pill-selected);
  }
  .mode-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }
  .source-read-mode-indicator {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    min-width: 38px;
    height: 30px;
    font-size: 11px;
    font-weight: 500;
    color: var(--color-text-main);
    padding: 2px 9px;
    border: none;
    border-radius: var(--segmented-track-radius);
    background: var(--bg-subtle);
    white-space: nowrap;
    box-sizing: border-box;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
</style>
