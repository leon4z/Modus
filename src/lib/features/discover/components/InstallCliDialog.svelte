<script>
  // Purpose: Have Homebrew install an agent's command line after the user has seen the command.
  import { onMount } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import Notice from "./Notice.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { getCliCommand, installCli } from "../api/discover.js";
  import { openInBrowser } from "../domain/openInBrowser.js";
  import { CLI_SETUP, pluginErrorKey } from "../domain/plugins.js";

  /** @type {{ agent: string, agentName: string, onClose: () => void, onInstalled: () => void }} */
  let { agent, agentName, onClose, onInstalled } = $props();

  /** Null without Homebrew. @type {string | null | undefined} */
  let command = $state();
  let busy = $state(false);
  let error = $state("");
  /** @type {{ ok: boolean, output: string } | null} */
  let outcome = $state.raw(null);

  /** @param {unknown} cause */
  function message(cause) {
    return $t(pluginErrorKey(cause), { err: String(cause), agent: "Homebrew" });
  }

  onMount(() => {
    let gone = false;
    void getCliCommand(agent).then(
      (line) => { if (!gone) command = line; },
      (cause) => { if (!gone) error = message(cause); },
    );
    return () => { gone = true; };
  });

  async function install() {
    if (busy || !command) return;
    busy = true;
    error = "";
    outcome = null;
    try {
      outcome = await installCli(agent, command);
      if (outcome?.ok) onInstalled();
    } catch (cause) {
      error = message(cause);
    } finally {
      busy = false;
    }
  }
</script>

<StepDialog title={$t("discover.cli.title", { agent: agentName })} {busy} {onClose}>
  {#if error}<Notice>{error}</Notice>{/if}
  {#if outcome?.ok}
    <Notice done>{$t("discover.cli.installed", { agent: agentName })}</Notice>
  {:else if command}
    {#if outcome}
      <Notice>{$t("discover.cli.failed")}</Notice>
      <pre>{outcome.output || $t("discover.plugin.no_output")}</pre>
    {:else}
      <p>{$t("discover.cli.hint", { size: CLI_SETUP[agent].size })}</p>
    {/if}
    <h4>{$t("discover.plugin.will_run")}</h4>
    <pre>{command}</pre>
    {#if busy}<p class="muted" role="status">{$t("discover.cli.running")}</p>{/if}
  {:else if command === null}
    <p>{$t("discover.cli.no_homebrew", { agent: agentName })}</p>
  {:else if !error}
    <PrimaryState message={$t("discover.server.preparing")} />
  {/if}
  {#snippet footer()}
    {#if outcome?.ok}
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("discover.done")}</button>
    {:else}
      <button type="button" class="btn btn-secondary" disabled={busy} onclick={onClose}>{$t("discover.cancel")}</button>
      {#if command === null}
        <button type="button" class="btn btn-primary" onclick={() => openInBrowser(CLI_SETUP[agent].page)}>{$t("discover.cli.open_page")}</button>
      {:else}
        <button type="button" class="btn btn-primary" disabled={busy || !command} onclick={install}>
          {$t(busy ? "discover.adding" : outcome || error ? "discover.retry" : "discover.add")}
        </button>
      {/if}
    {/if}
  {/snippet}
</StepDialog>

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  p { margin: 0 2px 14px; font-size: 13px; line-height: 1.6; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  pre { max-height: 220px; overflow: auto; margin: 0 0 12px; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
