<script>
  // Purpose: Read what a plugin is and contains, and let the agent's own command add or remove it, all in one window.
  import { ExternalLink } from "lucide-svelte";
  import { onMount, untrack } from "svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import Introduction from "./Introduction.svelte";
  import Notice from "./Notice.svelte";
  import PluginContents from "./PluginContents.svelte";
  import PluginPart from "./PluginPart.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { changePlugin, getPluginCommand } from "../api/discover.js";
  import { openInBrowser } from "../domain/openInBrowser.js";
  import { pluginErrorKey } from "../domain/plugins.js";

  /**
   * `plugin` stays as it was when the window opened. `remove` goes straight to removing it.
   * @type {{ agent: string, agentName: string, plugin: any, canChange: boolean, remove: boolean, onClose: () => void, onChanged: (state: string) => void, onOpenAgent: () => void }}
   */
  let { agent, agentName, plugin, canChange, remove, onClose, onChanged, onOpenAgent } = $props();

  let removing = $state(untrack(() => remove));
  let add = $derived(canChange && plugin.state === "no");
  /** @type {import("../domain/plugins.js").PluginPart | null} */
  let reading = $state.raw(null);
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

  let gone = false;
  onMount(() => {
    if (add || removing) void loadCommand();
    return () => { gone = true; };
  });

  async function loadCommand() {
    try {
      const line = await getPluginCommand(agent, plugin.name, add);
      if (!gone) command = line;
    } catch (cause) {
      if (!gone) error = message(cause);
    }
  }

  function startRemoving() {
    removing = true;
    void loadCommand();
  }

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

<StepDialog title={removing ? $t("discover.plugin.remove_title", { agent: agentName, name: plugin.title }) : plugin.title} {busy} covered={Boolean(reading)} {onClose}>
  {#if !removing}<p class="muted by">{[plugin.author, agentName].filter(Boolean).join(" · ")}</p>{/if}
  {#if error}<Notice>{error}</Notice>{/if}
  {#if done}
    <Notice done>{$t(add ? "discover.plugin.added" : "discover.plugin.removed", { name: plugin.title })}</Notice>
    <p class="muted">{$t(add ? "discover.plugin.added_hint" : "discover.plugin.removed_hint")}</p>
  {:else}
    {#if outcome}
      <Notice>{$t(add ? "discover.plugin.not_added" : "discover.plugin.not_removed", { agent: agentName })}</Notice>
      <pre>{outcome.output || $t("discover.plugin.no_output")}</pre>
    {:else if !removing}
      {#if plugin.description}<Introduction text={plugin.description} />{/if}
      <PluginContents {agent} {agentName} {plugin} onOpen={(part) => (reading = part)} onShown={() => (shown = true)} />
    {/if}
    {#if command}
      <h4>{$t("discover.plugin.will_run")}</h4>
      <pre>{command}</pre>
    {/if}
    {#if add || removing}
      <p class="muted">{$t(add ? "discover.plugin.scope" : "discover.plugin.remove_hint")}</p>
    {:else if plugin.state === "account"}
      <p class="muted">{$t("discover.plugin.account_hint")}</p>
    {/if}
    {#if busy}<p class="muted" role="status">{$t("discover.plugin.running")}</p>{/if}
  {/if}
  {#snippet footer()}
    {#if done}
      {#if add}<button type="button" class="btn btn-secondary" onclick={onOpenAgent}>{$t("discover.plugin.view_added")}</button>{/if}
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("discover.done")}</button>
    {:else}
      {#if plugin.homepage && !removing}
        <button type="button" class="btn btn-secondary" onclick={() => openInBrowser(plugin.homepage)}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.server.website")}</button>
      {/if}
      {#if add || removing}
        <button type="button" class="btn btn-secondary" disabled={busy} onclick={onClose}>{$t("discover.cancel")}</button>
        <button type="button" class={add ? "btn btn-primary" : "btn btn-danger"} disabled={busy || !command || (add && !shown)} onclick={run}>
          {busy ? $t(add ? "discover.adding" : "discover.plugin.removing") : outcome || error ? $t("discover.retry") : add ? $t("discover.plugin.add_to", { agent: agentName }) : $t("discover.plugin.remove")}
        </button>
      {:else if canChange && plugin.state === "yes"}
        <button type="button" class="btn btn-secondary" onclick={startRemoving}>{$t("discover.plugin.remove")}</button>
      {:else}
        <button type="button" class="btn btn-primary" onclick={onClose}>{$t("skills.viewer.close")}</button>
      {/if}
    {/if}
  {/snippet}
</StepDialog>

{#if reading}
  <PluginPart {agent} {agentName} {plugin} part={reading} onClose={() => (reading = null)} />
{/if}

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  p { margin: 0 2px 6px; }
  .muted { font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
  .by { margin: -10px 0 16px; }
  pre { max-height: 220px; overflow: auto; margin: 0 0 12px; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
