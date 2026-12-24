<script>
  // Purpose: Show everything in a skill before it is added, then add it to the chosen places.
  import { AlertTriangle, ArrowLeft, CheckCircle2, ExternalLink, Languages } from "lucide-svelte";
  import { untrack } from "svelte";
  import ContentEditor from "$lib/shared/components/ContentEditor.svelte";
  import FileWorkspaceNavigation from "$lib/shared/components/FileWorkspaceNavigation.svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import SourceReadModeToggle from "$lib/shared/components/SourceReadModeToggle.svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { refreshTranslationProviderState, translationErrorKey, translationProviderState } from "$lib/features/settings/index.js";
  import { invalidateSkillInventory, listSkillFiles, readSkillFile, requestedSkill, SkillCompare, translateMarkdown, translationTargetFor } from "$lib/features/skills/index.js";
  import { activeView, tools } from "$lib/features/tools/index.js";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import { formatFrontmatterForMarkdown, formatPath } from "$lib/shared/utils/utils.js";
  import { addSkill, inspectSkill, readRemoteFile } from "../api/discover.js";
  import { errorKey, existingCopies, fileRows, formatInstalls, githubUrl } from "../domain/discover.js";

  // Stands for the skill being viewed in the comparison, where every source needs a path.
  const REMOTE = "remote:";

  /** @type {{ repository: any, skill: any, onBack: () => void, onOpenUrl: (url: string) => void, onAdded: (id: number, skill: any) => void, onReopen: () => void }} */
  let { repository, skill, onBack, onOpenUrl, onAdded, onReopen } = $props();

  /** @type {any} */
  let detail = $state(null);
  let error = $state("");
  let closed = $state(false);
  let file = $state("SKILL.md");
  let folded = $state(/** @type {Record<string, boolean>} */ ({}));
  let content = $state("");
  let contentError = $state("");
  let preview = $state(true);
  let translation = $state("");
  let translating = $state(false);
  let translationError = $state("");
  let shared = $state(true);
  let picked = $state(/** @type {string[]} */ ([]));
  let adding = $state(false);
  let outcome = $state(/** @type {any[]} */ ([]));
  let comparing = $state("");
  let reading = 0;

  let isMarkdown = $derived(/\.(md|mdx|markdown)$/i.test(file));
  let canTranslate = $derived($translationProviderState.enabled === true && isMarkdown && Boolean(content) && !translation);
  let sharedPlace = $derived(detail?.places.find((/** @type {any} */ place) => place.id === "generic"));
  let agentPlaces = $derived((detail?.places || []).filter((/** @type {any} */ place) => place.id !== "generic"));
  let copies = $derived(existingCopies(detail?.places || []));
  let scripts = $derived((detail?.files || []).filter((/** @type {any} */ row) => row.script));
  let targets = $derived((shared ? [sharedPlace] : agentPlaces.filter((/** @type {any} */ place) => picked.includes(place.root)))
    .filter((/** @type {any} */ place) => place && !place.existing.length));
  let added = $derived(outcome.filter((row) => row.path));
  let failed = $derived(outcome.filter((row) => row.error));
  let agentNames = $derived(new Set(agentPlaces.map((/** @type {any} */ place) => place.id)));
  let nonReaders = $derived([...agentNames].filter((id) => !detail.shared_readers.includes(id)).map(name));

  /** @param {string} id */
  function name(id) {
    return id === "generic" ? $t("discover.shared") : $tools.find((/** @type {any} */ tool) => tool.id === id)?.name || id;
  }

  /** @param {any} place */
  function placeLabel(place) {
    const several = agentPlaces.filter((/** @type {any} */ other) => other.id === place.id).length > 1;
    return several ? `${name(place.id)} · ${formatPath(place.root)}` : name(place.id);
  }

  /** @param {any} place */
  function placeState(place) {
    if (!place?.existing.length) return "";
    return $t(place.existing.some((/** @type {any} */ copy) => copy.copy === "same") ? "discover.copy.same" : "discover.copy.different");
  }

  /** @param {unknown} cause */
  function message(cause) {
    return $t(errorKey(cause), { err: String(cause) });
  }

  async function inspect() {
    try {
      const next = await inspectSkill(repository.id, skill.folder);
      detail = next;
      return next;
    } catch (cause) {
      closed = String(cause) === "closed";
      error = message(cause);
    }
  }

  /** @param {string} path */
  async function show(path) {
    const current = ++reading;
    file = path;
    content = "";
    contentError = "";
    clearTranslation();
    try {
      const text = await readRemoteFile(repository.id, skill.folder, path);
      if (current === reading) content = text;
    } catch (cause) {
      if (current === reading) contentError = message(cause);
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

  async function add() {
    if (adding || !targets.length) return;
    adding = true;
    error = "";
    const { id } = repository;
    const { folder, name } = skill;
    try {
      outcome = await addSkill(id, folder, targets.map((/** @type {any} */ place) => ({ id: place.id, root: place.root })));
      if (outcome.some((row) => row.path)) {
        invalidateSkillInventory();
        onAdded(id, { folder, name });
      }
      await inspect();
      picked = [];
    } catch (cause) {
      closed = String(cause) === "closed";
      error = message(cause);
    } finally {
      adding = false;
    }
  }

  function openInSkills() {
    const path = added[0].path;
    requestedSkill.set({ path, name: path.split("/").pop(), tab: "install", action: "" });
    activeView.set("skills");
  }

  $effect(() => {
    void refreshTranslationProviderState().catch(() => {});
    untrack(() => {
      void show("SKILL.md");
      void inspect().then((next) => {
        const free = next?.places.some((/** @type {any} */ place) => place.id === "generic" && !place.existing.length);
        if (next && !free && next.places.some((/** @type {any} */ place) => !place.existing.length)) shared = false;
      });
    });
  });
</script>

<div class="bar">
  <button type="button" class="file-viewer-icon-btn" aria-label={$t("discover.back")} onclick={onBack}>
    <ArrowLeft size={16} strokeWidth={1.8} />
  </button>
  <h3>{skill.name}</h3>
  <span class="muted from">
    {repository.repo}{#if repository.installs} · {$t("discover.installs", { count: formatInstalls(repository.installs, $locale) })}{/if}
  </span>
  <span class="actions">
    <button type="button" class="file-viewer-btn" onclick={() => onOpenUrl(githubUrl(repository.repo, repository.branch, skill.folder))}>
      <ExternalLink size={14} strokeWidth={1.8} />{$t("discover.open_github")}
    </button>
    <button type="button" class="btn btn-primary" disabled={adding || !targets.length} onclick={add}>
      {adding ? $t("discover.adding") : $t("discover.add")}
    </button>
  </span>
</div>

{#if error}
  <div class="notice" role="alert">
    <AlertTriangle size={14} strokeWidth={1.8} /><span>{error}</span>
    {#if closed}<button type="button" class="file-viewer-btn" onclick={onReopen}>{$t("discover.reopen")}</button>{/if}
  </div>
{/if}
{#if added.length}
  <div class="notice done" role="status">
    <CheckCircle2 size={14} strokeWidth={1.8} />
    <span>{$t("discover.added", { places: added.map((row) => name(row.id)).join($t("discover.separator")) })}</span>
    <button type="button" class="file-viewer-btn" onclick={openInSkills}>{$t("discover.view_in_skills")}</button>
  </div>
{/if}
{#each failed as row (row.id)}
  <div class="notice" role="alert">
    <AlertTriangle size={14} strokeWidth={1.8} /><span>{name(row.id)}{$t("discover.colon")}{message(row.error)}</span>
  </div>
{/each}

{#if detail}
  <div class="viewer">
    <div class="files">
      <FileWorkspaceNavigation
        title={$t("discover.files", { count: detail.files.length })}
        items={fileRows(detail.files, file, folded)}
        onToggle={(/** @type {any} */ item) => (folded[item.path] = item.expanded)}
        onSelect={(/** @type {any} */ item) => show(item.path)}
      />
    </div>
    <div class="document">
      <div class="document-bar">
        <span class="muted path" title={file}>{file}</span>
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
      {#if contentError}
        <PrimaryState message={contentError} />
      {:else}
        <ContentEditor
          value={translation || content} originalValue={translation || content} bind:preview markdown={isMarkdown} images={false} filename={file}
          fill={true} minHeight="0" framed={false} showModeToggle={false} showActions={false} showFooter={false}
          formatPreviewContent={formatFrontmatterForMarkdown}
        />
      {/if}
    </div>
  </div>

  <h4>{$t("discover.add_to")}</h4>
  <div class="item-list" role="radiogroup" aria-label={$t("discover.add_to")}>
    {#if sharedPlace}
      <label class="option">
        <input type="radio" name="place" checked={shared} onchange={() => (shared = true)} />
        <span class="body">
          <span>{$t("discover.shared")}</span>
          <span class="muted">{$t("discover.shared_hint")}{#if nonReaders.length}{$t("discover.shared_others", { names: nonReaders.join($t("discover.separator")) })}{/if}</span>
        </span>
        {#if placeState(sharedPlace)}<span class="tag">{placeState(sharedPlace)}</span>{/if}
      </label>
    {/if}
    {#if agentPlaces.length}
      <label class="option">
        <input type="radio" name="place" checked={!shared} onchange={() => (shared = false)} />
        <span class="body"><span>{$t("discover.agents")}</span><span class="muted">{$t("discover.agents_hint")}</span></span>
      </label>
      {#if !shared}
        {#each agentPlaces as place (`${place.id}:${place.root}`)}
          <label class="option nested" class:taken={place.existing.length}>
            <input type="checkbox" class="check-field" value={place.root} bind:group={picked} disabled={place.existing.length > 0} />
            <ToolIcon toolId={place.id} size={16} />
            <span class="body">{placeLabel(place)}</span>
            {#if placeState(place)}<span class="tag">{placeState(place)}</span>{/if}
          </label>
        {/each}
      {/if}
    {/if}
  </div>

  {#if scripts.length || detail.runs_commands || detail.skipped.length || copies.length}
    <h4>{$t("discover.notes")}</h4>
    <div class="item-list">
      {#if detail.runs_commands}
        <div class="note"><AlertTriangle size={14} strokeWidth={1.8} /><span class="body"><span>{$t("discover.note.commands")}</span><span class="muted">{$t("discover.note.commands_hint")}</span></span></div>
      {/if}
      {#if scripts.length}
        <div class="note">
          <AlertTriangle size={14} strokeWidth={1.8} />
          <span class="body"><span>{$t("discover.note.scripts", { count: scripts.length })}</span><span class="muted">{$t("discover.note.scripts_hint")}</span></span>
          <button type="button" class="file-viewer-btn" onclick={() => show(scripts[0].path)}>{$t("skills.ui.view")}</button>
        </div>
      {/if}
      {#if detail.skipped.length}
        <div class="note"><AlertTriangle size={14} strokeWidth={1.8} /><span class="body"><span>{$t("discover.note.skipped", { count: detail.skipped.length })}</span><span class="muted">{detail.skipped.join(" · ")}</span></span></div>
      {/if}
      {#each copies as copy (copy.path)}
        <div class="note">
          {#if copy.copy === "same"}<CheckCircle2 size={14} strokeWidth={1.8} class="same" />{:else}<AlertTriangle size={14} strokeWidth={1.8} />{/if}
          <span class="body">
            <span>{$t(copy.copy === "same" ? "discover.note.same" : "discover.note.different", { place: name(copy.place) })}</span>
            <span class="muted">{[formatPath(copy.path), copy.copy !== "same" && $t("discover.note.different_hint")].filter(Boolean).join(" · ")}</span>
          </span>
          {#if copy.copy !== "same"}<button type="button" class="file-viewer-btn" onclick={() => (comparing = copy.path)}>{$t("discover.compare")}</button>{/if}
        </div>
      {/each}
    </div>
  {/if}
{:else if !error}
  <PrimaryState message={$t("common.loading")} />
{/if}

{#if comparing}
  <SkillCompare
    sources={[
      { key: comparing, path: comparing, place: formatPath(comparing), label: $t("discover.on_this_mac") },
      { key: REMOTE, path: REMOTE, place: repository.repo, label: "GitHub" },
    ]}
    initial={comparing}
    onClose={() => (comparing = "")}
    list={async (path) => path === REMOTE
      ? detail.files.map((/** @type {any} */ row) => ({ relative_path: row.path, is_dir: false }))
      : listSkillFiles(path)}
    read={(path, target) => path === REMOTE ? readRemoteFile(repository.id, skill.folder, target) : readSkillFile(path, target)}
  />
{/if}

<style>
  .bar { display: flex; align-items: center; gap: 8px; margin-bottom: 14px; }
  h3 { margin: 0; font-size: 15px; font-weight: 600; white-space: nowrap; }
  h4 { margin: 20px 2px 8px; font-size: 13px; font-weight: 600; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .from { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .actions { display: flex; align-items: center; gap: 8px; margin-left: auto; flex: none; }
  .notice { display: flex; align-items: center; gap: 8px; margin-bottom: 12px; padding: 8px 12px; border-radius: 10px; background: var(--bg-group); font-size: 12px; }
  .notice span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .notice :global(svg), .note :global(svg) { flex: none; color: var(--color-warning); }
  .notice.done > :global(svg), .note :global(svg.same) { color: var(--color-success); }
  .viewer { display: grid; grid-template-columns: 210px minmax(0, 1fr); height: 400px; border-radius: 12px; overflow: hidden; background: var(--bg-group); --file-viewer-header-height: 44px; }
  .files { display: flex; min-height: 0; border-right: 1px solid var(--border-color); }
  .document { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .document-bar { display: flex; align-items: center; gap: 8px; height: 44px; flex: none; padding: 0 12px 0 16px; }
  .path { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .problem { margin: 0; padding: 0 16px 8px; font-size: 12px; color: var(--color-danger); }
  .option, .note { display: flex; align-items: center; gap: 10px; min-height: 48px; padding: 6px 14px; font-size: 13px; }
  .option { cursor: pointer; }
  .option:hover { background: var(--bg-hover); }
  .option.nested { min-height: 36px; padding-left: 38px; }
  .option.taken { cursor: default; }
  .option.taken .body { color: var(--color-text-muted); }
  .option input[type="radio"] { flex: none; margin: 0; accent-color: var(--accent); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  .busy :global(svg) { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.35; } }
  @media (prefers-reduced-motion: reduce) { .busy :global(svg) { animation: none; } }
  @media (max-width: 720px) { .viewer { grid-template-columns: 150px minmax(0, 1fr); } }
</style>
