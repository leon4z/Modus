<script>
  // Purpose: Read the files of something that is not on this Mac yet, with a list when there are several.
  import FileWorkspaceNavigation from "$lib/shared/components/FileWorkspaceNavigation.svelte";
  import { DocumentView } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { fileRows } from "$lib/shared/utils/fileRows.js";

  /**
   * Another `version` reads the file again.
   * @type {{ files: { path: string }[], file: string, version?: number, read: (file: string) => Promise<string>, explain: (cause: unknown) => string, onRead?: () => void }}
   */
  let { files, file = $bindable(), version = 0, read, explain, onRead } = $props();

  let folded = $state(/** @type {Record<string, boolean>} */ ({}));
</script>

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
  {#key version}
    <DocumentView {file} {read} {explain} images={false} {onRead} />
  {/key}
</div>

<style>
  .content { display: flex; flex: 1; min-height: 0; --file-viewer-header-height: 48px; }
  .files { display: flex; flex: none; width: 230px; min-height: 0; border-right: 1px solid var(--border-color); }
</style>
