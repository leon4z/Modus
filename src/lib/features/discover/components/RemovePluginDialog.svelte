<script>
  // Purpose: Ask before the agent's own command uninstalls a plugin, then show what came of it.
  import { onMount } from "svelte";
  import { agentOf } from "$lib/features/tools/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import Notice from "./Notice.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { changePlugin, getPluginCommand } from "../api/discover.js";
  import { KEEPS_DATA, pluginErrorKey, REMOVE_CAUTIONS } from "../domain/plugins.js";

  /** `id` is what the agent calls the plugin. @type {{ agent: string, agentName: string, id: string, name: string, onClose: () => void, onChanged: (state: string) => void }} */
  let { agent, agentName, id, name, onClose, onChanged } = $props();

  let command = $state("");
  let busy = $state(false);
  let error = $state("");
  /** @type {any} */
  let outcome = $state.raw(null);
  let done = $derived(Boolean(outcome?.ok));

  /** @param {unknown} cause */
  function message(cause) {
    return $t(pluginErrorKey(cause), { err: String(cause), agent: agentName });
  }

  onMount(() => {
    let gone = false;
    void getPluginCommand(agent, id, false).then(
      (line) => { if (!gone) command = line; },
      (cause) => { if (!gone) error = message(cause); },
    );
    return () => { gone = true; };
  });

  async function remove() {
    if (busy) return;
    busy = true;
    error = "";
    outcome = null;
    try {
      outcome = await changePlugin(agent, id, false, command);
      onChanged(outcome.state);
    } catch (cause) {
      error = message(cause);
    } finally {
      busy = false;
    }
  }
</script>

<StepDialog title={$t("discover.plugin.remove_title", { agent: agentName, name })} {busy} {onClose}>
  {#if error}<Notice>{error}</Notice>{/if}
  {#if done}
    <Notice done>{$t("discover.plugin.removed", { name })}</Notice>
    <p class="muted">{$t("discover.plugin.removed_hint")}</p>
  {:else}
    {#if outcome}
      <Notice>{$t("discover.plugin.not_removed", { agent: agentName })}</Notice>
      <pre>{outcome.output || $t("discover.plugin.no_output")}</pre>
    {:else}
      <p>{$t("discover.plugin.remove_hint")}{#if KEEPS_DATA.has(agentOf(agent))}{$t("discover.plugin.remove_keeps")}{/if}</p>
      {#if REMOVE_CAUTIONS[agentOf(agent)]}<Notice>{$t(REMOVE_CAUTIONS[agentOf(agent)])}</Notice>{/if}
    {/if}
    {#if command}
      <h4>{$t("discover.plugin.will_run")}</h4>
      <pre>{command}</pre>
    {/if}
    {#if busy}<p class="muted" role="status">{$t("discover.plugin.running", { agent: agentName })}</p>{/if}
  {/if}
  {#snippet footer()}
    {#if done}
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("discover.done")}</button>
    {:else}
      <button type="button" class="btn btn-secondary" disabled={busy} onclick={onClose}>{$t("discover.cancel")}</button>
      <button type="button" class="btn btn-danger" disabled={busy || !command} onclick={remove}>
        {$t(busy ? "discover.plugin.removing" : outcome || error ? "discover.retry" : "discover.plugin.remove")}
      </button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  p { margin: 0 2px 16px; font-size: 13px; line-height: 1.6; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  pre { max-height: 220px; overflow: auto; margin: 0 0 12px; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
