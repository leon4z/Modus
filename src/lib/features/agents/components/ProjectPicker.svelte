<script>
  // Purpose: Choose an optional project. Folders stay untouched until the user picks one.
  import { Check, ChevronsUpDown, Folder, FolderOpen, Search, X } from "lucide-svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { folderName, groupProjects } from "../domain/agentContext.js";

  /** @type {{ projects: string[], recent: string[], value: string | null, onSelect: (path: string | null) => void }} */
  let { projects, recent, value, onSelect } = $props();
  let open = $state(false);
  let query = $state("");
  /** @type {HTMLButtonElement | undefined} */
  let trigger = $state();
  // The chosen folder is always listed, even before it has been saved as recent.
  let listed = $derived(value && !projects.includes(value) && !recent.includes(value) ? [value, ...recent] : recent);
  let groups = $derived(groupProjects(projects, listed, query));

  function toggle() {
    query = "";
    open = !open;
  }

  /** @param {HTMLInputElement} input */
  function focusOnOpen(input) {
    input.focus();
  }

  /** @param {SubmitEvent} event */
  function chooseFirst(event) {
    event.preventDefault();
    const first = query.trim() && groups[0]?.options[0];
    if (first) choose(first.path);
  }

  /** @param {import("../domain/agentContext.js").ProjectOption} option */
  function place(option) {
    return [option.named && $t(`agents.project.place.${option.named}`), option.hint].filter(Boolean).join("/");
  }

  /** @param {string | null} path */
  function choose(path) {
    open = false;
    if (path !== value) onSelect(path);
  }

  async function chooseFolder() {
    open = false;
    const { open: pick } = await import("@tauri-apps/plugin-dialog");
    const selected = await pick({ directory: true, multiple: false, title: $t("agents.project.pick") });
    if (typeof selected === "string") choose(selected);
  }
</script>

<svelte:window onkeydown={(event) => {
  if (!open || event.key !== "Escape") return;
  open = false;
  trigger?.focus();
}} />

{#snippet choice(/** @type {string | null} */ path, /** @type {string} */ label, /** @type {string} */ hint)}
  <button type="button" role="menuitemradio" aria-checked={path === value} class="option" title={path ? formatPath(path) : undefined} onclick={() => choose(path)}>
    <span class="icon" aria-hidden="true">{#if path}<Folder size={14} strokeWidth={1.8} />{/if}</span>
    <span class="option-name">{label}</span>
    <span class="option-place">{hint}</span>
    {#if path === value}<Check size={14} strokeWidth={2.2} aria-hidden="true" />{/if}
  </button>
{/snippet}

<div class="project-picker">
  {#if value}
    <button type="button" class="file-viewer-icon-btn" aria-label={$t("agents.project.clear")} onclick={() => choose(null)}>
      <X size={14} strokeWidth={1.8} />
    </button>
  {/if}
  <div class="anchor">
    <Tooltip label={value && !open ? formatPath(value) : ""} placement="bottom-end">
      <button
        type="button"
        class="trigger"
        bind:this={trigger}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={value ? $t("agents.project.label", { name: folderName(value) }) : $t("agents.project.choose")}
        onclick={toggle}
      >
        <Folder size={14} strokeWidth={1.8} />
        <span class="trigger-name">{value ? folderName(value) : $t("agents.project.choose")}</span>
        <ChevronsUpDown size={12} strokeWidth={1.8} />
      </button>
    </Tooltip>
    {#if open}
      <button type="button" class="dismiss" tabindex="-1" aria-label={$t("agents.project.close")} onclick={() => (open = false)}></button>
      <div class="popover">
        <form class="search" onsubmit={chooseFirst}>
          <Search size={14} strokeWidth={1.8} aria-hidden="true" />
          <input
            type="text" bind:value={query} use:focusOnOpen placeholder={$t("agents.project.search")}
            aria-label={$t("agents.project.search")} autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"
          />
        </form>
        <div class="menu" role="menu" aria-label={$t("agents.project.menu")}>
          {#if !query.trim()}{@render choice(null, $t("agents.project.none"), "")}{/if}
          {#each groups as group (group.key)}
            {@const title = ["recent", "other"].includes(group.key) ? $t(`agents.project.group.${group.key}`) : group.key}
            <div role="group" aria-label={title}>
              <div class="group-name" aria-hidden="true">{title}</div>
              {#each group.options as option (option.path)}{@render choice(option.path, option.name, place(option))}{/each}
            </div>
          {:else}
            {#if query.trim()}<p class="empty">{$t("agents.project.no_match")}</p>{/if}
          {/each}
        </div>
        <div class="pick">
          <button type="button" class="option" onclick={chooseFolder}>
            <span class="icon" aria-hidden="true"><FolderOpen size={14} strokeWidth={1.8} /></span>{$t("agents.project.pick")}
          </button>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .project-picker { display: flex; align-items: center; gap: 4px; flex: none; font-size: 13px; }
  .anchor { position: relative; min-width: 0; }
  .trigger {
    display: inline-flex; align-items: center; gap: 7px; height: 32px; max-width: 220px;
    padding: 0 10px; border: 0; border-radius: 8px; background: var(--bg-subtle);
    color: var(--color-text-main); font: inherit; cursor: pointer;
  }
  .trigger :global(svg) { flex: none; color: var(--color-text-muted); }
  .trigger:hover, .trigger[aria-expanded="true"] { background: var(--bg-hover); }
  .trigger-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dismiss { position: fixed; inset: 0; z-index: 20; border: 0; background: transparent; }
  .popover {
    position: absolute; right: 0; top: calc(100% + 6px); z-index: 21; width: 320px; padding: 6px; box-sizing: border-box;
    border-radius: 12px; background: var(--bg-menu); box-shadow: var(--shadow-popover);
  }
  .search { display: flex; align-items: center; gap: 8px; height: 30px; padding: 0 10px; border-radius: 8px; background: var(--bg-subtle); color: var(--color-text-muted); }
  .search:focus-within { box-shadow: var(--focus-ring); }
  .search input { flex: 1; min-width: 0; padding: 0; border: 0; outline: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 12px; }
  .menu { max-height: 340px; margin-top: 4px; overflow-y: auto; }
  .option {
    display: flex; align-items: center; gap: 8px; width: 100%; min-height: 30px; padding: 0 8px; border: 0;
    border-radius: 8px; background: transparent; color: var(--color-text-main); font: inherit; font-size: 12px;
    text-align: left; cursor: pointer;
  }
  .option:hover, .option[aria-checked="true"] { background: var(--bg-hover); }
  .option > :global(svg) { flex: none; }
  .group-name { padding: 8px 8px 4px; color: var(--color-text-muted); font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .icon { display: inline-flex; width: 14px; flex: none; color: var(--color-text-muted); }
  .option-name { flex: 0 1 auto; min-width: 60px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .option-place { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--color-text-muted); font-size: 11px; text-align: right; }
  .empty { margin: 0; padding: 16px 8px; color: var(--color-text-muted); font-size: 12px; text-align: center; }
  .pick { margin-top: 4px; padding-top: 4px; border-top: 1px solid var(--border-color); }
</style>
