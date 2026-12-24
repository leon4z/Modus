<script>
  // Purpose: One kind of content: what works, what does not and why, and what cannot be checked.
  import { ChevronRight } from "lucide-svelte";
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import ContextRow from "./ContextRow.svelte";
  import { formatTokens, groupBySource, splitItems, totalTokens } from "../domain/agentContext.js";

  /**
   * @type {{
   *   kind: "rules" | "skills" | "mcp", items: any[], unknown: any[], agent: string, projectName: string,
   *   hidesBuiltin?: boolean, listFull?: boolean, expandAll?: boolean, onOpen: (kind: string, item: any) => (() => void) | null,
   *   actionFor?: (item: any) => { label: string, run: () => void } | null, onPlugin?: ((plugin: string) => void) | null,
   * }}
   */
  let {
    kind, items, unknown, agent, projectName, hidesBuiltin = false, listFull = false, expandAll = false, onOpen,
    actionFor = () => null, onPlugin = null,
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
    return expanded[key] ?? expandAll;
  }

  let summary = $derived.by(() => {
    const count = split.usable.length;
    const tokens = totalTokens(split.usable);
    const parts = [$t(`agents.${kind}.count`, { count })];
    if (tokens) parts.push($t("agents.tokens", { count: formatTokens(tokens) }));
    return parts.join(" · ") + (kind === "skills" && hidesBuiltin && count ? $t("agents.skills.without_builtin") : "");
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
    return $t(`agents.group.${group.origin}`, { count: group.items.length, plugin: group.plugin, project: projectName, agent });
  }
</script>

<section>
  <h3>{$t(`agents.${kind}.title`)} <span>{summary}</span></h3>
  {#if listFull}<p class="full">{$t("agents.skills.list_full", { agent })}</p>{/if}
  {#if items.length || unknown.length}
    <div class="item-list">
      {#if kind === "skills"}
        {#each groups as group (group.key)}
          <div class="group">
            <button type="button" aria-expanded={isOpen(group.key)} onclick={() => toggle(group.key)}>
              <ChevronRight size={14} strokeWidth={1.8} />{groupTitle(group)}
            </button>
            {#if group.plugin && onPlugin}
              <Tooltip label={$t("agents.plugin.show", { name: group.plugin })} placement="left">
                <button type="button" class="tag" onclick={() => onPlugin?.(group.plugin)}>{$t("agents.origin.plugin")}</button>
              </Tooltip>
            {/if}
            {#if group.tokens}<span class="tokens">{$t("agents.tokens_short", { count: formatTokens(group.tokens) })}</span>{/if}
          </div>
          {#if isOpen(group.key)}
            {#each group.items as item (item.path)}
              <ContextRow {item} {agent} detail={usableDetail(item)} nested showOrigin={false} showTokens onOpen={onOpen(kind, item)} />
            {/each}
          {/if}
        {/each}
      {:else}
        {#each split.usable as item (`${item.path}:${item.name}`)}
          <ContextRow {item} {agent} detail={usableDetail(item)} showTokens={kind === "rules"} onOpen={onOpen(kind, item)} {onPlugin} />
        {/each}
      {/if}
      {#if split.blocked.length}
        <div class="group">
          <button type="button" aria-expanded={isOpen("blocked")} onclick={() => toggle("blocked")}>
            <ChevronRight size={14} strokeWidth={1.8} />{$t("agents.blocked", { count: split.blocked.length })}
          </button>
        </div>
        {#if isOpen("blocked")}
          {#each split.blocked as item, index (index)}
            <ContextRow {item} {agent} detail={blockedDetail(item)} nested action={actionFor(item)} />
          {/each}
        {/if}
      {/if}
      {#each unknown as source (`${source.reason}:${source.path || ""}`)}
        <div class="unknown">
          <div>
            <span>{$t(`agents.unknown.${source.reason}`, { agent, count: source.count, path: formatPath(source.path || "") })}</span>
            <small>{$t(`agents.unknown.${source.reason}_hint`, { agent, count: source.count })}</small>
          </div>
          <span class="tag">{$t("agents.unknown.tag")}</span>
          {#if source.path}<FileLocationMenu path={source.path} />{/if}
        </div>
      {/each}
    </div>
  {:else}
    <p class="none">{$t(`agents.${kind}.none`)}</p>
  {/if}
</section>

<style>
  section { margin-bottom: 20px; }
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
  .unknown { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 8px 14px; box-sizing: border-box; }
  .unknown > div { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; font-size: 13px; }
  .unknown small { font-size: 11px; color: var(--color-text-muted); }
  .tag { flex: none; padding: 2px 8px; border: 0; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font: inherit; font-size: 11px; white-space: nowrap; }
  button.tag { cursor: pointer; }
  button.tag:hover { background: var(--bg-active); color: var(--color-text-main); }
  @media (prefers-reduced-motion: reduce) { .group > button :global(svg) { transition: none; } }
</style>
