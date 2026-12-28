<script>
  // Purpose: Read what an MCP server is and how it runs. Installing has a window of its own.
  import { ExternalLink, PlugZap } from "lucide-svelte";
  import DetailDialog from "$lib/shared/components/DetailDialog.svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import Introduction from "./Introduction.svelte";
  import { githubUrl } from "../domain/discover.js";
  import { wayId } from "../domain/servers.js";
  import { openInBrowser } from "../domain/openInBrowser.js";

  /** @type {{ server: any, onClose: () => void, onInstall: () => void }} */
  let { server, onClose, onInstall } = $props();

  let description = $derived(server.description || ($locale === "zh" ? server.zh : server.en) || "");
</script>

<DetailDialog title={server.title} subtitle={server.repo} {onClose}>
  {#snippet icon()}<PlugZap size={18} strokeWidth={1.8} />{/snippet}
  {#snippet actions()}
    {#if server.homepage}
      <button type="button" class="file-viewer-btn" onclick={() => openInBrowser(server.homepage)}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.server.website")}</button>
    {/if}
    {#if server.repo}
      <button type="button" class="file-viewer-btn" onclick={() => openInBrowser(githubUrl(server.repo))}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.open_github")}</button>
    {/if}
    {#if server.ways.length}<button type="button" class="btn btn-primary install" onclick={onInstall}>{$t("discover.add")}</button>{/if}
  {/snippet}
  <div class="scroll">
    <div class="page">
      {#if description}<Introduction text={description} />{/if}
      {#if !server.ways.length}<p class="muted">{$t("discover.server.manual_hint")}</p>{/if}
      {#each server.ways as way (wayId(way))}
        <h4>{$t(way.url ? "discover.server.online" : "discover.server.local")}</h4>
        <pre>{way.url || [way.command, ...way.args].join(" ")}</pre>
        {#if way.inputs.length}
          <ul>
            {#each way.inputs as input (input.name)}
              <li>
                <span><code>{input.name}</code> · {$t(input.required ? "discover.server.required" : "discover.server.optional")}</span>
                {#if input.description}<span class="muted">{input.description}</span>{/if}
              </li>
            {/each}
          </ul>
        {/if}
      {/each}
      {#if server.login}<p class="muted login">{$t("discover.server.login_hint")}</p>{/if}
    </div>
  </div>
</DetailDialog>

<style>
  .install { min-height: 28px; padding: 0 14px; font-size: 12px; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; }
  .page { max-width: 760px; margin: 0 auto; padding: 24px 28px 32px; }
  p { margin: 0 0 12px; font-size: 13px; line-height: 1.7; }
  h4 { margin: 20px 0 8px; font-size: 13px; font-weight: 600; }
  pre { margin: 0; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  code { font-family: var(--font-mono); font-size: 12px; }
  ul { display: flex; flex-direction: column; gap: 8px; margin: 10px 2px 0; padding: 0; list-style: none; }
  li { display: flex; flex-direction: column; font-size: 13px; line-height: 1.6; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .login { margin-top: 16px; }
</style>
