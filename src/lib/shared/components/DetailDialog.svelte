<script>
  // Purpose: A large window over the current page for reading something in full.
  import { X } from "lucide-svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { overlayClose } from "$lib/shared/utils/overlayClose.js";

  /**
   * @type {{
   *   title: string, subtitle?: string, onClose: () => void, icon?: import("svelte").Snippet,
   *   actions?: import("svelte").Snippet, children: import("svelte").Snippet,
   * }}
   */
  let { title, subtitle = "", onClose, icon = undefined, actions = undefined, children } = $props();
  const closeOutside = overlayClose(() => onClose());

  /** @type {HTMLDivElement | undefined} */
  let dialog = $state();

  $effect(() => {
    const before = document.activeElement;
    dialog?.focus({ preventScroll: true });
    return () => { if (before instanceof HTMLElement) before.focus({ preventScroll: true }); };
  });

  /** @param {KeyboardEvent} event */
  function onKeydown(event) {
    if (event.key !== "Escape" || event.isComposing || event.defaultPrevented) return;
    // Something opened on top of this window closes first.
    const dialogs = document.querySelectorAll('[aria-modal="true"]');
    if (dialogs[dialogs.length - 1] === dialog) onClose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="overlay" onclick={closeOutside}>
  <div class="window" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" bind:this={dialog}>
    <header data-tauri-drag-region>
      {#if icon}<span class="icon">{@render icon()}</span>{/if}
      <div class="titles" data-tauri-drag-region>
        <h3>{title}</h3>
        {#if subtitle}<p title={subtitle}>{subtitle}</p>{/if}
      </div>
      <div class="actions">
        {@render actions?.()}
        <Tooltip label={$t("skills.viewer.close")} placement="bottom-end">
          <button type="button" class="icon-btn" onclick={onClose} aria-label={$t("skills.viewer.close")}><X size={18} /></button>
        </Tooltip>
      </div>
    </header>
    {@render children()}
  </div>
</div>

<style>
  .overlay { padding: 36px 48px; box-sizing: border-box; }
  .window {
    display: flex; flex-direction: column; width: min(1120px, 100%); height: min(860px, 100%); overflow: hidden; outline: none;
    border-radius: var(--radius-window); background: var(--bg-modal); color: var(--color-text-main); box-shadow: var(--shadow-modal);
  }
  header { display: flex; align-items: center; gap: 12px; flex: none; min-height: 68px; padding: 0 20px; border-bottom: 1px solid var(--border-color); }
  .icon { display: inline-flex; flex: none; align-items: center; justify-content: center; width: 34px; height: 34px; border-radius: 9px; background: var(--bg-hover); color: var(--color-text-muted); }
  .titles { flex: 1; min-width: 0; }
  h3, p { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  h3 { font-size: 15px; font-weight: 600; }
  p { margin-top: 2px; font-size: 12px; color: var(--color-text-muted); }
  .actions { display: flex; flex: none; align-items: center; gap: 8px; }
</style>
