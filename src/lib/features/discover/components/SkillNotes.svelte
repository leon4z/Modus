<script>
  // Purpose: Facts about a skill's files that matter before it is added.
  import { AlertTriangle, CheckCircle2 } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { existingCopies } from "../domain/discover.js";

  /** @type {{ detail: any, updated?: boolean, placeName: (id: string) => string, onView: () => void, onCompare: (path: string) => void }} */
  let { detail, updated = false, placeName, onView, onCompare } = $props();

  let scripts = $derived(detail.files.filter((/** @type {any} */ row) => row.script));
  let copies = $derived(existingCopies(detail.places));
</script>

{#if updated || scripts.length || detail.runs_commands || detail.skipped.length || copies.length}
  <h4>{$t("discover.notes")}</h4>
  <div class="item-list notes">
    {#if updated}
      <div class="note">
        <AlertTriangle size={14} strokeWidth={1.8} />
        <span class="body"><span>{$t("discover.note.updated")}</span><span class="muted">{$t("discover.note.updated_hint")}</span></span>
        <button type="button" class="file-viewer-btn" onclick={onView}>{$t("skills.ui.view")}</button>
      </div>
    {/if}
    {#if detail.runs_commands}
      <div class="note"><AlertTriangle size={14} strokeWidth={1.8} /><span class="body"><span>{$t("discover.note.commands")}</span><span class="muted">{$t("discover.note.commands_hint")}</span></span></div>
    {/if}
    {#if scripts.length}
      <div class="note">
        <AlertTriangle size={14} strokeWidth={1.8} />
        <span class="body"><span>{$t("discover.note.scripts", { count: scripts.length })}</span><span class="muted">{$t("discover.note.scripts_hint")}</span></span>
        <button type="button" class="file-viewer-btn" onclick={onView}>{$t("skills.ui.view")}</button>
      </div>
    {/if}
    {#if detail.skipped.length}
      <div class="note"><AlertTriangle size={14} strokeWidth={1.8} /><span class="body"><span>{$t("discover.note.skipped", { count: detail.skipped.length })}</span><span class="muted">{detail.skipped.join(" · ")}</span></span></div>
    {/if}
    {#each copies as copy (copy.path)}
      <div class="note">
        {#if copy.copy === "same"}<CheckCircle2 size={14} strokeWidth={1.8} class="same" />{:else}<AlertTriangle size={14} strokeWidth={1.8} />{/if}
        <span class="body">
          <span>{$t(copy.copy === "same" ? "discover.note.same" : "discover.note.different", { place: placeName(copy.place) })}</span>
          <span class="muted">{[formatPath(copy.path), copy.copy !== "same" && $t("discover.note.different_hint")].filter(Boolean).join(" · ")}</span>
        </span>
        {#if copy.copy !== "same"}<button type="button" class="file-viewer-btn" onclick={() => onCompare(copy.path)}>{$t("discover.compare")}</button>{/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .notes { margin-bottom: 18px; }
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  .note { display: flex; align-items: center; gap: 10px; min-height: 48px; padding: 6px 14px; font-size: 13px; }
  .note :global(svg) { flex: none; color: var(--color-warning); }
  .note :global(svg.same) { color: var(--color-success); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
</style>
