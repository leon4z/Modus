<script>
  // Purpose: One source the files on this Mac cannot settle.
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";

  /** @type {{ source: any, agent: string }} */
  let { source, agent } = $props();
  let values = $derived({
    agent,
    count: source.count,
    path: formatPath(source.path || ""),
    names: (source.names || []).join($t("home.problem.separator")),
  });
</script>

<div class="unknown">
  <div>
    <span>{$t(`agents.unknown.${source.reason}`, values)}</span>
    <small>{$t(`agents.unknown.${source.reason}_hint`, values)}</small>
  </div>
  <Tooltip label={$t(`agents.unknown.${source.reason}_tip`)} placement="left"><span class="tag">{$t("agents.unknown.tag")}</span></Tooltip>
  {#if source.path}<FileLocationMenu path={source.path} />{/if}
</div>

<style>
  .unknown { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 8px 14px; box-sizing: border-box; }
  .unknown > div { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; font-size: 13px; }
  .unknown small { font-size: 11px; color: var(--color-text-muted); }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
</style>
