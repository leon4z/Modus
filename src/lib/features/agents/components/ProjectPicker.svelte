<script>
  // Purpose: Choose an optional project. Folders stay untouched until the user picks one.
  import { Check, ChevronsUpDown, X } from "lucide-svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { folderName } from "../domain/agentContext.js";

  /** @type {{ groups: { key: string, paths: string[] }[], agent: string, value: string | null, onSelect: (path: string | null) => void }} */
  let { groups, agent, value, onSelect } = $props();
  let open = $state(false);
  /** @type {HTMLButtonElement | undefined} */
  let trigger = $state();
  let listed = $derived(!value || groups.some((group) => group.paths.includes(value)));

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

{#snippet option(/** @type {string | null} */ path, /** @type {string} */ label)}
  <button type="button" role="menuitemradio" aria-checked={path === value} class="option" onclick={() => choose(path)}>
    <span class="check" aria-hidden="true">{#if path === value}<Check size={14} strokeWidth={2.2} />{/if}</span>
    <span class="option-name">{label}</span>
    {#if path}<span class="option-path">{formatPath(path)}</span>{/if}
  </button>
{/snippet}

<div class="project-picker">
  <span class="joiner">{$t("agents.project.in")}</span>
  <div class="anchor">
    <Tooltip label={value && !open ? formatPath(value) : ""} placement="bottom">
      <button
        type="button"
        class="trigger"
        bind:this={trigger}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={$t("agents.project.label", { name: value ? folderName(value) : $t("agents.project.none") })}
        onclick={() => (open = !open)}
      >
        <span class="trigger-name">{value ? folderName(value) : $t("agents.project.none")}</span>
        <ChevronsUpDown size={12} strokeWidth={1.8} />
      </button>
    </Tooltip>
    {#if open}
      <button type="button" class="dismiss" tabindex="-1" aria-label={$t("agents.project.close")} onclick={() => (open = false)}></button>
      <div class="menu" role="menu">
        {@render option(null, $t("agents.project.none"))}
        {#if value && !listed}{@render option(value, folderName(value))}{/if}
        {#each groups as group (group.key)}
          <div role="group" aria-label={$t(`agents.project.group.${group.key}`, { agent })}>
            <div class="group-name" aria-hidden="true">{$t(`agents.project.group.${group.key}`, { agent })}</div>
            {#each group.paths as path (path)}
              {@render option(path, folderName(path))}
            {/each}
          </div>
        {/each}
        <div class="divider" role="separator"></div>
        <button type="button" role="menuitem" class="option pick" onclick={chooseFolder}>
          <span class="check"></span>{$t("agents.project.pick")}
        </button>
      </div>
    {/if}
  </div>
  {#if value}
    <button type="button" class="file-viewer-icon-btn" aria-label={$t("agents.project.clear")} onclick={() => choose(null)}>
      <X size={14} strokeWidth={1.8} />
    </button>
  {/if}
</div>

<style>
  .project-picker { display: flex; align-items: center; gap: 8px; min-width: 0; font-size: 13px; }
  .joiner { color: var(--color-text-muted); }
  .anchor { position: relative; min-width: 0; }
  .trigger {
    display: inline-flex; align-items: center; gap: 6px; height: var(--control-height); max-width: 280px;
    padding: 0 10px 0 12px; border: 0; border-radius: 8px; background: var(--bg-subtle);
    color: var(--color-text-main); font: inherit; cursor: pointer;
  }
  .trigger:hover, .trigger[aria-expanded="true"] { background: var(--bg-hover); }
  .trigger-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dismiss { position: fixed; inset: 0; z-index: 20; border: 0; background: transparent; }
  .menu {
    position: absolute; left: 0; top: calc(100% + 6px); z-index: 21; width: 380px; max-height: 320px; overflow-y: auto;
    padding: 4px; border-radius: 12px; background: var(--bg-menu); box-shadow: var(--shadow-popover);
  }
  .option {
    display: flex; align-items: center; gap: 6px; width: 100%; min-height: 30px; padding: 0 8px; border: 0;
    border-radius: 8px; background: transparent; color: var(--color-text-main); font: inherit; font-size: 12px;
    text-align: left; cursor: pointer;
  }
  .option:hover { background: var(--bg-hover); }
  .group-name { padding: 8px 8px 4px 28px; color: var(--color-text-muted); font-size: 11px; }
  .divider { height: 1px; margin: 4px 8px; background: var(--border-color); }
  .check { display: inline-flex; width: 14px; flex: none; }
  .option-name { flex: none; max-width: 170px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .option-path { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--color-text-muted); text-align: right; }
</style>
