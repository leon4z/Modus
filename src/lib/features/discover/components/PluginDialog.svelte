<script>
  // Purpose: Confirm, then let the agent's own command add or remove a plugin.
  import { onMount } from "svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import Notice from "./Notice.svelte";
  import PluginContents from "./PluginContents.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { changePlugin, getPluginCommand } from "../api/discover.js";
  import { pluginErrorKey } from "../domain/plugins.js";

  /** @type {{ agent: string, agentName: string, plugin: any, add: boolean, onClose: () => void, onChanged: (state: string) => void, onOpenAgent: () => void }} */
  let { agent, agentName, plugin, add, onClose, onChanged, onOpenAgent } = $props();

  let command = $state("");
  let busy = $state(false);
  let error = $state("");
  /** Nobody should agree before the notice about hooks can show up. */
  let shown = $state(false);
  /** @type {any} */
  let outcome = $state.raw(null);
  let done = $derived(Boolean(outcome?.ok));

  /** @param {unknown} cause */
  function message(cause) {
    return $t(pluginErrorKey(cause), { err: String(cause), agent: agentName });
  }

  onMount(() => {
    let gone = false;
    void getPluginCommand(agent, plugin.name, add).then(
      (line) => { if (!gone) command = line; },
      (cause) => { if (!gone) error = message(cause); },
    );
    return () => { gone = true; };
  });

  async function run() {
    if (busy) return;
    busy = true;
    error = "";
    outcome = null;
    try {
      outcome = await changePlugin(agent, plugin.name, add);
      onChanged(outcome.state);
    } catch (cause) {
      error = message(cause);
    } finally {
      busy = false;
    }
  }
</script>

<StepDialog title={$t(add ? "discover.plugin.add_title" : "discover.plugin.remove_title", { agent: agentName, name: plugin.title })} {busy} {onClose}>
  {#if error}<Notice>{error}</Notice>{/if}
  {#if done}
    <Notice done>{$t(add ? "discover.plugin.added" : "discover.plugin.removed", { name: plugin.title })}</Notice>
    <p class="muted">{$t(add ? "discover.plugin.added_hint" : "discover.plugin.removed_hint")}</p>
  {:else}
    {#if outcome}
      <Notice>{$t(add ? "discover.plugin.not_added" : "discover.plugin.not_removed", { agent: agentName })}</Notice>
      <pre>{outcome.output || $t("discover.plugin.no_output")}</pre>
    {:else if add}
      <PluginContents {agent} {agentName} {plugin} onShown={() => (shown = true)} />
    {/if}
    {#if command}
      <h4>{$t("discover.plugin.will_run")}</h4>
      <pre>{command}</pre>
    {/if}
    <p class="muted">{$t(add ? "discover.plugin.scope" : "discover.plugin.remove_hint")}</p>
    {#if busy}<p class="muted" role="status">{$t("discover.plugin.running")}</p>{/if}
  {/if}
  {#snippet footer()}
    {#if done}
      {#if add}<button type="button" class="btn btn-secondary" onclick={onOpenAgent}>{$t("discover.plugin.view_added")}</button>{/if}
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("discover.done")}</button>
    {:else}
      <button type="button" class="btn btn-secondary" disabled={busy} onclick={onClose}>{$t("discover.cancel")}</button>
      <button type="button" class={add ? "btn btn-primary" : "btn btn-danger"} disabled={busy || !command || (add && !shown)} onclick={run}>
        {$t(busy ? (add ? "discover.adding" : "discover.plugin.removing") : outcome || error ? "discover.retry" : add ? "discover.add" : "discover.plugin.remove")}
      </button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  p { margin: 0 2px 6px; }
  .muted { font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
  pre { max-height: 220px; overflow: auto; margin: 0 0 12px; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
