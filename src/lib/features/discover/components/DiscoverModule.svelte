<script>
  // Purpose: Find skills by name or address, and open the repository they come from.
  import { onDestroy } from "svelte";
  import { ArrowLeft, ChevronRight, ExternalLink, FolderGit2, Search, X } from "lucide-svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import SkillDetail from "./SkillDetail.svelte";
  import { cancelOpening, openRepository, searchSkills } from "../api/discover.js";
  import { errorKey, FEATURED, formatInstalls, githubUrl, isAddress } from "../domain/discover.js";

  const SEARCH_DELAY_MS = 500;

  let query = $state("");
  let filter = $state("");
  /** @type {{ query: string, rows: any[] } | null} */
  let results = $state(null);
  let searching = $state(false);
  let opening = $state("");
  let error = $state("");
  /** @type {any} */
  let repository = $state(null);
  /** @type {any} */
  let skill = $state(null);
  // A skill opened from the search results goes back there, not to its repository.
  let direct = $state(false);
  /** @type {HTMLInputElement | undefined} */
  let input = $state();
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let timer;
  // Starts at the time, so that numbers keep growing when the page is opened again.
  let request = Date.now();

  let address = $derived(isAddress(query));
  let shownSkills = $derived((repository?.skills || []).filter((/** @type {any} */ row) =>
    `${row.name} ${row.description}`.toLowerCase().includes(filter.trim().toLowerCase())));
  let repeated = $derived.by(() => {
    const seen = new Set();
    return new Set((repository?.skills || []).map((/** @type {any} */ row) => row.name)
      .filter((/** @type {string} */ name) => seen.has(name) || !seen.add(name)));
  });

  function cancel() {
    clearTimeout(timer);
    request += 1;
    if (opening) void cancelOpening(request).catch(() => {});
    searching = false;
    opening = "";
    error = "";
  }

  onDestroy(cancel);

  function onInput() {
    cancel();
    const text = query.trim();
    if (address || text.length < 2) {
      results = null;
      return;
    }
    timer = setTimeout(() => void search(text), SEARCH_DELAY_MS);
  }

  /** @param {string} text */
  async function search(text) {
    cancel();
    const current = request;
    searching = true;
    try {
      const rows = await searchSkills(text);
      if (current === request) results = { query: text, rows };
    } catch (cause) {
      if (current === request) fail(cause);
    } finally {
      if (current === request) searching = false;
    }
  }

  /** @param {unknown} cause */
  function fail(cause) {
    results = null;
    error = $t(errorKey(cause), { err: String(cause) });
  }

  /** @param {string} target @param {any} [match] The search result that was chosen. */
  async function open(target, match = null) {
    cancel();
    const current = request;
    opening = match ? match.name : target;
    try {
      const listing = await openRepository(target, current);
      if (current !== request) return;
      const picked = listing.skills.find((/** @type {any} */ row) => row.folder === listing.picked) || null;
      repository = { ...listing, installs: match?.installs };
      filter = "";
      direct = Boolean(picked);
      skill = picked;
    } catch (cause) {
      if (current === request) error = $t(errorKey(cause), { err: String(cause) });
    } finally {
      if (current === request) opening = "";
    }
  }

  /** @param {SubmitEvent} event */
  function submit(event) {
    event.preventDefault();
    const text = query.trim();
    if (address) void open(text);
    else if (text.length >= 2) void search(text);
  }

  /** @param {ClipboardEvent} event */
  function onPaste(event) {
    const text = event.clipboardData?.getData("text").trim() || "";
    if (!/^https?:/i.test(text) || query.trim()) return;
    event.preventDefault();
    query = text;
    void open(text);
  }

  function clear() {
    query = "";
    results = null;
    cancel();
    input?.focus();
  }

  function leaveSkill() {
    skill = null;
    if (direct) repository = null;
  }

  // Marks change right away. The repository is not downloaded again for that.
  /** @param {number} id @param {any} done The skill that was added. Another page may be open by now. */
  function markAdded(id, done) {
    if (repository?.id === id) {
      repository.skills = repository.skills.map((/** @type {any} */ row) => (row.folder === done.folder ? { ...row, copy: "same" } : row));
    }
    if (results) results.rows = results.rows.map((row) => (row.name === done.name ? { ...row, taken: true } : row));
  }

  /** @param {string} url */
  async function openInBrowser(url) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url).catch(() => {});
  }

  export function focusModuleSearch() {
    input?.focus();
  }
</script>

<div class="view-panel">
  <div class="view-fixed-header">
    <div class="view-header" data-tauri-drag-region>
      <h2 data-tauri-drag-region>{$t("sidebar.discover")}</h2>
    </div>
  </div>

  <div class="view-scroll-content">
    {#if skill}
      <SkillDetail
        {repository} {skill} onBack={leaveSkill} onOpenUrl={openInBrowser} onAdded={markAdded}
        onReopen={() => { const target = githubUrl(repository.repo, repository.branch, skill.folder); skill = null; repository = null; void open(target); }}
      />
    {:else if repository}
      <div class="bar">
        <button type="button" class="file-viewer-icon-btn" aria-label={$t("discover.back")} onclick={() => (repository = null)}>
          <ArrowLeft size={16} strokeWidth={1.8} />
        </button>
        <h3>{repository.repo}</h3>
        {#if repository.branch !== "HEAD"}<span class="muted">{repository.branch}</span>{/if}
        <button type="button" class="file-viewer-btn end" onclick={() => openInBrowser(githubUrl(repository.repo, repository.branch))}>
          <ExternalLink size={14} strokeWidth={1.8} />{$t("discover.open_github")}
        </button>
      </div>
      {#if repository.skills.length > 8}
        <div class="text-field-group filter">
          <Search size={14} strokeWidth={1.8} aria-hidden="true" />
          <input bind:value={filter} bind:this={input} placeholder={$t("discover.filter")} aria-label={$t("discover.filter")} autocomplete="off" spellcheck="false" />
        </div>
      {/if}
      {#if shownSkills.length}
        <div class="item-list">
          {#each shownSkills as row (row.folder)}
            <button type="button" class="row" onclick={() => { direct = false; skill = row; }}>
              <span class="body">
                <span class="name">{row.name}{#if repeated.has(row.name)}<span class="muted folder">{row.folder}</span>{/if}</span>
                {#if row.description}<span class="muted line">{row.description}</span>{/if}
              </span>
              {#if row.copy !== "none"}<span class="tag">{$t(`discover.copy.${row.copy}`)}</span>{/if}
              <ChevronRight size={14} strokeWidth={1.8} />
            </button>
          {/each}
        </div>
      {:else}
        <PrimaryState message={$t("discover.no_match")} />
      {/if}
    {:else}
      <form class="search" onsubmit={submit}>
        <div class="text-field-group">
          <Search size={14} strokeWidth={1.8} aria-hidden="true" />
          <input
            bind:value={query} bind:this={input} oninput={onInput} onpaste={onPaste}
            placeholder={$t("discover.placeholder")} aria-label={$t("discover.placeholder")} autocomplete="off" spellcheck="false"
          />
          {#if query}
            <button type="button" class="clear" aria-label={$t("discover.clear")} onclick={clear}><X size={14} strokeWidth={1.8} /></button>
          {/if}
        </div>
        {#if address}<button class="btn btn-primary" disabled={Boolean(opening)}>{$t("discover.open")}</button>{/if}
      </form>

      {#if opening}
        <div class="progress" role="status">
          <span>{$t("discover.downloading", { name: opening })}</span>
          <button type="button" class="file-viewer-btn" onclick={cancel}>{$t("discover.cancel")}</button>
        </div>
      {:else if error}
        <PrimaryState message={error} tone="error" />
      {:else if searching && !results}
        <PrimaryState message={$t("discover.searching")} />
      {:else if results}
        {#if results.rows.length}
          <h4>{$t("discover.results")} <span>{$t("discover.results_from", { query: results.query })}</span></h4>
          <div class="item-list" class:stale={searching}>
            {#each results.rows as row (`${row.repo}/${row.skill}`)}
              <button type="button" class="row" onclick={() => open(`https://skills.sh/${row.repo}/${encodeURIComponent(row.skill)}`, row)}>
                <span class="body"><span class="name">{row.name}</span><span class="muted line">{row.repo}</span></span>
                {#if row.taken}<span class="tag">{$t("discover.copy.taken")}</span>{/if}
                {#if row.installs}<span class="muted installs">{$t("discover.installs", { count: formatInstalls(row.installs, $locale) })}</span>{/if}
                <ChevronRight size={14} strokeWidth={1.8} />
              </button>
            {/each}
          </div>
        {:else}
          <PrimaryState message={$t("discover.no_results", { query: results.query })} detail={$t("discover.no_results_detail")} />
        {/if}
      {:else}
        <h4>{$t("discover.featured")}</h4>
        <div class="item-list">
          {#each FEATURED as repo (repo)}
            <button type="button" class="row" onclick={() => open(repo)}>
              <span class="mark"><FolderGit2 size={16} strokeWidth={1.8} /></span>
              <span class="body"><span class="name">{repo}</span><span class="muted line">{$t(`discover.repo.${repo}`)}</span></span>
              <ChevronRight size={14} strokeWidth={1.8} />
            </button>
          {/each}
        </div>
      {/if}
      <p class="footnote">{$t("discover.footnote")}</p>
    {/if}
  </div>
</div>

<style>
  .search { display: flex; gap: 8px; margin-bottom: 18px; }
  .search :global(svg), .filter :global(svg) { flex: none; color: var(--color-text-muted); }
  .clear { display: inline-flex; padding: 4px; border: 0; background: transparent; cursor: pointer; }
  .filter { margin-bottom: 12px; }
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h4 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .stale { opacity: 0.6; }
  .bar { display: flex; align-items: center; gap: 8px; margin-bottom: 14px; }
  h3 { margin: 0; font-size: 15px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .end { margin-left: auto; flex: none; }
  .row {
    display: flex; align-items: center; gap: 12px; width: 100%; min-height: 52px; padding: 7px 14px; border: 0;
    background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer;
  }
  .row:hover { background: var(--bg-hover); }
  .row > :global(svg) { flex: none; color: var(--color-text-muted); opacity: 0.6; }
  .mark { display: inline-flex; flex: none; color: var(--color-text-muted); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .name { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .line { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .folder { margin-left: 8px; }
  .installs { flex: none; font-variant-numeric: tabular-nums; }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  .progress { display: flex; align-items: center; justify-content: center; gap: 12px; padding: 40px 0; font-size: 13px; color: var(--color-text-muted); }
  .footnote { margin: 14px 2px 0; font-size: 11px; line-height: 1.6; color: var(--color-text-muted); }
</style>
