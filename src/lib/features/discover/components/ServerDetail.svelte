<script>
  // Purpose: Read what an MCP server is and how it runs, then go on to adding it.
  import { ExternalLink } from "lucide-svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import Introduction from "./Introduction.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { githubUrl } from "../domain/discover.js";
  import { wayId } from "../domain/servers.js";
  import { openInBrowser } from "../domain/openInBrowser.js";

  /** @type {{ server: any, onClose: () => void, onAdd: () => void }} */
  let { server, onClose, onAdd } = $props();

  let description = $derived(server.description || ($locale === "zh" ? server.zh : server.en) || "");
</script>

<StepDialog title={server.title} {onClose}>
  {#if server.repo}<p class="muted by">{server.repo}</p>{/if}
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
  {#if server.login}<p class="muted">{$t("discover.server.login_hint")}</p>{/if}
  {#snippet footer()}
    {#if server.homepage}
      <button type="button" class="btn btn-secondary" onclick={() => openInBrowser(server.homepage)}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.server.website")}</button>
    {/if}
    {#if server.repo}
      <button type="button" class="btn btn-secondary" onclick={() => openInBrowser(githubUrl(server.repo))}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.open_github")}</button>
    {/if}
    {#if server.ways.length}
      <button type="button" class="btn btn-primary" onclick={onAdd}>{$t("discover.add")}</button>
    {:else}
      <button type="button" class="btn btn-primary" onclick={onClose}>{$t("skills.viewer.close")}</button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  p { margin: 0 0 12px; font-size: 13px; line-height: 1.7; }
  h4 { margin: 20px 0 8px; font-size: 13px; font-weight: 600; }
  pre { margin: 0; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; }
  code { font-family: var(--font-mono); font-size: 12px; }
  ul { display: flex; flex-direction: column; gap: 8px; margin: 10px 2px 0; padding: 0; list-style: none; }
  li { display: flex; flex-direction: column; font-size: 13px; line-height: 1.6; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .by { margin-top: -10px; }
</style>
