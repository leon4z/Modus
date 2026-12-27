<script>
  // Purpose: The ordinary configuration files of an agent. They belong to the user, whatever project is chosen.
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import ContextRow from "./ContextRow.svelte";
  import { combinedConfigs, configStatus } from "../domain/configFiles.js";

  /** @type {{ items: any[] | null, error: string, agent: any, inProject: boolean, onOpen: (item: any) => void }} */
  let { items, error, agent, inProject, onOpen } = $props();

  let order = $derived(combinedConfigs(agent.id, items || []));
  let summary = $derived([
    items?.length ? $t("agents.config.count", { count: items.length }) : "",
    inProject ? $t("agents.config.personal_only") : "",
  ].filter(Boolean).join(" · "));

  /** @param {any} item */
  function tagsOf(item) {
    const status = configStatus(item);
    return [item.client, status && $t(`agents.config.${status}`)].filter(Boolean);
  }
</script>

<section data-section="config">
  <h3>{$t("agents.config.title")} <span>{summary}</span></h3>
  {#if order.length}<p>{$t("agents.config.opencode_order", { files: order.join(" → ") })}</p>{/if}
  {#if error}
    <p role="alert">{$t("agents.failed", { err: error })}</p>
  {:else if items?.length}
    <div class="item-list">
      {#each items as item (item.id)}
        <ContextRow {item} agent={agent.name} detail={formatPath(item.path)} tags={tagsOf(item)} locateAs={item.path} hasFile={item.exists} onOpen={item.exists ? () => onOpen(item) : null} />
      {/each}
    </div>
  {:else if items}
    <p>{$t("agents.config.none")}</p>
  {/if}
</section>

<style>
  section { margin-bottom: 20px; scroll-margin-top: 16px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  p { margin: 0 2px 8px; font-size: 12px; color: var(--color-text-muted); overflow-wrap: anywhere; }
</style>
