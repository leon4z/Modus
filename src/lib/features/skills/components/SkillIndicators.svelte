<script>
  import { Layers, Blocks, Share2, Link2, HardDrive, FileDiff, CircleAlert, CircleHelp, CircleMinus } from "lucide-svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { t } from "$lib/shared/i18n/index.js";

  /** @type {{view?: string, info?: ReturnType<typeof import("../domain/skillDomain.js").skillSummary>, mode?: string, shared?: boolean}} */
  let { view = "manage", info, mode = "", shared = false } = $props();

  /** @type {Record<string, typeof HardDrive>} */
  const icons = { direct: Share2, link: Link2, local: HardDrive, different: FileDiff, broken: CircleAlert, unknown: CircleHelp, missing: CircleMinus };
  let modes = $derived.by(() => {
    if (mode) return [mode];
    if (view !== "tool") return [];
    if (!info?.modes.size && shared) return ["direct"];
    return ["local", "link", "direct"].filter(key => info?.modes.has(key));
  });
  let hint = $derived.by(() => {
    const lines = [];
    if (info && view === "overview") lines.push($t("skills.ui.summary", { sources: info.count, count: info.available }));
    if (info && view === "common") lines.push(info.used ? $t("skills.ui.usage", { count: info.used, direct: info.readers, links: info.links }) : $t("skills.ui.unused"));
    for (const key of modes) lines.push($t("skills.ui." + key), $t("skills.hint." + key));

    if (info?.different && view !== "common") lines.push($t("skills.ui.different"));
    return lines.join("\n");
  });
</script>

{#if hint}
  <Tooltip class="skill-tip" label={hint} placement={view === "manage" || view === "marker" ? "right" : "left"} maxWidth="320px">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (Standalone status tips need keyboard focus. Cards use their parent button.) -->
    <span class="indicators" class:tool={view === "tool"} role="img" aria-label={view === "tool" ? modes.map(key => $t("skills.ui." + key)).join(" · ") : hint} tabindex={view === "manage" ? 0 : undefined}>
      {#if info && view === "overview"}
        <span class="count"><Layers size={14} color="var(--skill-violet)"/><span>{info.count}</span></span>
        <span class="count"><Blocks size={14} color="var(--skill-blue)"/><span>{info.available}</span></span>
      {:else if info && view === "common"}
        <span class="count"><Blocks size={14} color="var(--skill-blue)"/><span>{info.used}</span></span>
      {/if}
      {#each modes as key}
        {@const Icon = icons[key]}
        <span data-mode={key} class:warning={key === "broken" || key === "unknown"}><Icon size={15}/></span>
      {/each}
    </span>
  </Tooltip>
{/if}

<style>
  .indicators, .indicators span { display: inline-flex; align-items: center; gap: 5px; }
  .indicators { gap: 12px; min-height: 20px; color: var(--color-text-muted); font-size: 11px; font-variant-numeric: tabular-nums; border-radius: 4px; }
  .indicators .count > span { min-width: 2ch; justify-content: flex-end; }
  .indicators.tool { justify-content: flex-end; gap: 10px; }
  [data-mode="local"] { color: var(--skill-violet); }
  [data-mode="link"] { color: var(--skill-blue); }
  [data-mode="direct"] { color: var(--skill-green); }
  [data-mode="different"] { color: var(--skill-orange); }
  .warning { color: var(--skill-red); }
</style>
