<script>
  // Purpose: List problems with a way to each fix. Shows nothing when there are none.
  import { ChevronRight, TriangleAlert } from "lucide-svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { groupProblems } from "../domain/attention.js";

  /**
   * `single` is for a page about one agent, where naming the agents involved adds nothing.
   * `member` names the member that has the problem, where the page is about its agent.
   * @type {{ problems: any[], toolName: (id: string) => string, single?: boolean, member?: (problem: any) => string, onOpen: (problem: any) => void, onIgnore: (problem: any) => void }}
   */
  let { problems, toolName, single = false, member = () => "", onOpen, onIgnore } = $props();

  const IGNORABLE = ["different_copies", "hooks", "plugin_missing"];

  let groups = $derived(groupProblems(problems));
  let expanded = $state(/** @type {Record<string, boolean>} */ ({}));

  // Long lists of names push everything else away, so more than two become a number.
  /** @param {string[]} toolIds */
  function agents(toolIds) {
    return toolIds.length > 2
      ? $t("home.agent_count", { count: toolIds.length })
      : toolIds.map(toolName).join($t("home.problem.separator"));
  }

  /** @param {any} problem */
  function subject(problem) {
    return problem.name || agents(problem.toolIds);
  }

  /** The page already says which agent it is. @param {any} problem */
  function named(problem) {
    return single && Boolean(problem.hooks);
  }

  /** @param {any} problem */
  function hookDetail({ hooks }) {
    if (hooks.length > 1) return $t("home.problem.hooks_detail", { count: hooks.length });
    return $t(`agents.reason.${hooks[0].reason}`, { path: formatPath(hooks[0].missing || "") });
  }

  /** @param {any} problem */
  function detail(problem) {
    return [member(problem), what(problem)].filter(Boolean).join(" · ");
  }

  /** @param {any} problem */
  function what(problem) {
    if (problem.kind === "hooks") return hookDetail(problem);
    if (single && problem.kind === "plugin_missing") return formatPath(problem.path);
    if (single && ["broken_link", "rules"].includes(problem.kind)) return "";
    const key = problem.toolIds.length ? `home.problem.${problem.kind}_detail` : "home.problem.shared_detail";
    const versions = problem.count ? [$t("home.versions", { count: problem.count })] : [];
    return [...versions, $t(key, { agents: agents(problem.toolIds), path: formatPath(problem.path || "") })].join(" · ");
  }
</script>

{#snippet actions(/** @type {any} */ problem)}
  {#if IGNORABLE.includes(problem.kind)}
    <button type="button" class="ignore" aria-label={$t("home.action_for", { action: $t("home.action.ignore"), name: subject(problem) })} onclick={() => onIgnore(problem)}>{$t("home.action.ignore")}</button>
  {/if}
  <button
    type="button" class="file-viewer-btn"
    aria-label={problem.name || problem.hooks ? $t("home.action_for", { action: $t(`home.action.${problem.kind}`), name: subject(problem) }) : undefined}
    onclick={() => onOpen(problem)}
  >{$t(`home.action.${problem.kind}`)}</button>
{/snippet}

{#if problems.length}
  <section aria-labelledby="home-problems">
    <h3 id="home-problems">{$t("home.problems")} <span>{problems.length}</span></h3>
    <div class="item-list">
      {#each groups as group (group.problems[0].key)}
        {@const [first] = group.problems}
        {#if group.problems.length > 1}
          <button type="button" class="problem toggle" aria-expanded={Boolean(expanded[group.kind])} onclick={() => (expanded[group.kind] = !expanded[group.kind])}>
            <TriangleAlert size={15} strokeWidth={1.8} />
            <span class="text">{$t(`home.group.${group.kind}`, { count: group.problems.length })}</span>
            <ChevronRight size={14} strokeWidth={1.8} class="chevron" />
          </button>
          {#if expanded[group.kind]}
            {#each group.problems as problem (problem.key)}
              <div class="problem nested">
                <div class="text"><span>{subject(problem)}</span> <small>{detail(problem)}</small></div>
                {@render actions(problem)}
              </div>
            {/each}
          {/if}
        {:else}
          <div class="problem">
            <TriangleAlert size={15} strokeWidth={1.8} />
            <div class="text">
              <span>{group.grouped && !named(first) ? $t(`home.group.${group.kind}`, { count: 1 }) : $t(`home.problem.${group.kind}`, { agents: agents(first.toolIds) })}</span>
              <small>{group.grouped && !named(first) ? [subject(first), detail(first)].filter(Boolean).join(" · ") : detail(first)}</small>
            </div>
            {@render actions(first)}
          </div>
        {/if}
      {/each}
    </div>
  </section>
{/if}

<style>
  section { margin-bottom: 20px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .problem { display: flex; align-items: center; gap: 10px; min-height: 42px; padding: 6px 14px; box-sizing: border-box; }
  .problem > :global(svg) { flex: none; color: var(--color-warning); }
  .toggle { width: 100%; border: 0; background: transparent; color: var(--color-text-main); font: inherit; text-align: left; cursor: pointer; }
  .toggle:hover { background: var(--bg-hover); }
  .toggle > :global(.chevron) { color: var(--color-text-muted); transition: transform 0.15s ease; }
  .toggle[aria-expanded="true"] > :global(.chevron) { transform: rotate(90deg); }
  .nested { padding-left: 39px; }
  .text { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .text small { margin-left: 8px; font-size: 12px; color: var(--color-text-muted); }
  .ignore { padding: 0 8px; min-height: 28px; border: 0; border-radius: 8px; background: transparent; color: var(--color-text-muted); font: inherit; font-size: 12px; cursor: pointer; }
  .ignore:hover { background: var(--bg-hover); color: var(--color-text-main); }
  @media (prefers-reduced-motion: reduce) { .toggle > :global(.chevron) { transition: none; } }
</style>
