<script>
  // Purpose: Read one file, formatted and translated on request. It never changes the file.
  import { ArrowLeft, Languages } from "lucide-svelte";
  import { untrack } from "svelte";
  import ContentEditor from "$lib/shared/components/ContentEditor.svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import SourceReadModeToggle from "$lib/shared/components/SourceReadModeToggle.svelte";
  import { refreshTranslationProviderState, translationErrorKey, translationProviderState } from "$lib/features/settings/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatFrontmatterForMarkdown } from "$lib/shared/utils/utils.js";
  import { translateMarkdown } from "../api/skills.js";
  import { translationTargetFor } from "../domain/translationTarget.js";

  /** @type {{ file: string, label?: string, read: (file: string) => Promise<string>, explain: (cause: unknown) => string, images?: boolean, search?: { query: string, index: number, version: number }, onRead?: () => void }} */
  let { file, label = "", read, explain, images = true, search = undefined, onRead } = $props();

  let content = $state("");
  let error = $state("");
  let loading = $state(true);
  let preview = $state(true);
  let translation = $state("");
  let translating = $state(false);
  let translationError = $state("");
  let reading = 0;

  let isMarkdown = $derived(/\.(md|mdc|mdx|markdown)$/i.test(file));
  let canTranslate = $derived($translationProviderState.enabled === true && isMarkdown && Boolean(content) && !translation);

  $effect(() => {
    void refreshTranslationProviderState().catch(() => {});
  });

  $effect(() => {
    const path = file;
    untrack(() => void show(path));
  });

  /** @param {string} path */
  async function show(path) {
    const current = ++reading;
    content = "";
    error = "";
    loading = true;
    clearTranslation();
    try {
      const text = await read(path);
      if (current !== reading) return;
      content = text;
      onRead?.();
    } catch (cause) {
      if (current === reading) error = explain(cause);
    } finally {
      if (current === reading) loading = false;
    }
  }

  function clearTranslation() {
    translation = "";
    translationError = "";
    translating = false;
  }

  async function translate() {
    const current = reading;
    const { mode, online } = $translationProviderState;
    translating = true;
    translationError = "";
    try {
      const result = await translateMarkdown(content, translationTargetFor(content), mode, mode === "free-online" ? online : undefined);
      if (current !== reading) return;
      translation = String(result?.content || "");
      preview = true;
    } catch (cause) {
      if (current === reading) translationError = $t(translationErrorKey(cause) || "skills.viewer.translation_failed", { err: cause });
    } finally {
      if (current === reading) translating = false;
    }
  }
</script>

<div class="document">
  <div class="document-bar">
    <span class="path" title={label || file}>{label || file}</span>
    {#if isMarkdown && content}
      <SourceReadModeToggle bind:preview sourceLabel={$t("skills.viewer.mode_src")} readLabel={$t("skills.viewer.mode_read")} />
    {/if}
    {#if translation}
      <button type="button" class="file-viewer-btn" onclick={clearTranslation}>
        <ArrowLeft size={14} strokeWidth={1.8} />{$t("skills.viewer.translation_back")}
      </button>
    {:else if canTranslate}
      <button type="button" class="file-viewer-btn" class:busy={translating} aria-busy={translating} disabled={translating} onclick={translate}>
        <Languages size={14} strokeWidth={1.8} />{$t(translating ? "skills.viewer.translating" : "skills.viewer.translation_action")}
      </button>
    {/if}
  </div>
  {#if translationError}<p class="problem" role="alert">{translationError}</p>{/if}
  {#if error}
    <PrimaryState message={error} />
  {:else if !loading}
    <ContentEditor
      value={translation || content} originalValue={translation || content} bind:preview markdown={isMarkdown} {images} filename={file}
      fill={true} minHeight="0" framed={false} showModeToggle={false} showActions={false} showFooter={false}
      externalSearchQuery={search?.query} externalSearchMatchIndex={search?.index} externalSearchVersion={search?.version}
      formatPreviewContent={formatFrontmatterForMarkdown}
    />
  {/if}
</div>

<style>
  .document { display: flex; flex: 1; flex-direction: column; min-width: 0; min-height: 0; }
  .document-bar { display: flex; align-items: center; gap: 8px; height: 48px; flex: none; padding: 0 16px 0 20px; }
  .path { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: var(--color-text-muted); }
  .problem { margin: 0; padding: 0 20px 8px; font-size: 12px; color: var(--color-danger); }
  .busy :global(svg) { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.35; } }
  @media (prefers-reduced-motion: reduce) { .busy :global(svg) { animation: none; } }
</style>
