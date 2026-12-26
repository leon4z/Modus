<script>
  // Purpose: One row per agent. A number opens its page, the rest of the row opens the agent.
  import { ChevronRight } from "lucide-svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { MAIN_COUNTS, MORE_COUNTS, placeOf } from "../domain/agentCounts.js";

  /** @type {{ tools: any[], problems: Record<string, number>, hasPage: (toolId: string) => boolean, onOpen: (toolId: string, view: string, section?: string) => void }} */
  let { tools, problems, hasPage, onOpen } = $props();

  const COLUMNS = [...MAIN_COUNTS.map((count) => ({ ...count, main: true })), ...MORE_COUNTS.map((count) => ({ ...count, main: false }))];
</script>

<div class="item-list">
  <table>
    <thead>
      <tr>
        <th scope="col">{$t("home.agent_name")}</th>
        {#each COLUMNS as column (column.field)}<th scope="col" class="number">{$t(column.label)}</th>{/each}
        <td class="end"></td>
      </tr>
    </thead>
    <tbody>
      {#each tools as tool (tool.tool_id)}
        {@const opens = hasPage(tool.tool_id)}
        <tr class:opens>
          <th scope="row">
            <div class="agent">
              <ToolIcon toolId={tool.tool_id} size={24} />
              {#if opens}
                <button type="button" class="name" onclick={() => onOpen(tool.tool_id, "agents")}>{tool.tool_name}</button>
              {:else}
                <span class="name">{tool.tool_name}</span>
              {/if}
              {#if problems[tool.tool_id]}<span class="problems">{$t("home.agent_problems", { count: problems[tool.tool_id] })}</span>{/if}
            </div>
          </th>
          {#each COLUMNS as column (column.field)}
            {@const count = tool[column.field]}
            <td class="number">
              {#if count}
                <button
                  type="button" class="count" class:main={column.main} aria-label={`${tool.tool_name}: ${$t(column.label)} ${count}`}
                  onclick={() => onOpen(tool.tool_id, ...placeOf(column, tool.tool_id))}
                >{count}</button>
              {:else}
                <span class="count zero" aria-label="0">–</span>
              {/if}
            </td>
          {/each}
          <td class="end">{#if opens}<ChevronRight size={14} strokeWidth={1.8} aria-hidden="true" />{/if}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .item-list { padding: 0 6px 6px; }
  table { width: 100%; border-collapse: separate; border-spacing: 0; font-size: 13px; }
  thead th { height: 36px; color: var(--color-text-muted); font-size: 11px; font-weight: 500; }
  th { padding: 0 0 0 10px; font-weight: 400; text-align: left; }
  .number { width: 62px; padding: 0 4px 0 0; text-align: center; }
  .end { width: 28px; padding: 0 10px 0 0; color: var(--color-text-muted); }
  .end > :global(svg) { display: block; margin-left: auto; opacity: 0; transition: opacity 0.12s ease; }
  tbody tr { position: relative; }
  tbody th, tbody td { height: 46px; }
  /* Alternating rows guide the eye across seven columns without drawing a grid. */
  tbody tr:nth-child(odd) > * { background: var(--bg-subtle); }
  tbody tr > :first-child { border-radius: 9px 0 0 9px; }
  tbody tr > :last-child { border-radius: 0 9px 9px 0; }
  tbody tr.opens:hover > * { background: var(--bg-active); }
  tbody tr.opens:hover .end > :global(svg) { opacity: 0.7; }
  .agent { display: flex; align-items: center; gap: 11px; min-width: 0; }
  .name { padding: 0; border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-weight: 600; text-align: left; white-space: nowrap; }
  button.name { cursor: pointer; }
  button.name::after { content: ""; position: absolute; inset: 0; border-radius: 9px; }
  button.name:focus-visible { outline: none; }
  button.name:focus-visible::after { box-shadow: var(--focus-ring); }
  .problems { padding: 2px 8px; border-radius: 999px; background: color-mix(in srgb, var(--color-warning) 12%, transparent); color: var(--color-warning); font-size: 11px; white-space: nowrap; }
  .count {
    position: relative; z-index: 1; display: inline-block; min-width: 38px; padding: 4px 8px; box-sizing: border-box; border: 0;
    border-radius: 7px; background: transparent; color: var(--color-text-muted); font: inherit; font-variant-numeric: tabular-nums; text-align: center;
  }
  .count.main { color: var(--color-text-main); font-weight: 600; }
  button.count { cursor: pointer; }
  button.count:hover { background: var(--bg-active); color: var(--color-text-main); }
  .zero { opacity: 0.4; pointer-events: none; }
  @media (prefers-reduced-motion: reduce) { .end > :global(svg) { transition: none; } }
</style>
