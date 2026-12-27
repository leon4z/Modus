<script>
  // Purpose: Read every file of a skill before deciding about it, then go on to adding it.
  import { AlertTriangle, Blocks, ExternalLink } from "lucide-svelte";
  import { onMount } from "svelte";
  import DetailDialog from "$lib/shared/components/DetailDialog.svelte";
  import FileWorkspaceNavigation from "$lib/shared/components/FileWorkspaceNavigation.svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { DocumentView } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { fileRows } from "$lib/shared/utils/fileRows.js";
  import { inspectSkill, readRemoteFile } from "../api/discover.js";
  import { errorKey, githubUrl } from "../domain/discover.js";

  /**
   * `load` may answer twice: with the copy on this Mac, then with a newer one.
   * @type {{ row: any, load: (show: (opened: { repository: any, skill: any }) => Promise<boolean>) => Promise<void>, onClose: () => void, onAdd: () => void, onOpenUrl: (url: string) => void }}
   */
  let { row, load, onClose, onAdd, onOpenUrl } = $props();

  let opened = $state.raw(/** @type {{ repository: any, skill: any, detail: any } | null} */ (null));
  let error = $state("");
  let file = $state("SKILL.md");
  /** Answers for the version on its way to the screen. @type {(visible: boolean) => void} */
  let settle = () => {};
  let folded = $state(/** @type {Record<string, boolean>} */ ({}));

  let files = $derived(opened?.detail.files || []);
  let scripts = $derived(files.filter((/** @type {any} */ item) => item.script).length);
  let warnings = $derived([
    opened?.detail.runs_commands && $t("discover.note.commands"),
    scripts && $t("discover.note.scripts", { count: scripts }),
    opened?.detail.skipped.length && $t("discover.note.skipped", { count: opened.detail.skipped.length }),
  ].filter(Boolean));

  /** @param {unknown} cause */
  function explain(cause) {
    return $t(errorKey(cause), { err: String(cause) });
  }

  onMount(() => {
    let gone = false;
    let turn = 0;
    /** @param {{ repository: any, skill: any }} next */
    const show = async (next) => {
      const current = ++turn;
      try {
        const detail = await inspectSkill(next.repository.id, next.skill.folder);
        if (gone || current !== turn) return false;
        if (!detail.files.some((/** @type {any} */ item) => item.path === file)) file = "SKILL.md";
        opened = { ...next, detail };
        error = "";
        settle(false);
        return await new Promise((/** @type {(visible: boolean) => void} */ resolve) => { settle = resolve; });
      } catch (cause) {
        if (!gone && current === turn && !opened) error = explain(cause);
        return false;
      }
    };
    void load(show).catch((cause) => { if (!gone && !opened) error = explain(cause); });
    return () => {
      gone = true;
      settle(false);
    };
  });
</script>

<DetailDialog title={row.name} subtitle={row.repo} {onClose}>
  {#snippet icon()}<Blocks size={18} strokeWidth={1.8} />{/snippet}
  {#snippet actions()}
    <button
      type="button" class="file-viewer-btn"
      onclick={() => onOpenUrl(opened ? githubUrl(opened.repository.repo, opened.repository.branch, opened.skill.folder) : githubUrl(row.repo))}
    ><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.open_github")}</button>
    {#if opened}<button type="button" class="btn btn-primary add" onclick={onAdd}>{$t("discover.add")}</button>{/if}
  {/snippet}
  {#if error}
    <PrimaryState message={error} tone="error" />
  {:else if !opened}
    <div class="waiting"><PrimaryState message={$t("discover.preparing")} detail={row.description || ""} /></div>
  {:else}
    {@const { repository, skill } = opened}
    {#if warnings.length}
      <div class="warnings"><AlertTriangle size={14} strokeWidth={1.8} /><span>{warnings.join(" · ")}</span></div>
    {/if}
    <div class="content">
      {#if files.length > 1}
        <div class="files">
          <FileWorkspaceNavigation
            title={$t("discover.files", { count: files.length })}
            items={fileRows(files, file, folded)}
            onToggle={(/** @type {any} */ item) => (folded[item.path] = item.expanded)}
            onSelect={(/** @type {any} */ item) => (file = item.path)}
          />
        </div>
      {/if}
      {#key repository.id}
        <DocumentView {file} read={(path) => readRemoteFile(repository.id, skill.folder, path)} {explain} images={false} onRead={() => settle(true)} />
      {/key}
    </div>
  {/if}
</DetailDialog>

<style>
  .add { min-height: 28px; padding: 0 14px; font-size: 12px; }
  .warnings { display: flex; align-items: center; gap: 8px; flex: none; padding: 9px 20px; border-bottom: 1px solid var(--border-color); color: var(--color-warning); font-size: 12px; }
  .warnings :global(svg) { flex: none; }
  .content { display: flex; flex: 1; min-height: 0; --file-viewer-header-height: 48px; }
  .files { display: flex; flex: none; width: 230px; min-height: 0; border-right: 1px solid var(--border-color); }
  /* The copy on this Mac opens before this appears. */
  .waiting { animation: appear 0.2s 0.25s both; }
  @keyframes appear { from { opacity: 0; } }
</style>
