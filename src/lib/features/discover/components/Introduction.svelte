<script>
  // Purpose: What a maker wrote about a server or plugin, translated on request.
  import { Languages } from "lucide-svelte";
  import { onMount } from "svelte";
  import { refreshTranslationProviderState, translationErrorKey, translationProviderState } from "$lib/features/settings/index.js";
  import { translateText, translationTargetFor } from "$lib/features/skills/index.js";
  import { locale, t } from "$lib/shared/i18n/index.js";

  /** @type {{ text: string }} */
  let { text } = $props();

  let translation = $state("");
  let translating = $state(false);
  let error = $state("");

  // Only offered when it leads to the language of the interface.
  let useful = $derived($translationProviderState.enabled === true && ($locale === "zh") === (translationTargetFor(text) === "zh-CN"));

  onMount(() => void refreshTranslationProviderState().catch(() => {}));

  async function translate() {
    translating = true;
    error = "";
    try {
      translation = await translateText(text);
    } catch (cause) {
      error = $t(translationErrorKey(cause) || "skills.viewer.translation_failed", { err: cause });
    } finally {
      translating = false;
    }
  }
</script>

<p>{translation || text}</p>
{#if error}<p class="problem" role="alert">{error}</p>{/if}
{#if translation}
  <button type="button" class="file-viewer-btn" onclick={() => (translation = "")}>{$t("skills.viewer.translation_back")}</button>
{:else if useful}
  <button type="button" class="file-viewer-btn" disabled={translating} aria-busy={translating} onclick={translate}>
    <Languages size={14} strokeWidth={1.8} />{$t(translating ? "skills.viewer.translating" : "discover.translate")}
  </button>
{/if}

<style>
  p { margin: 0 0 8px; font-size: 13px; line-height: 1.7; }
  .problem { font-size: 12px; color: var(--color-danger); }
  button { margin-bottom: 16px; }
</style>
