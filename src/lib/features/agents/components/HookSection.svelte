<script>
  // Purpose: List the commands an agent runs by itself. Those of plugins are listed with the plugin.
  import { t } from "$lib/shared/i18n/index.js";
  import HookRow from "./HookRow.svelte";
  import UnknownRow from "./UnknownRow.svelte";
  import { isHookProblem, sortHooks } from "../domain/agentContext.js";

  /** @type {{ hooks: any[], fromPlugins?: any[], unknown: any[], agent: string, onOpen: (kind: string, item: any) => (() => void) | null }} */
  let { hooks, onOpen, fromPlugins = [], unknown, agent } = $props();

  let rows = $derived(sortHooks(hooks));
  let summary = $derived.by(() => {
    const all = [...hooks, ...fromPlugins];
    if (!all.length) return "";
    /** @param {any[]} items */
    const usable = (items) => items.filter((hook) => hook.state !== "blocked").length;
    const problems = all.filter(isHookProblem).length;
    const parts = [$t("agents.hooks.count", { count: usable(all) })];
    const shared = usable(fromPlugins);
    if (shared) parts.push(usable(hooks) ? $t("agents.from_plugins", { count: shared }) : $t("agents.all_from_plugins"));
    if (problems) parts.push($t("agents.hooks.problems", { count: problems }));
    return parts.join(" · ");
  });
</script>

<section data-section="hooks">
  <h3>{$t("agents.hooks.title")} <span>{summary}</span></h3>
  {#if rows.length || unknown.length}
    <div class="item-list">
      {#each rows as hook, index (index)}<HookRow {hook} {agent} onOpen={() => onOpen("hooks", hook)?.()} />{/each}
      {#each unknown as source (`${source.reason}:${source.path || ""}`)}<UnknownRow {source} {agent} />{/each}
    </div>
  {:else if !fromPlugins.length}
    <p class="none">{$t("agents.hooks.none")}</p>
  {/if}
</section>

<style>
  section { margin-bottom: 20px; scroll-margin-top: 16px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .none { margin: 0 2px; font-size: 12px; color: var(--color-text-muted); }
</style>
