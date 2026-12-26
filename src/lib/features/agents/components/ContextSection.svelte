<script>
  // Purpose: One kind of content: what works, what does not and why, and what cannot be checked.
  // What plugins bring counts here and is listed with the plugin.
  import { ChevronRight } from "lucide-svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import ContextRow from "./ContextRow.svelte";
  import UnknownRow from "./UnknownRow.svelte";
  import { formatTokens, groupBySource, splitItems, totalTokens } from "../domain/agentContext.js";

  /**
   * @type {{
   *   kind: "rules" | "skills" | "mcp", items: any[], fromPlugins?: any[], unknown: any[], agent: string, projectName: string,
   *   hidesBuiltin?: boolean, listFull?: boolean, onOpen: (kind: string, item: any) => (() => void) | null,
   *   actionFor?: (item: any) => { label: string, run: () => void } | null,
   *   compareFor?: (item: any) => (() => void) | null,
   * }}
   */
  let {
    kind, items, fromPlugins = [], unknown, agent, projectName, hidesBuiltin = false, listFull = false, onOpen,
    actionFor = () => null, compareFor = () => null,
  } = $props();

  let split = $derived(splitItems(items));
  let groups = $derived(kind === "skills" ? groupBySource(split.usable) : []);
  let expanded = $state(/** @type {Record<string, boolean>} */ ({}));

  /** @param {string} key */
  function toggle(key) {
    expanded[key] = !isOpen(key);
  }

  /** @param {string} key */
  function isOpen(key) {
    return expanded[key] ?? false;
  }

  let summary = $derived.by(() => {
    const plugged = splitItems(fromPlugins).usable;
    const count = split.usable.length + plugged.length;
    const tokens = totalTokens(split.usable) + totalTokens(plugged);
    const parts = [$t(`agents.${kind}.count`, { count })];
    if (tokens) parts.push($t("agents.tokens", { count: formatTokens(tokens) }));
    if (plugged.length) parts.push(split.usable.length ? $t("agents.from_plugins", { count: plugged.length }) : $t("agents.all_from_plugins"));
    if (kind === "skills" && hidesBuiltin && count) parts.push($t("agents.skills.without_builtin"));
    return parts.join(" · ");
  });

  /** @param {any} item */
  function folder(item) {
    return formatPath(item.path.slice(0, item.path.lastIndexOf("/")));
  }

  /** @param {any} item */
  function usableDetail(item) {
    if (kind === "skills") return item.description;
    if (kind === "rules") return folder(item);
    return item.plugin ? $t("agents.mcp.from_plugin", { name: item.plugin }) : formatPath(item.path);
  }

  /** @param {any} item */
  function blockedDetail(item) {
    return `${$t(`agents.reason.${item.reason}`, { agent })} · ${folder(item)}`;
  }

  /** @param {any} group */
  function groupTitle(group) {
    return $t(`agents.group.${group.origin}`, { plugin: group.plugin, project: projectName });
  }
</script>

<section data-section={kind}>
  <h3>{$t(`agents.${kind}.title`)} <span>{summary}</span></h3>
  {#if listFull}<p class="full">{$t("agents.skills.list_full", { agent })}</p>{/if}
  {#if items.length || unknown.length}
    <div class="item-list">
      {#if kind === "skills"}
        {#each groups as group (group.key)}
          {@const versions = group.items.filter(compareFor).length}
          <div class="group">
            <button type="button" aria-expanded={isOpen(group.key)} onclick={() => toggle(group.key)}>
              <ChevronRight size={14} strokeWidth={1.8} />{groupTitle(group)} <span class="count">{group.items.length}{versions ? ` · ${$t("agents.versions.count", { count: versions })}` : ""}</span>
            </button>
            {#if group.tokens}<span class="tokens">{$t("agents.tokens_short", { count: formatTokens(group.tokens) })}</span>{/if}
          </div>
          {#if isOpen(group.key)}
            {#each group.items as item (item.path)}
              <ContextRow {item} {agent} detail={usableDetail(item)} nested showOrigin={false} showTokens onOpen={onOpen(kind, item)} onCompare={compareFor(item)} />
            {/each}
          {/if}
        {/each}
      {:else}
        {#each split.usable as item (`${item.path}:${item.name}`)}
          <ContextRow {item} {agent} detail={usableDetail(item)} showTokens={kind === "rules"} onOpen={onOpen(kind, item)} />
        {/each}
      {/if}
      {#if split.blocked.length}
        <div class="group">
          <button type="button" aria-expanded={isOpen("blocked")} onclick={() => toggle("blocked")}>
            <ChevronRight size={14} strokeWidth={1.8} />{$t("agents.blocked")} <span class="count">{split.blocked.length}</span>
          </button>
        </div>
        {#if isOpen("blocked")}
          {#each split.blocked as item, index (index)}
            <ContextRow {item} {agent} detail={blockedDetail(item)} nested onOpen={onOpen(kind, item)} action={actionFor(item)} />
          {/each}
        {/if}
      {/if}
      {#each unknown as source (`${source.reason}:${source.path || ""}`)}
        <UnknownRow {source} {agent} />
      {/each}
    </div>
  {:else if !fromPlugins.length}
    <p class="none">{$t(`agents.${kind}.none`)}</p>
  {/if}
</section>

<style>
  section { margin-bottom: 20px; scroll-margin-top: 16px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .full { margin: 0 2px 8px; font-size: 12px; color: var(--color-warning); }
  .none { margin: 0 2px; font-size: 12px; color: var(--color-text-muted); }
  .group { display: flex; align-items: center; gap: 10px; min-height: 44px; padding-right: 54px; }
  .group:hover { background: var(--bg-hover); }
  .group > button {
    flex: 1; min-width: 0; align-self: stretch; display: flex; align-items: center; gap: 8px; padding: 0 0 0 10px;
    border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 13px; text-align: left; cursor: pointer;
  }
  .group > button :global(svg) { flex: none; color: var(--color-text-muted); transition: transform 0.15s ease; }
  .group > button[aria-expanded="true"] :global(svg) { transform: rotate(90deg); }
  .tokens { min-width: 56px; text-align: right; font-size: 11px; color: var(--color-text-muted); font-variant-numeric: tabular-nums; }
  .count { color: var(--color-text-muted); font-size: 12px; font-variant-numeric: tabular-nums; }
  @media (prefers-reduced-motion: reduce) { .group > button :global(svg) { transition: none; } }
</style>
