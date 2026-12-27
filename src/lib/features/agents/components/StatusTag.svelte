<script>
  // Purpose: Say what is unusual about an item. One that simply works has no tag.
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { needsCare } from "../domain/agentContext.js";

  /** @type {{ item: any, agent: string }} */
  let { item, agent } = $props();

  let status = $derived.by(() => {
    if (item.state === "manual" || item.state === "conditional") {
      return { label: $t(`agents.state.${item.state}`), hint: $t(`agents.state.${item.state}_hint`, { agent }) };
    }
    if (!item.reason) return null;
    return { label: $t(`agents.tag.${item.reason}`), hint: $t(`agents.reason.${item.reason}`, { agent, path: formatPath(item.missing || "") }) };
  });
</script>

{#if status}
  <Tooltip label={status.hint} placement="left"><span class="tag" class:warning={needsCare(item)}>{status.label}</span></Tooltip>
{/if}

<style>
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  .tag.warning { color: var(--color-warning); background: color-mix(in srgb, var(--color-warning) 12%, transparent); }
</style>
