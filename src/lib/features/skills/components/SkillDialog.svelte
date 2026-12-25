<script>
  // Purpose: Open one skill over the current page, so closing it returns there.
  import SkillViewer from "./SkillViewer.svelte";
  import { managedTools } from "$lib/features/tools/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { findSkill } from "../domain/skillDomain.js";
  import { clientLabelsForSkills, mapInventoryToOverview, updateViewedSkill } from "../domain/skillOverview.js";
  import { getSkillInventory, invalidateSkillInventory } from "../queries/skillInventoryQuery.js";
  import { requestedSkill } from "../stores/requestedSkill.js";

  /** @type {{ open?: boolean, onClosed: (changed: boolean) => void, onMissing: (message: string) => void }} */
  let { open = $bindable(false), onClosed, onMissing } = $props();

  let overview = $state.raw(/** @type {any[]} */ ([]));
  let viewing = $state.raw(/** @type {any} */ (null));
  let tab = $state("content");
  let action = $state("");
  /** @type {any} */
  let viewer = $state(null);
  let changed = false;
  let request = 0;
  let labels = $derived(clientLabelsForSkills($managedTools, overview));

  /** @param {{ force?: boolean, ttl?: number }} [options] */
  async function load(options) {
    const inventory = await getSkillInventory(options);
    overview = mapInventoryToOverview(inventory?.skills || [], $managedTools.map((/** @type {any} */ tool) => String(tool.id)));
  }

  $effect(() => {
    if (!$requestedSkill) return;
    const wanted = $requestedSkill;
    requestedSkill.set(null);
    // The keyboard can still reach the page behind. An unsaved edit must not be replaced.
    if (!open) void show(wanted);
  });

  /** @param {{ path: string, name: string, tab: string, action: string }} wanted */
  async function show(wanted) {
    const current = ++request;
    try {
      // The list the user clicked in may be newer than the shared inventory.
      await load({ ttl: 0 });
    } catch (cause) {
      if (current === request) onMissing($t("skills.load_failed", { err: String(cause) }));
      return;
    }
    if (current !== request) return;
    const item = findSkill(overview, wanted.path, wanted.name);
    if (!item) {
      onMissing($t("skills.dialog.missing"));
      return;
    }
    changed = false;
    tab = wanted.tab || "content";
    action = wanted.action || "";
    viewing = wanted.path && wanted.tab === "content" ? { ...item, path: wanted.path } : item;
    open = true;
  }

  function close() {
    viewing = null;
    open = false;
    onClosed(changed);
  }

  /** @param {any} [entry] The one skill that changed, or nothing after a larger change. */
  async function update(entry = null) {
    if (!viewing) {
      // Removing the last copy closes the viewer before it reports the change.
      invalidateSkillInventory();
      onClosed(true);
      return;
    }
    changed = true;
    const name = viewing?.name;
    if (entry?.name) {
      invalidateSkillInventory();
      const [mapped] = mapInventoryToOverview([entry], $managedTools.map((/** @type {any} */ tool) => String(tool.id)));
      overview = [...overview.filter((item) => item.name !== entry.name), ...(mapped ? [mapped] : [])];
      if (!mapped && entry.name === name) return close();
    } else {
      await load({ force: true }).catch(() => {});
    }
    const found = overview.find((item) => item.name === name);
    if (viewing && found) viewing = updateViewedSkill(viewing, found);
  }

  export function focusModuleSearch() {
    viewer?.focusModuleSearch?.();
  }

  export function refreshModule() {
    viewer?.rereadFile();
  }
</script>

{#if viewing}
  <SkillViewer bind:this={viewer} skill={viewing} skillClientLabels={labels} initialTab={tab} initialAction={action} onClose={close} onChanged={update} />
{/if}
