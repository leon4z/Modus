<script>
  // Purpose: One kind of content: what works, what does not and why, and what cannot be checked.
  // What plugins bring counts here and is listed with the plugin.
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import ContextRow from "./ContextRow.svelte";
  import FoldedRows from "./FoldedRows.svelte";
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
      {#each split.broken as item, index (index)}
        <ContextRow {item} {agent} detail={folder(item)} onOpen={onOpen(kind, item)} action={actionFor(item)} />
      {/each}
      {#if kind === "skills"}
        {#each groups as group (group.key)}
          {@const versions = group.items.filter(compareFor).length}
          <FoldedRows
            title={groupTitle(group)} detail={`${group.items.length}${versions ? ` · ${$t("agents.versions.count", { count: versions })}` : ""}`}
            end={group.tokens ? $t("agents.tokens_short", { count: formatTokens(group.tokens) }) : ""}
          >
            {#each group.items as item (item.path)}
              <ContextRow {item} {agent} detail={usableDetail(item)} nested showOrigin={false} showTokens onOpen={onOpen(kind, item)} onCompare={compareFor(item)} />
            {/each}
          </FoldedRows>
        {/each}
      {:else}
        {#each split.usable as item (`${item.path}:${item.name}`)}
          <ContextRow {item} {agent} detail={usableDetail(item)} showTokens={kind === "rules"} onOpen={onOpen(kind, item)} />
        {/each}
      {/if}
      {#if split.blocked.length}
        <FoldedRows title={$t("agents.blocked")} detail={split.blocked.length}>
          {#each split.blocked as item, index (index)}
            <ContextRow {item} {agent} detail={kind === "mcp" ? formatPath(item.path) : folder(item)} nested onOpen={onOpen(kind, item)} action={actionFor(item)} />
          {/each}
        </FoldedRows>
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
</style>
