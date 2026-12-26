<script>
  // Purpose: Offer the ways out of the app for the file on screen.
  import { AppWindow, Copy, Ellipsis, FolderOpen, SquarePen } from "lucide-svelte";
  import { openInTextEditor, revealInFinder } from "$lib/shared/api/openFile.js";
  import { APP_CONTEXT_MENU_OPEN_EVENT } from "$lib/shared/utils/contextMenuEvents.js";
  import { t } from "$lib/shared/i18n/index.js";

  /** `page` leads to the page of Modus that manages the file. @type {{ path: string, page?: { label: string, open: () => void } | null }} */
  let { path, page = null } = $props();
  /** @type {HTMLButtonElement | undefined} */
  let trigger = $state();
  /** @type {{ top: number, right: number } | null} */
  let place = $state(null);
  let failed = $state("");

  function close() {
    place = null;
    failed = "";
  }

  function toggle() {
    if (place || !trigger) return close();
    window.dispatchEvent(new CustomEvent(APP_CONTEXT_MENU_OPEN_EVENT, { detail: { source: "file" } }));
    const rect = trigger.getBoundingClientRect();
    place = { top: rect.bottom + 4, right: document.documentElement.clientWidth - rect.right };
  }

  /** @param {(path: string) => Promise<void>} action @param {string} failure */
  async function run(action, failure) {
    try {
      await action(path);
      close();
    } catch {
      failed = failure;
    }
  }

  $effect(() => {
    void path;
    close();
  });

  $effect(() => {
    if (!place) return;
    const onPointerDown = (/** @type {MouseEvent} */ event) => {
      if (!(event.target instanceof Element) || !event.target.closest(".file-location")) close();
    };
    // Capture keeps Escape from also closing the dialog behind the menu.
    const onKeydown = (/** @type {KeyboardEvent} */ event) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      close();
      trigger?.focus();
    };
    const onOtherMenu = (/** @type {Event} */ event) => {
      if (/** @type {CustomEvent} */ (event).detail?.source !== "file") close();
    };
    window.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeydown, true);
    window.addEventListener("resize", close);
    window.addEventListener(APP_CONTEXT_MENU_OPEN_EVENT, onOtherMenu);
    return () => {
      window.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeydown, true);
      window.removeEventListener("resize", close);
      window.removeEventListener(APP_CONTEXT_MENU_OPEN_EVENT, onOtherMenu);
    };
  });
</script>

<div class="file-location">
  <button
    type="button"
    class="file-viewer-icon-btn"
    aria-label={$t("file_location.more")}
    aria-haspopup="menu"
    aria-expanded={place !== null}
    bind:this={trigger}
    onclick={toggle}
  >
    <Ellipsis size={16} strokeWidth={1.8} />
  </button>
  {#if place}
    <div class="app-context-menu" role="menu" style:top={`${place.top}px`} style:right={`${place.right}px`}>
      {#if page}
        <button type="button" role="menuitem" class="app-context-menu__item" onclick={page.open}>
          <AppWindow size={14} /><span>{page.label}</span>
        </button>
      {/if}
      <button type="button" role="menuitem" class="app-context-menu__item" onclick={() => run(revealInFinder, "file_location.reveal_failed")}>
        <FolderOpen size={14} /><span>{$t("skills.ui.reveal")}</span>
      </button>
      <button type="button" role="menuitem" class="app-context-menu__item" onclick={() => run(openInTextEditor, "file_location.edit_failed")}>
        <SquarePen size={14} /><span>{$t("file_location.edit")}</span>
      </button>
      <button type="button" role="menuitem" class="app-context-menu__item" onclick={() => run((value) => navigator.clipboard.writeText(value), "context_menu.copy_failed")}>
        <Copy size={14} /><span>{$t("file_location.copy_path")}</span>
      </button>
      {#if failed}<div class="app-context-menu__status" role="alert">{$t(failed)}</div>{/if}
    </div>
  {/if}
</div>

<style>
  .file-location { display: inline-flex; }
  .file-viewer-icon-btn[aria-expanded="true"] { background: var(--bg-hover); color: var(--color-text-main); opacity: 1; }
</style>
