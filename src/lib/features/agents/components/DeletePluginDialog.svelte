<script>
  // Purpose: Ask before a plugin the user put there by hand goes to the Trash.
  import { Notice, StepDialog } from "$lib/features/discover/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { trashAgentPlugin } from "../api/agents.js";

  /** @type {{ agent: string, agentName: string, plugin: { name: string, path: string }, onClose: () => void, onChanged: () => void }} */
  let { agent, agentName, plugin, onClose, onChanged } = $props();

  let busy = $state(false);
  let done = $state(false);
  let error = $state("");

  async function remove() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      await trashAgentPlugin(agent, plugin.path);
      done = true;
      onChanged();
    } catch (cause) {
      error = cause === "item_gone" ? $t("agents.plugins.gone") : $t("agents.hooks.delete_failed", { err: String(cause) });
    } finally {
      busy = false;
    }
  }
</script>

<StepDialog title={$t("agents.hooks.delete_title", { name: plugin.name, tool: agentName })} {busy} {onClose}>
  {#if error}<Notice>{error}</Notice>{/if}
  {#if done}
    <Notice done>{$t("agents.hooks.deleted", { name: plugin.name })}</Notice>
    <p class="muted">{$t("agents.hooks.in_trash")}</p>
  {:else}
    <p>{$t("agents.plugins.delete_message", { path: formatPath(plugin.path) })}</p>
    <p class="muted">{$t("agents.hooks.delete_returns")}</p>
  {/if}
  {#snippet footer()}
    {#if done}
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("discover.done")}</button>
    {:else}
      <button type="button" class="btn btn-secondary" disabled={busy} onclick={onClose}>{$t("discover.cancel")}</button>
      <button type="button" class="btn btn-danger" disabled={busy} onclick={remove}>{$t("agents.hooks.delete")}</button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  p { margin: 0 2px 16px; font-size: 13px; line-height: 1.6; overflow-wrap: anywhere; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
</style>
