<script>
  // Purpose: Read what a plugin is and what it contains, then go on to adding or removing it.
  import { ExternalLink } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import Introduction from "./Introduction.svelte";
  import PluginContents from "./PluginContents.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { openInBrowser } from "../domain/openInBrowser.js";

  /** @type {{ agent: string, agentName: string, plugin: any, action: { label: string } | null, onClose: () => void, onAction: () => void }} */
  let { agent, agentName, plugin, action, onClose, onAction } = $props();
</script>

<StepDialog title={plugin.title} {onClose}>
  {#if plugin.author}<p class="muted by">{plugin.author}</p>{/if}
  {#if plugin.description}<Introduction text={plugin.description} />{/if}
  <PluginContents {agent} {agentName} {plugin} />
  {#snippet footer()}
    {#if plugin.homepage}
      <button type="button" class="btn btn-secondary" onclick={() => openInBrowser(plugin.homepage)}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.server.website")}</button>
    {/if}
    {#if action}
      <button type="button" class="btn" class:btn-primary={plugin.state !== "yes"} class:btn-secondary={plugin.state === "yes"} onclick={onAction}>{action.label}</button>
    {:else}
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("skills.viewer.close")}</button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  p { margin: 0 0 16px; line-height: 1.7; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .by { margin-top: -10px; }
</style>
