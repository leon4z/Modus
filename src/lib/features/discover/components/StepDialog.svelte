<script>
  // Purpose: The small window in which something is added or removed, with its buttons at the bottom.
  import { X } from "lucide-svelte";
  import { onMount } from "svelte";
  import { t } from "$lib/shared/i18n/index.js";

  /**
   * It stays open while `busy`. `covered` means another window is on top and takes Escape.
   * @type {{ title: string, busy?: boolean, covered?: boolean, onClose: () => void, children: import("svelte").Snippet, footer: import("svelte").Snippet }}
   */
  let { title, busy = false, covered = false, onClose, children, footer } = $props();

  /** @type {HTMLDivElement | undefined} */
  let dialog = $state();

  onMount(() => dialog?.focus({ preventScroll: true }));

  function close() {
    if (!busy) onClose();
  }

  /** @param {KeyboardEvent} event */
  function onKeydown(event) {
    if (event.key === "Escape" && !event.isComposing && !covered) close();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="overlay" onmousedown={(event) => { if (event.target === event.currentTarget) close(); }}>
  <div class="modal step" role="dialog" aria-modal="true" aria-labelledby="step-dialog-title" tabindex="-1" bind:this={dialog}>
    <div class="modal-header">
      <h3 class="modal-title" id="step-dialog-title">{title}</h3>
      <button type="button" class="icon-btn" aria-label={$t("skills.viewer.close")} onclick={close}><X size={16} /></button>
    </div>
    <div class="modal-body">{@render children()}</div>
    <div class="modal-footer">{@render footer()}</div>
  </div>
</div>

<style>
  .step { width: min(540px, 92vw); max-height: 82vh; outline: none; }
  .modal-title { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
