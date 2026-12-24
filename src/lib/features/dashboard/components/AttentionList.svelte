<script>
  // Purpose: List problems with a way to each fix. Shows nothing when there are none.
  import { TriangleAlert } from "lucide-svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";

  /** @type {{ problems: any[], toolName: (id: string) => string, onOpen: (problem: any) => void, onIgnore: (problem: any) => void }} */
  let { problems, toolName, onOpen, onIgnore } = $props();

  /** @param {any} problem */
  function values(problem) {
    return {
      name: problem.name || "",
      count: problem.count ?? problem.toolIds.length,
      agents: problem.toolIds.map(toolName).join($t("home.problem.separator")),
      path: formatPath(problem.path || ""),
    };
  }
</script>

{#if problems.length}
  <section aria-labelledby="home-problems">
    <h3 id="home-problems">{$t("home.problems")} <span>{$t("home.problem_count", { count: problems.length })}</span></h3>
    <div class="item-list">
      {#each problems as problem (problem.key)}
        <div class="problem">
          <TriangleAlert size={15} strokeWidth={1.8} />
          <div class="text">
            <span>{$t(`home.problem.${problem.kind}`, values(problem))}</span>
            <small>{$t(problem.toolIds.length ? `home.problem.${problem.kind}_detail` : "home.problem.shared_detail", values(problem))}</small>
          </div>
          {#if problem.kind === "different_copies"}
            <button type="button" class="ignore" onclick={() => onIgnore(problem)}>{$t("home.action.ignore")}</button>
          {/if}
          <button type="button" class="file-viewer-btn" onclick={() => onOpen(problem)}>{$t(`home.action.${problem.kind}`)}</button>
        </div>
      {/each}
    </div>
  </section>
{/if}

<style>
  section { margin-bottom: 20px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .problem { display: flex; align-items: center; gap: 10px; min-height: 48px; padding: 8px 14px; box-sizing: border-box; }
  .problem > :global(svg) { flex: none; color: var(--color-warning); }
  .text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; font-size: 13px; }
  .text > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .text small { font-size: 11px; color: var(--color-text-muted); }
  .ignore { padding: 0 8px; min-height: 28px; border: 0; border-radius: 8px; background: transparent; color: var(--color-text-muted); font: inherit; font-size: 12px; cursor: pointer; }
  .ignore:hover { background: var(--bg-hover); color: var(--color-text-main); }
</style>
