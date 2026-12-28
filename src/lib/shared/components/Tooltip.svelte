<script>
  // Purpose: Shared app-owned tooltip for compact controls and warning markers.
  let {
    label = "",
    placement = "top",
    maxWidth = "280px",
    disabled = false,
    class: className = "",
    children = undefined,
  } = $props();

  let hasTooltip = $derived(Boolean(label) && !disabled);
</script>

<span
  class={`tooltip-host ${className}`.trim()}
  data-placement={placement}
  style={`--tooltip-max-width: ${maxWidth}`}
>
  {@render children?.()}
  {#if hasTooltip}
    <span class="tooltip-bubble" role="tooltip" aria-hidden="true">
      <span class="tooltip-text">{label}</span>
    </span>
  {/if}
</span>

<style>
  .tooltip-host {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    overflow: visible;
    min-width: 0;
    -webkit-app-region: no-drag;
  }

  .tooltip-host:hover,
  .tooltip-host:focus-within {
    z-index: 100;
  }

  .tooltip-bubble {
    position: absolute;
    width: max-content;
    max-width: min(var(--tooltip-max-width, 280px), 52vw);
    padding: 7px 9px;
    border-radius: 8px;
    background: var(--bg-menu);
    color: var(--color-text-main);
    font-size: 11px;
    font-weight: 500;
    line-height: 1.4;
    text-align: left;
    white-space: normal;
    box-shadow: var(--shadow-popover);
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.12s ease, transform 0.12s ease;
    z-index: 80;
  }

  .tooltip-text {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .tooltip-host[data-placement="top"] .tooltip-bubble {
    left: 50%;
    bottom: calc(100% + 6px);
    transform: translateX(-50%) translateY(4px);
  }

  .tooltip-host[data-placement="bottom"] .tooltip-bubble {
    left: 50%;
    top: calc(100% + 6px);
    transform: translateX(-50%) translateY(-4px);
  }

  .tooltip-host[data-placement="bottom-end"] .tooltip-bubble {
    right: 0;
    top: calc(100% + 6px);
    transform: translateY(-4px);
  }

  .tooltip-host:is([data-placement="top-start"], [data-placement="top-end"]) .tooltip-bubble {
    bottom: calc(100% + 6px);
    transform: translateY(4px);
  }

  .tooltip-host[data-placement="top-start"] .tooltip-bubble { left: 0; }
  .tooltip-host[data-placement="top-end"] .tooltip-bubble { right: 0; }

  .tooltip-host[data-placement="left"] .tooltip-bubble {
    right: calc(100% + 6px);
    top: 50%;
    transform: translateY(-50%) translateX(4px);
  }

  .tooltip-host[data-placement="right"] .tooltip-bubble {
    left: calc(100% + 6px);
    top: 50%;
    transform: translateY(-50%) translateX(-4px);
  }

  .tooltip-host:hover .tooltip-bubble,
  .tooltip-host:focus-within .tooltip-bubble {
    opacity: 1;
  }

  .tooltip-host[data-placement="top"]:hover .tooltip-bubble,
  .tooltip-host[data-placement="top"]:focus-within .tooltip-bubble {
    transform: translateX(-50%) translateY(0);
  }

  .tooltip-host[data-placement="bottom"]:hover .tooltip-bubble,
  .tooltip-host[data-placement="bottom"]:focus-within .tooltip-bubble {
    transform: translateX(-50%) translateY(0);
  }

  .tooltip-host[data-placement="bottom-end"]:hover .tooltip-bubble,
  .tooltip-host[data-placement="bottom-end"]:focus-within .tooltip-bubble {
    transform: translateY(0);
  }

  .tooltip-host:is([data-placement="top-start"], [data-placement="top-end"]):is(:hover, :focus-within) .tooltip-bubble {
    transform: translateY(0);
  }

  .tooltip-host[data-placement="left"]:hover .tooltip-bubble,
  .tooltip-host[data-placement="left"]:focus-within .tooltip-bubble {
    transform: translateY(-50%) translateX(0);
  }

  .tooltip-host[data-placement="right"]:hover .tooltip-bubble,
  .tooltip-host[data-placement="right"]:focus-within .tooltip-bubble {
    transform: translateY(-50%) translateX(0);
  }
  .tooltip-host.skill-tip .tooltip-text {
    display: block;
    white-space: pre-line;
  }
  .tooltip-host.skill-tip:hover .tooltip-bubble {
    transition-delay: 300ms;
  }
  .tooltip-host.skill-tip:focus-within:not(:hover) .tooltip-bubble {
    opacity: 0;
  }
  .tooltip-host.skill-tip:has(:focus-visible) .tooltip-bubble,
  :global(.item-card:has(.name:focus-visible) .end) .tooltip-host.skill-tip .tooltip-bubble {
    opacity: 1;
    transition-delay: 0ms;
  }
</style>
