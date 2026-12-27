<script>
  // Purpose: List what a plugin adds to its agent. Each thing opens to be read.
  import { onMount } from "svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import Notice from "./Notice.svelte";
  import { inspectPlugin } from "../api/discover.js";
  import { pluginErrorKey, pluginParts } from "../domain/plugins.js";

  /** `onShown` runs once the content, or why it is missing, can be read. @type {{ agent: string, agentName: string, plugin: any, onOpen: (part: import("../domain/plugins.js").PluginPart) => void, onShown?: () => void }} */
  let { agent, agentName, plugin, onOpen, onShown } = $props();

  /** @type {any} */
  let parts = $state.raw(null);
  let error = $state("");
  let rows = $derived(parts ? pluginParts(parts) : []);

  onMount(() => {
    let gone = false;
    void inspectPlugin(agent, plugin.name).then(
      (found) => { if (!gone) { parts = found; onShown?.(); } },
      (cause) => { if (!gone) { error = $t(pluginErrorKey(cause), { err: String(cause), agent: agentName }); onShown?.(); } },
    );
    return () => { gone = true; };
  });
</script>

{#if error}
  <Notice>{$t("discover.plugin.contents_failed")}{error}</Notice>
{:else if !parts}
  <p class="muted" role="status">{$t("discover.plugin.reading")}</p>
{:else}
  {#if parts.hooks}<Notice>{$t("discover.plugin.hooks", { agent: agentName })}</Notice>{/if}
  {#if rows.length || parts.apps}
    <div class="item-list group">
      {#each rows as row (row.kind)}
        <div class="part">
          <span>{$t(`discover.plugin.part.${row.kind}`, { count: row.parts.length })}</span>
          <div class="names">
            {#each row.parts as part (part.name)}<button type="button" onclick={() => onOpen(part)}>{part.name}</button>{/each}
          </div>
        </div>
      {/each}
      {#if parts.apps}<div class="part"><span>{$t("discover.plugin.part.apps")}</span></div>{/if}
    </div>
  {:else if !parts.hooks}
    <p class="muted">{$t("discover.plugin.nothing_listed")}</p>
  {/if}
{/if}

<style>
  .group { margin-bottom: 16px; }
  .part { display: flex; flex-direction: column; justify-content: center; gap: 2px; min-height: 44px; padding: 7px 14px; box-sizing: border-box; font-size: 13px; }
  .names { display: flex; flex-wrap: wrap; gap: 6px; margin: 4px 0; }
  .names button { max-width: 100%; padding: 3px 9px; border: 0; border-radius: 7px; background: var(--bg-hover); color: var(--color-text-main); font: inherit; font-size: 12px; line-height: 1.5; text-align: left; overflow-wrap: anywhere; cursor: pointer; }
  .names button:hover { background: var(--bg-active); }
  .muted { font-size: 12px; line-height: 1.6; color: var(--color-text-muted); overflow-wrap: anywhere; }
  p { margin: 0 2px 16px; }
</style>
