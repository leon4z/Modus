<script>
  import { onMount } from "svelte";
  import { activeView } from "$lib/features/tools/index.js";
  import { appUpdateAvailable } from "$lib/features/appUpdates/index.js";
  import { confirmDiscard } from "$lib/shared/unsavedChanges.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { ScrollText, Blocks, Settings2, PlugZap, Settings, House, Bot, Compass } from "lucide-svelte";

  let currentView = $derived($activeView);

  const SIDEBAR_W_KEY = "modus.sidebar.width";
  const SIDEBAR_W_MIN = 160;
  const SIDEBAR_W_MAX = 360;
  const SIDEBAR_W_COLLAPSED = 0;
  let { collapsed = $bindable(false), sidebarWidth = $bindable(200) } = $props();
  let isResizing = $state(false);

  onMount(() => {
    try {
      const raw = localStorage.getItem(SIDEBAR_W_KEY);
      if (raw) {
        const n = parseInt(raw, 10);
        if (!Number.isNaN(n)) {
          sidebarWidth = Math.min(SIDEBAR_W_MAX, Math.max(SIDEBAR_W_MIN, n));
        }
      }
    } catch {
      /* ignore */
    }
  });

  /** @param {string} view */
  async function setView(view) {
    if (view === currentView || !(await confirmDiscard())) return;
    activeView.set(view);
  }

  /** @param {MouseEvent} e */
  function onSidebarResizeStart(e) {
    if (collapsed) return;
    e.preventDefault();
    isResizing = true;
    const startX = e.clientX;
    const startW = sidebarWidth;
    /** @param {MouseEvent} ev */
    function onMove(ev) {
      sidebarWidth = Math.min(SIDEBAR_W_MAX, Math.max(SIDEBAR_W_MIN, startW + (ev.clientX - startX)));
    }
    function finishResize() {
      isResizing = false;
      try {
        localStorage.setItem(SIDEBAR_W_KEY, String(sidebarWidth));
      } catch {
        /* ignore */
      }
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", finishResize);
      window.removeEventListener("blur", finishResize);
    }
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", finishResize);
    window.addEventListener("blur", finishResize);
  }
</script>

<aside
  class="sidebar"
  class:collapsed
  class:resizing={isResizing}
  data-tauri-drag-region
  style:width={collapsed ? `${SIDEBAR_W_COLLAPSED}px` : `${sidebarWidth}px`}
>
  {#if !collapsed}
    <div class="nav-section">
      <button class="nav-item" class:active={currentView === 'dashboard'} onclick={() => setView('dashboard')} aria-label={$t('sidebar.dashboard')}>
        <House size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.dashboard')}</span>
      </button>
      <button class="nav-item agents" class:active={currentView === 'agents'} onclick={() => setView('agents')} aria-label={$t('sidebar.agents')}>
        <Bot size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.agents')}</span>
      </button>
      <button class="nav-item rules" class:active={currentView === 'rules'} onclick={() => setView('rules')} aria-label={$t('sidebar.rules')}>
        <ScrollText size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.rules')}</span>
      </button>
      <button class="nav-item skills" class:active={currentView === 'skills'} onclick={() => setView('skills')} aria-label={$t('sidebar.skills')}>
        <Blocks size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.skills')}</span>
      </button>
      <button class="nav-item mcp" class:active={currentView === 'mcp'} onclick={() => setView('mcp')} aria-label={$t('sidebar.mcp')}>
        <PlugZap size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.mcp')}</span>
      </button>
      <button class="nav-item config" class:active={currentView === 'config'} onclick={() => setView('config')} aria-label={$t('sidebar.config')}>
        <Settings2 size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.config')}</span>
      </button>
      <button class="nav-item discover" class:active={currentView === 'discover'} onclick={() => setView('discover')} aria-label={$t('sidebar.discover')}>
        <Compass size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.discover')}</span>
      </button>
    </div>

    <div class="nav-bottom">
      <button class="nav-item" class:active={currentView === 'settings'} onclick={() => setView('settings')} aria-label={$t('sidebar.settings')}>
        <Settings size={16} strokeWidth={1.8} /> <span class="nav-label">{$t('sidebar.settings')}</span>
        {#if $appUpdateAvailable}
          <span class="nav-update-tag" aria-label={$t("sidebar.update_available")}>{$t("sidebar.update_tag")}</span>
        {/if}
      </button>
    </div>
    <button
      type="button"
      class="sidebar-resize-handle"
      aria-label={$t("global.a11y.resize_sidebar")}
      onmousedown={onSidebarResizeStart}
    ></button>
  {/if}
</aside>

<style>
  .sidebar {
    position: relative;
    box-sizing: border-box;
    /* Native rows start directly below the toolbar band. */
    padding: var(--view-header-band-min-height) 10px 10px;
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    height: 100vh;
    overflow-y: auto;
    overflow-x: hidden;
    background: transparent;
    transition: width 0.42s cubic-bezier(0.22, 1, 0.36, 1);
    will-change: width;
  }
  .sidebar.collapsed {
    padding: 0;
    overflow: visible;
  }
  .sidebar.resizing {
    transition: none;
  }
  .sidebar-resize-handle {
    position: absolute;
    top: 0;
    right: 0;
    width: 6px;
    height: 100%;
    padding: 0;
    margin: 0;
    border: none;
    border-radius: 0;
    cursor: col-resize;
    background: transparent;
    z-index: 2;
    -webkit-app-region: no-drag;
    outline: none;
  }
  .sidebar.collapsed .sidebar-resize-handle {
    display: none;
  }
  .sidebar.collapsed .nav-section,
  .sidebar.collapsed .nav-bottom {
    display: none;
  }
  
  .nav-section { margin-bottom: 24px; }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 32px;
    padding: 0 9px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--color-text-main);
    font-size: 13px;
    text-align: left;
    cursor: pointer;
    -webkit-app-region: no-drag;
  }
  .nav-item :global(svg) { color: var(--sidebar-icon); }
  .nav-item:hover { background: var(--sidebar-item-hover); }
  .nav-item.active { background: var(--accent); color: var(--accent-contrast); font-weight: 600; }
  .nav-item.active :global(svg) { color: inherit; }
  /* Like native lists, an unfocused window drops the accent from selection and icons. */
  :global(.window-inactive) .nav-item :global(svg) { color: var(--color-text-muted); }
  :global(.window-inactive) .nav-item.active { background: var(--sidebar-item-inactive); color: var(--color-text-main); }
  .nav-label { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nav-update-tag { margin-left: auto; max-width: 56px; padding: 1px 6px; border-radius: 999px; background: color-mix(in srgb, var(--color-warning) 12%, transparent); color: var(--color-warning); font-size: 11px; line-height: 1.5; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .nav-item.active .nav-update-tag { background: rgba(255, 255, 255, 0.22); color: inherit; }
  .nav-bottom { margin-top: auto; padding-top: 14px; }

  @media (prefers-reduced-motion: reduce) {
    .sidebar {
      transition: none;
    }
  }
</style>
