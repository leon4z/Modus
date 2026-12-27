<script>
  // Purpose: Say what a kit is and how to install it. Its own installer does the work, so Modus runs nothing.
  import { Check, Copy, ExternalLink } from "lucide-svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import StepDialog from "./StepDialog.svelte";
  import { kitRequest } from "../domain/kits.js";
  import { openInBrowser } from "../domain/openInBrowser.js";

  /** @type {{ kit: import("../domain/publishers.js").Kit, publisher: string, onClose: () => void }} */
  let { kit, publisher, onClose } = $props();

  let request = $derived(kitRequest(kit, $locale));
  let copied = $state("");
  let failed = $state(false);

  /** @param {string} text */
  async function copy(text) {
    failed = false;
    try {
      await navigator.clipboard.writeText(text);
      copied = text;
    } catch {
      failed = true;
    }
  }
</script>

{#snippet block(/** @type {string} */ text, /** @type {string} */ label)}
  <div class="block">
    <pre>{text}</pre>
    <button type="button" class="file-viewer-btn" aria-label={label} onclick={() => copy(text)}>
      {#if copied === text}<Check size={14} strokeWidth={1.8} />{$t("discover.kit.copied")}{:else}<Copy size={14} strokeWidth={1.8} />{$t("discover.kit.copy")}{/if}
    </button>
  </div>
{/snippet}

<StepDialog title={kit.name} {onClose}>
  <p class="muted by">{publisher} · {kit.repo}</p>
  <p>{$locale === "zh" ? kit.zh : kit.en}</p>
  <p class="muted">{$t("discover.kit.why")}</p>
  <h4>{$t("discover.kit.ask")}</h4>
  <p class="muted">{$t("discover.kit.ask_hint")}</p>
  {@render block(request, $t("discover.kit.copy_request"))}
  {#each kit.commands || [] as way (way.agent)}
    <h4>{$t("discover.kit.by_hand", { agent: way.agent })}</h4>
    {@render block(way.lines.join("\n"), $t("discover.kit.copy_commands", { agent: way.agent }))}
  {/each}
  {#if failed}<p class="problem" role="alert">{$t("discover.kit.copy_failed")}</p>{/if}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={() => openInBrowser(kit.url)}><ExternalLink size={14} strokeWidth={1.8} />{$t("discover.kit.read")}</button>
    <button type="button" class="btn btn-primary" onclick={onClose}>{$t("discover.done")}</button>
  {/snippet}
</StepDialog>

<style>
  h4 { margin: 18px 2px 6px; font-size: 13px; font-weight: 600; }
  p { margin: 0 2px 8px; font-size: 13px; line-height: 1.6; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  .by { margin: -10px 2px 12px; }
  .problem { margin-top: 12px; font-size: 12px; color: var(--color-danger); }
  .block { display: flex; align-items: flex-start; gap: 10px; padding: 10px 10px 10px 12px; border-radius: 10px; background: var(--bg-group); }
  .block button { flex: none; }
  pre { flex: 1; min-width: 0; margin: 4px 0; font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
