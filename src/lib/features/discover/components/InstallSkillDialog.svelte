<script>
  // Purpose: Install a skill: choose where it goes, see which folders are created, then copy it.
  import { onMount } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { invalidateSkillInventory, listSkillFiles, readSkillFile, SkillCompare } from "$lib/features/skills/index.js";
  import { tools } from "$lib/features/tools/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import Notice from "./Notice.svelte";
  import SkillNotes from "./SkillNotes.svelte";
  import StepDialog from "./StepDialog.svelte";
  import TargetOption from "./TargetOption.svelte";
  import { addSkill, inspectSkill, readRemoteFile } from "../api/discover.js";
  import { errorKey } from "../domain/discover.js";

  // Stands for the skill being added in the comparison, where every source needs a path.
  const REMOTE = "remote:";

  /**
   * @type {{
   *   row: any, load: () => Promise<{ repository: any, skill: any, updated?: boolean }>, onClose: () => void, onView: () => void,
   *   onAdded: (path: string) => void, onOpenAdded: (path: string) => void,
   * }}
   */
  let { row, load, onClose, onView, onAdded, onOpenAdded } = $props();

  let opened = $state.raw(/** @type {{ repository: any, skill: any, updated?: boolean } | null} */ (null));
  /** @type {any} */
  let detail = $state.raw(null);
  let error = $state("");
  let shared = $state(true);
  let picked = $state(/** @type {string[]} */ ([]));
  let adding = $state(false);
  let outcome = $state.raw(/** @type {any[]} */ ([]));
  let comparing = $state("");

  let sharedPlace = $derived(detail?.places.find((/** @type {any} */ place) => place.id === "generic"));
  let agentPlaces = $derived((detail?.places || []).filter((/** @type {any} */ place) => place.id !== "generic"));
  let targets = $derived((shared ? [sharedPlace] : agentPlaces.filter((/** @type {any} */ place) => picked.includes(place.root)))
    .filter((/** @type {any} */ place) => place && !place.existing.length));
  let added = $derived(outcome.filter((item) => item.path));
  let failed = $derived(outcome.filter((item) => item.error));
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

  onMount(() => {
    let gone = false;
    void (async () => {
      try {
        const next = await load();
        const facts = await inspectSkill(next.repository.id, next.skill.folder, { places: true });
        if (gone) return;
        opened = next;
        detail = facts;
        const free = sharedPlace && !sharedPlace.existing.length;
        if (!free && agentPlaces.some((/** @type {any} */ place) => !place.existing.length)) shared = false;
      } catch (cause) {
        if (!gone) error = message(cause);
      }
    })();
    return () => { gone = true; };
  });

  async function add() {
    if (adding || !targets.length || !opened) return;
    adding = true;
    error = "";
    const { repository, skill } = opened;
    try {
      outcome = await addSkill(repository.id, skill.folder, targets.map((/** @type {any} */ place) => ({ id: place.id, root: place.root })));
      if (added.length) {
        invalidateSkillInventory();
        onAdded(added[0].path);
      } else {
        detail = await inspectSkill(repository.id, skill.folder, { places: true });
      }
      picked = [];
    } catch (cause) {
      error = message(cause);
    } finally {
      adding = false;
    }
  }
</script>

<StepDialog title={$t("discover.add_title", { name: row.name })} busy={adding} covered={Boolean(comparing)} {onClose}>
  {#if error}
    <Notice>{error}</Notice>
  {/if}
  {#if added.length}
    <Notice done>{$t("discover.added", { places: added.map((item) => name(item.id)).join($t("discover.separator")) })}</Notice>
  {/if}
  {#each failed as item (`${item.id}:${item.error}`)}
    <Notice>{name(item.id)}{$t("discover.colon")}{message(item.error)}</Notice>
  {/each}

  {#if detail && !added.length}
    <!-- Above the places, so a long list of agents cannot push the notes out of sight. -->
    <SkillNotes {detail} updated={opened?.updated} placeName={name} {onView} onCompare={(path) => (comparing = path)} />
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
            <TargetOption toolId={place.id} name={placeLabel(place)} value={place.root} bind:group={picked} busy={adding} taken={place.existing.length > 0} tag={placeState(place)} nested />
          {/each}
        {/if}
      {/if}
    </div>
    {#if targets.length}
      <h4 class="changes">{$t("discover.will_create")}</h4>
      <pre>{targets.map((/** @type {any} */ place) => formatPath(`${place.root}/${opened?.skill.name}`)).join("\n")}</pre>
    {/if}
  {:else if !detail && !error}
    <div class="waiting"><PrimaryState message={$t("discover.preparing")} /></div>
  {/if}
  {#snippet footer()}
    {#if added.length}
      <button type="button" class="btn btn-secondary" onclick={() => onOpenAdded(added[0].path)}>{$t("discover.view_added")}</button>
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("discover.done")}</button>
    {:else}
      <button type="button" class="btn btn-secondary" onclick={onClose}>{$t("discover.cancel")}</button>
      <button type="button" class="btn btn-primary" disabled={adding || !targets.length} onclick={add}>{adding ? $t("discover.adding") : $t("discover.add")}</button>
    {/if}
  {/snippet}
</StepDialog>

{#if comparing && opened}
  <SkillCompare
    sources={[
      { key: comparing, path: comparing, place: formatPath(comparing), label: $t("discover.on_this_mac") },
      { key: REMOTE, path: REMOTE, place: opened.repository.repo, label: "GitHub" },
    ]}
    initial={comparing}
    onClose={() => (comparing = "")}
    list={async (path) => path === REMOTE
      ? detail.files.map((/** @type {any} */ item) => ({ relative_path: item.path, is_dir: false }))
      : listSkillFiles(path)}
    read={(path, target) => path === REMOTE
      ? readRemoteFile(/** @type {any} */ (opened).repository.id, /** @type {any} */ (opened).skill.folder, target)
      : readSkillFile(path, target)}
  />
{/if}

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  .changes { margin-top: 18px; }
  pre { margin: 0; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .option { display: flex; align-items: center; gap: 10px; min-height: 48px; padding: 6px 14px; font-size: 13px; cursor: pointer; }
  .option:hover { background: var(--bg-hover); }
  .option input[type="radio"] { flex: none; margin: 0; accent-color: var(--accent); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  /* The copy on this Mac opens before this appears. */
  .waiting { animation: appear 0.2s 0.25s both; }
  @keyframes appear { from { opacity: 0; } }
</style>
