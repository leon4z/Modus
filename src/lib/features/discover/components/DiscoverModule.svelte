<script>
  // Purpose: Find skills by purpose, name or address, then read or add them without leaving the page.
  import { onDestroy, onMount } from "svelte";
  import { ArrowLeft, ChevronRight, ExternalLink, FolderGit2, Search, X } from "lucide-svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { getSkillInventory, requestedSkill } from "$lib/features/skills/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import AddSkillDialog from "./AddSkillDialog.svelte";
  import SkillCards from "./SkillCards.svelte";
  import SkillDetail from "./SkillDetail.svelte";
  import SkillRows from "./SkillRows.svelte";
  import { cancelOpening, inspectSkill, openRepository, refreshRepository, searchSkills } from "../api/discover.js";
  import { CATALOG, CATEGORIES } from "../domain/catalog.js";
  import { errorKey, FEATURED, githubUrl, isAddress } from "../domain/discover.js";

  const SEARCH_DELAY_MS = 500;

  /** @typedef {{ repository: any, skill: any }} OpenedSkill */

  let query = $state("");
  let filter = $state("");
  let category = $state("");
  let results = $state.raw(/** @type {{ query: string, rows: any[] } | null} */ (null));
  let searching = $state(false);
  let opening = $state("");
  let error = $state("");
  /** @type {any} */
  let repository = $state.raw(null);
  /** @type {any} */
  let viewing = $state.raw(null);
  /** @type {any} */
  let adding = $state.raw(null);
  // Folder names on this Mac, or nothing while they are not known.
  let installed = $state.raw(/** @type {Set<string> | null} */ (null));
  let added = $state.raw(/** @type {Set<string>} */ (new Set()));
  /** @type {HTMLInputElement | undefined} */
  let input = $state();
  /** @type {HTMLDivElement | undefined} */
  let scroller = $state();
  let listScroll = 0;
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let timer;
  // Starts at the time, so that numbers keep growing when the page is opened again.
  let request = Date.now();
  // What was on screen last. Once GitHub has confirmed it is current, adding it uses the same files.
  /** @type {{ address: string, opened: OpenedSkill, confirmed: boolean } | null} */
  let read = null;

  const catalogRows = CATALOG.map((row) => ({ ...row, name: row.skill, address: skillUrl(row.repo, row.skill) }));

  let address = $derived(isAddress(query));
  let shownCatalog = $derived(category ? catalogRows.filter((row) => row.category === category) : catalogRows);
  let repositoryRows = $derived.by(() => {
    const skills = repository?.skills || [];
    const seen = new Set();
    const repeated = new Set(skills.map((/** @type {any} */ row) => row.name).filter((/** @type {string} */ name) => seen.has(name) || !seen.add(name)));
    return skills.map((/** @type {any} */ row) => ({
      ...row, repo: repository.repo, address: githubUrl(repository.repo, repository.branch, row.folder || "SKILL.md"),
      hint: repeated.has(row.name) ? row.folder : "",
    }));
  });
  let shownSkills = $derived(repositoryRows.filter((/** @type {any} */ row) =>
    `${row.name} ${row.description}`.toLowerCase().includes(filter.trim().toLowerCase())));

  /** @param {string} repo @param {string} skill */
  function skillUrl(repo, skill) {
    return `https://skills.sh/${repo}/${encodeURIComponent(skill)}`;
  }

  /** Stops whatever is being fetched and starts a new number for what comes next. */
  function cancel() {
    clearTimeout(timer);
    request += 1;
    void cancelOpening(request).catch(() => {});
    searching = false;
    opening = "";
    error = "";
    return request;
  }

  onMount(() => void loadInstalled());
  onDestroy(cancel);

  async function loadInstalled() {
    const inventory = await getSkillInventory().catch(() => null);
    if (inventory) installed = new Set((inventory.skills || []).map((/** @type {any} */ skill) => skill.name));
  }

  /** Only opening a skill compares its content, so elsewhere the same name is all that is known. @param {any} row */
  function tagOf(row) {
    const names = [row.name, row.skill].filter(Boolean);
    const present = installed ? names.some((name) => installed?.has(name)) : row.taken || (row.copy && row.copy !== "none");
    if (!present) return "";
    return $t(row.copy === "same" || added.has(row.address) ? "discover.copy.same" : "discover.copy.taken");
  }

  function onInput() {
    cancel();
    const text = query.trim();
    if (text.length < 2 || address) {
      results = null;
      return;
    }
    timer = setTimeout(() => void search(text), SEARCH_DELAY_MS);
  }

  /** @param {string} text */
  async function search(text) {
    const current = cancel();
    searching = true;
    try {
      const rows = await searchSkills(text);
      if (current === request) {
        results = { query: text, rows: rows.map((/** @type {any} */ row) => ({ ...row, fromSearch: true, address: skillUrl(row.repo, row.skill) })) };
      }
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

  /**
   * Shows the copy on this Mac at once, then a newer one if there is any.
   * @param {string} target @param {(listing: any) => void} show @param {{ latest?: boolean }} [options] `latest` waits for the newer one.
   * @returns {Promise<boolean>} Whether GitHub confirmed that the last one shown is current.
   */
  async function fetchRepository(target, show, { latest = false } = {}) {
    const current = cancel();
    let listing = await openRepository(target, current).catch(forgetIfGone);
    if (current !== request) return false;
    if (!listing.cached) {
      show(listing);
      return true;
    }
    let confirmed = false;
    if (!latest) show(listing);
    try {
      if (await refreshRepository(target, current)) {
        const newer = await openRepository(target, current);
        if (current !== request) return false;
        listing = newer;
        if (!latest) show(listing);
      }
      confirmed = true;
    } catch (cause) {
      // Without a network the copy still works. A repository that is gone does not.
      if (current !== request) return false;
      if (String(cause) === "not_found") forgetIfGone(cause);
      if (latest && String(cause) !== "offline") throw cause;
    }
    if (current !== request) return false;
    if (latest) show(listing);
    return confirmed;
  }

  /** Another skill of the same repository may have been read before. @param {unknown} cause @returns {never} */
  function forgetIfGone(cause) {
    if (String(cause) === "not_found") read = null;
    throw cause;
  }

  /** @param {any} listing @returns {OpenedSkill | null} */
  function pick(listing) {
    const skill = listing.skills.find((/** @type {any} */ row) => row.folder === listing.picked);
    return skill ? { repository: listing, skill } : null;
  }

  /** @param {any} row @param {(opened: OpenedSkill) => Promise<boolean>} show Answers whether it is on screen. */
  async function loadForReading(row, show) {
    let found = false;
    let shown = Promise.resolve(false);
    read = null;
    const confirmed = await fetchRepository(row.address, (listing) => {
      const opened = pick(listing);
      shown = Promise.resolve(false);
      // The copy on this Mac may be older than the skill.
      if (!opened) return;
      found = true;
      shown = show(opened).then((visible) => {
        if (visible) read = { address: row.address, opened, confirmed: false };
        return visible;
      });
    });
    if (!found) throw "not_found";
    if (!confirmed || !(await shown)) return;
    const seen = /** @type {{ confirmed: boolean } | null} */ (read);
    if (seen) seen.confirmed = true;
  }

  /** @param {any} row @returns {Promise<OpenedSkill & { updated?: boolean }>} `updated` means it is not the version that was read. */
  async function loadForAdding(row) {
    const last = read?.address === row.address ? read : null;
    if (last?.confirmed) {
      const { opened } = last;
      const open = await inspectSkill(opened.repository.id, opened.skill.folder).then(() => true, () => false);
      if (open) return opened;
    }
    return new Promise((resolve, reject) => {
      fetchRepository(row.address, (listing) => {
        const opened = pick(listing);
        if (opened) resolve({ ...opened, updated: Boolean(last) && last?.opened.repository.version !== listing.version });
        else reject("not_found");
      }, { latest: true }).catch(reject);
    });
  }

  /** Opens an address: one skill over this page, or a page with everything in the repository. @param {string} target */
  async function open(target) {
    listScroll = scroller?.scrollTop || 0;
    opening = "";
    const started = fetchRepository(target, (listing) => {
      opening = "";
      const picked = pick(listing);
      if (picked) {
        if (!viewing) viewing = { ...picked.skill, repo: listing.repo, address: target };
        return;
      }
      if (repository?.repo !== listing.repo) filter = "";
      repository = listing;
    });
    const current = request;
    opening = target;
    try {
      await started;
    } catch (cause) {
      if (current === request) {
        repository = null;
        error = $t(errorKey(cause), { err: String(cause) });
      }
    } finally {
      if (current === request) opening = "";
    }
  }

  function leaveRepository() {
    cancel();
    repository = null;
    requestAnimationFrame(() => scroller?.scrollTo?.({ top: listScroll }));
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

  /** @param {any} row */
  function startAdding(row) {
    // The keyboard can still reach the list behind the window.
    if (adding) return;
    viewing = null;
    adding = row;
  }

  /** Goes back to the add window when it was opened from there. */
  function closeDetail() {
    viewing = null;
    cancel();
  }

  function closeDialog() {
    viewing = null;
    adding = null;
    cancel();
  }

  /** @param {any} row */
  function markAdded(row) {
    added = new Set([...added, row.address]);
    void loadInstalled();
  }

  /** @param {string} path */
  function openAdded(path) {
    closeDialog();
    requestedSkill.set({ path, name: path.split("/").pop() || "", tab: "content", action: "" });
  }

  /** @param {string} url */
  async function openInBrowser(url) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url).catch(() => {});
  }

  export function focusModuleSearch() {
    input?.focus();
  }

  export function refreshModule() {
    void loadInstalled();
  }
</script>

{#snippet progress()}
  <div class="progress" role="status">
    <span>{$t("discover.downloading", { name: opening })}</span>
    <button type="button" class="file-viewer-btn" onclick={cancel}>{$t("discover.cancel")}</button>
  </div>
{/snippet}

<div class="view-panel">
  <div class="view-fixed-header">
    <div class="view-header" data-tauri-drag-region>
      <h2 data-tauri-drag-region>{$t("sidebar.discover")}</h2>
    </div>
  </div>

  <div class="view-scroll-content" bind:this={scroller}>
    {#if repository}
      <div class="bar">
        <button type="button" class="file-viewer-icon-btn" aria-label={$t("discover.back")} onclick={leaveRepository}>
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
        <SkillRows rows={shownSkills} {tagOf} onView={(row) => (viewing = row)} onAdd={startAdding} />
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
        {@render progress()}
      {:else if error}
        <PrimaryState message={error} tone="error" />
      {:else if searching && !results}
        <PrimaryState message={$t("discover.searching")} />
      {:else if results}
        {#if results.rows.length}
          <h4>{$t("discover.results")} <span>{$t("discover.results_from", { query: results.query })}</span></h4>
          <SkillRows rows={results.rows} stale={searching} {tagOf} onView={(row) => (viewing = row)} onAdd={startAdding} />
        {:else}
          <PrimaryState message={$t("discover.no_results", { query: results.query })} detail={$t("discover.no_results_detail")} />
        {/if}
      {:else}
        <div class="categories" role="group" aria-label={$t("discover.categories")}>
          {#each ["", ...CATEGORIES] as id (id)}
            <button type="button" class:active={category === id} aria-pressed={category === id} onclick={() => (category = id)}>{$t(`discover.category.${id || "all"}`)}</button>
          {/each}
        </div>
        <SkillCards rows={shownCatalog} {tagOf} onView={(row) => (viewing = row)} onAdd={startAdding} />
        {#if !category}
          <h4 class="repositories">{$t("discover.featured")}</h4>
          <div class="item-list">
            {#each FEATURED as repo (repo)}
              <button type="button" class="repository" onclick={() => open(repo)}>
                <FolderGit2 size={16} strokeWidth={1.8} />
                <span class="body"><span class="name">{repo}</span><span class="muted line">{$t(`discover.repo.${repo}`)}</span></span>
                <ChevronRight size={14} strokeWidth={1.8} />
              </button>
            {/each}
          </div>
        {/if}
      {/if}
      <p class="footnote">{$t("discover.footnote")}</p>
    {/if}
  </div>
</div>

{#if viewing}
  {#key viewing}
    <SkillDetail row={viewing} load={(show) => loadForReading(viewing, show)} onClose={closeDetail} onOpenUrl={openInBrowser} />
  {/key}
{:else if adding}
  <AddSkillDialog
    row={adding} load={() => loadForAdding(adding)} onClose={closeDialog} onView={() => (viewing = adding)}
    onAdded={() => markAdded(adding)} onOpenAdded={openAdded}
  />
{/if}

<style>
  .search { display: flex; gap: 8px; margin-bottom: 14px; }
  .search :global(svg), .filter :global(svg) { flex: none; color: var(--color-text-muted); }
  .clear { display: inline-flex; padding: 4px; border: 0; background: transparent; cursor: pointer; }
  .filter { margin-bottom: 12px; }
  .categories { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 14px; }
  .categories button { min-height: 28px; padding: 0 12px; border: 0; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font: inherit; font-size: 12px; cursor: pointer; }
  .categories button:hover { background: var(--bg-active); color: var(--color-text-main); }
  .categories button.active { background: var(--color-text-main); color: var(--bg-main); }
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h4.repositories { margin-top: 24px; }
  h4 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .bar { display: flex; align-items: center; gap: 8px; margin-bottom: 14px; }
  h3 { margin: 0; font-size: 15px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .end { margin-left: auto; flex: none; }
  .repository {
    display: flex; align-items: center; gap: 12px; width: 100%; min-height: 52px; padding: 7px 14px; border: 0;
    background: transparent; color: inherit; font: inherit; text-align: left; cursor: pointer;
  }
  .repository:hover { background: var(--bg-hover); }
  .repository > :global(svg) { flex: none; color: var(--color-text-muted); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .name { font-size: 13px; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .line { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* A repository from the copy on this Mac opens before this appears. */
  .progress { display: flex; align-items: center; justify-content: center; gap: 12px; padding: 40px 0; font-size: 13px; color: var(--color-text-muted); animation: appear 0.2s 0.25s both; }
  @keyframes appear { from { opacity: 0; } }
  .footnote { margin: 14px 2px 0; font-size: 11px; line-height: 1.6; color: var(--color-text-muted); }
</style>
