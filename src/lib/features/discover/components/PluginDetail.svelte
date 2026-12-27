<script>
  // Purpose: Read what a plugin is and contains. Installing has a window of its own.
  import { ExternalLink, Package } from "lucide-svelte";
  import DetailDialog from "$lib/shared/components/DetailDialog.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import Introduction from "./Introduction.svelte";
  import PluginContents from "./PluginContents.svelte";
  import PluginPart from "./PluginPart.svelte";
  import { openInBrowser } from "../domain/openInBrowser.js";

  /** @type {{ agent: string, agentName: string, plugin: any, canChange: boolean, onClose: () => void, onInstall: () => void, onRemove: () => void, onOpenAgent?: (() => void) | null }} */
  // `onOpenAgent` is for agents that know plugins by name only.
  let { agent, agentName, plugin, canChange, onClose, onInstall, onRemove, onOpenAgent = null } = $props();

  /** @type {import("../domain/plugins.js").PluginPart | null} */
  let reading = $state.raw(null);
</script>

<DetailDialog title={plugin.title} subtitle={[plugin.author, agentName].filter(Boolean).join(" · ")} {onClose}>
  {#snippet icon()}<Package size={18} strokeWidth={1.8} />{/snippet}
  {#snippet actions()}
    {#if plugin.homepage}
      <button type="button" class="file-viewer-btn" onclick={() => openInBrowser(plugin.homepage)}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.server.website")}</button>
    {/if}
    {#if plugin.state === "yes"}<span class="state">{$t("discover.copy.same")}</span>{/if}
    {#if canChange}
      {#if plugin.state === "yes"}
        <button type="button" class="file-viewer-btn" onclick={onRemove}>{$t("discover.plugin.remove")}</button>
      {:else}
        <button type="button" class="btn btn-primary install" onclick={onInstall}>{$t("discover.add")}</button>
      {/if}
    {:else if plugin.state === "yes" && onOpenAgent}
      <button type="button" class="file-viewer-btn" onclick={onOpenAgent}>{$t("discover.plugin.view_added")}</button>
    {/if}
  {/snippet}
  <div class="scroll">
    <div class="page">
      {#if plugin.description}<Introduction text={plugin.description} />{/if}
      {#if plugin.state === "account"}<p class="muted">{$t("discover.plugin.account_hint")}</p>{/if}
      {#if plugin.state === "yes" && onOpenAgent}<p class="muted">{$t("discover.plugin.by_name", { agent: agentName })}</p>{/if}
      <PluginContents {agent} {agentName} {plugin} onOpen={(part) => (reading = part)} />
    </div>
  </div>
</DetailDialog>

{#if reading}
  <PluginPart {agent} {agentName} {plugin} part={reading} onClose={() => (reading = null)} />
{/if}

<style>
  .install { min-height: 28px; padding: 0 14px; font-size: 12px; }
  .state { font-size: 12px; color: var(--color-text-muted); white-space: nowrap; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; }
  .page { max-width: 760px; margin: 0 auto; padding: 24px 28px 32px; }
  .muted { margin: 0 2px 16px; font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
</style>
