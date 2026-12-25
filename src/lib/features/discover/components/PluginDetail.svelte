<script>
  // Purpose: Read what a plugin is and what it contains. Adding happens in the list.
  import { ExternalLink } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import PluginContents from "./PluginContents.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { openInBrowser } from "../domain/openInBrowser.js";

  /** @type {{ agent: string, agentName: string, plugin: any, onClose: () => void }} */
  let { agent, agentName, plugin, onClose } = $props();
</script>

<StepDialog title={plugin.title} {onClose}>
  {#if plugin.author}<p class="muted by">{plugin.author}</p>{/if}
  {#if plugin.description}<p>{plugin.description}</p>{/if}
  <PluginContents {agent} {agentName} {plugin} />
  {#snippet footer()}
    {#if plugin.homepage}
      <button type="button" class="btn btn-secondary" onclick={() => openInBrowser(plugin.homepage)}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.server.website")}</button>
    {/if}
    <button type="button" class="btn btn-primary" onclick={onClose}>{$t("skills.viewer.close")}</button>
  {/snippet}
</StepDialog>

<style>
  p { margin: 0 0 16px; font-size: 13px; line-height: 1.7; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .by { margin-top: -10px; }
</style>
