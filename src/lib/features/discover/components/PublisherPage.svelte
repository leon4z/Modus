<script>
  // Purpose: Everything one person or organization publishes, on one page.
  import { ArrowLeft, ExternalLink } from "lucide-svelte";
  import { locale, t } from "$lib/shared/i18n/index.js";
  import CatalogCards from "./CatalogCards.svelte";
  import KitDialog from "./KitDialog.svelte";
  import Notice from "./Notice.svelte";
  import LetterMark from "$lib/shared/components/LetterMark.svelte";
  import { skillRow } from "../domain/catalog.js";
  import { openInBrowser } from "../domain/openInBrowser.js";
  import { publisherServers, publisherSkills } from "../domain/publishers.js";
  import { serverRow } from "../domain/serverCatalog.js";

  /** @type {{ publisher: import("../domain/publishers.js").Publisher, skills: any, servers: any, plugins: any, onLeave: () => void, onBrowse: (address: string) => void }} */
  let { publisher, skills, servers, plugins, onLeave, onBrowse } = $props();

  let skillRows = $derived(publisherSkills(publisher).map((skill) => skillRow(skill, $locale)));
  let serverRows = $derived(publisherServers(publisher).map((server) => serverRow(server, $locale)));
  let found = $derived(plugins ? Object.entries(publisher.plugins).map(([agent, names]) => plugins.find(agent, names)) : []);
  let pluginRows = $derived(found.flatMap((one) => one.rows));
  let pluginErrors = $derived(found.map((one) => one.error).filter(Boolean));
  let kitRows = $derived(publisher.kits.map((kit) => ({ ...kit, id: kit.name, by: kit.repo, text: $locale === "zh" ? kit.zh : kit.en, category: "" })));

  /** @type {any} */
  let kit = $state.raw(null);

  /** @param {any} row */
  function openKit(row) {
    kit = row;
  }
</script>

<button type="button" class="back" onclick={onLeave}><ArrowLeft size={14} strokeWidth={1.8} />{$t("discover.back")}</button>

<header>
  <LetterMark name={publisher.name} seed={publisher.id} size={56} round={publisher.kind === "person"} />
  <div class="about">
    <h3>{publisher.name}</h3>
    <span class="muted">{$t(`discover.publisher.one_${publisher.kind}`)} · {publisher.handle}</span>
    <p>{$locale === "zh" ? publisher.zh : publisher.en}</p>
  </div>
  <div class="links">
    {#if publisher.website}
      <button type="button" class="file-viewer-btn" onclick={() => openInBrowser(publisher.website)}><ExternalLink size={14} strokeWidth={1.8} />{publisher.website.startsWith("https://x.com/") ? "X" : $t("discover.publisher.website")}</button>
    {/if}
    <button type="button" class="file-viewer-btn" onclick={() => openInBrowser(`https://github.com/${publisher.github}`)}><ExternalLink size={14} strokeWidth={1.8} />GitHub</button>
  </div>
</header>

{#if skillRows.length && skills}
  <section aria-label={$t("discover.tab.skills")}>
    <div class="title">
      <h4>{$t("discover.tab.skills")}</h4>
      {#if publisher.browse}<button type="button" class="file-viewer-btn" onclick={() => onBrowse(publisher.browse)}>{$t("discover.publisher.browse")}</button>{/if}
    </div>
    <CatalogCards rows={skillRows} tagOf={skills.tagOf} onView={skills.view} onAction={skills.startAdding} />
  </section>
{/if}

{#if serverRows.length && servers}
  <section aria-label={$t("discover.tab.servers")}>
    <div class="title"><h4>{$t("discover.tab.servers")}</h4></div>
    <CatalogCards rows={serverRows} tagOf={servers.tagOf} onView={servers.view} onAction={servers.startAdding} />
  </section>
{/if}

{#if pluginRows.length || pluginErrors.length || found.some((one) => one.loading)}
  <section aria-label={$t("discover.tab.plugins")}>
    <div class="title"><h4>{$t("discover.tab.plugins")}</h4></div>
    {#if publisher.overlap && pluginRows.length}<Notice>{$t("discover.publisher.overlap")}</Notice>{/if}
    <CatalogCards rows={pluginRows} tagOf={plugins.tagOf} actionOf={plugins.actionOf} onView={plugins.view} onAction={plugins.startChanging} />
    {#each pluginErrors as error (error)}<p class="muted">{error}</p>{/each}
    {#if !pluginRows.length && !pluginErrors.length}<p class="muted">{$t("discover.plugin.loading")}</p>{/if}
  </section>
{/if}

{#if kitRows.length}
  <section aria-label={$t("discover.publisher.kits")}>
    <div class="title"><h4>{$t("discover.publisher.kits")}</h4></div>
    <CatalogCards
      rows={kitRows} tagOf={() => $t("discover.publisher.kit_hint")} onView={openKit} onAction={openKit}
      actionOf={(row) => ({ label: $t("discover.publisher.kit_open"), title: $t("discover.publisher.kit_open_named", { name: row.name }) })}
    />
  </section>
{/if}

{#if kit}<KitDialog {kit} publisher={publisher.name} onClose={() => (kit = null)} />{/if}

<style>
  .back { display: inline-flex; align-items: center; gap: 6px; margin: 0 0 14px; padding: 4px 8px 4px 2px; border: 0; background: transparent; color: var(--color-text-muted); font: inherit; font-size: 12px; cursor: pointer; }
  .back:hover { color: var(--color-text-main); }
  header { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 16px; margin: 0 2px 24px; }
  .about { flex: 1; min-width: 220px; }
  h3 { margin: 0; font-size: 18px; font-weight: 600; line-height: 1.4; }
  .about p { margin: 6px 0 0; font-size: 13px; line-height: 1.6; }
  .links { display: flex; gap: 8px; }
  .muted { font-size: 12px; color: var(--color-text-muted); }
  section { margin-bottom: 24px; }
  .title { display: flex; align-items: center; justify-content: space-between; min-height: 28px; margin: 0 2px 8px; }
  h4 { margin: 0; font-size: 13px; font-weight: 600; }
</style>
