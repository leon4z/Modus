<script>
  // Purpose: One card per agent. A number opens its page, the rest of the card opens the agent.
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { MAIN_COUNTS, MORE_COUNTS, placeOf } from "../domain/agentCounts.js";

  /** @type {{ tools: any[], problems: Record<string, number>, hasPage: (toolId: string) => boolean, onOpen: (toolId: string, view: string, section?: string) => void }} */
  let { tools, problems, hasPage, onOpen } = $props();
</script>

<ul class="cards">
  {#each tools as tool (tool.tool_id)}
    {@const opens = hasPage(tool.tool_id)}
    {@const more = MORE_COUNTS.filter((count) => tool[count.field])}
    <li class="card" class:opens>
      <div class="head">
        <ToolIcon toolId={tool.tool_id} size={28} />
        {#if opens}
          <button type="button" class="name" onclick={() => onOpen(tool.tool_id, "agents")}>{tool.tool_name}</button>
        {:else}
          <span class="name">{tool.tool_name}</span>
        {/if}
        {#if problems[tool.tool_id]}<span class="problems">{$t("home.agent_problems", { count: problems[tool.tool_id] })}</span>{/if}
      </div>
      <div class="main">
        {#each MAIN_COUNTS as count (count.field)}
          <button
            type="button" class="count" disabled={!tool[count.field]} aria-label={`${tool.tool_name}: ${$t(count.label)} ${tool[count.field] || 0}`}
            onclick={() => onOpen(tool.tool_id, ...placeOf(count, tool.tool_id))}
          ><strong>{tool[count.field] || 0}</strong><span>{$t(count.label)}</span></button>
        {/each}
      </div>
      <div class="more">
        {#each more as count (count.field)}
          <button
            type="button" aria-label={`${tool.tool_name}: ${$t(count.label)} ${tool[count.field]}`}
            onclick={() => onOpen(tool.tool_id, ...placeOf(count, tool.tool_id))}
          >{$t(count.label)} {tool[count.field]}</button>
        {/each}
      </div>
    </li>
  {/each}
</ul>

<style>
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(236px, 1fr)); gap: 12px; margin: 0; padding: 0; list-style: none; }
  .card { position: relative; display: flex; flex-direction: column; gap: 10px; padding: 14px 14px 10px; border-radius: var(--radius-panel); background: var(--bg-group); }
  .card::before { content: ""; position: absolute; inset: 0; border-radius: inherit; background: var(--bg-hover); opacity: 0; transition: opacity 0.12s ease; pointer-events: none; }
  .card.opens:hover::before { opacity: 1; }
  .head { display: flex; align-items: center; gap: 10px; min-height: 28px; }
  .name {
    flex: 1; min-width: 0; padding: 0; border: 0; background: transparent; color: var(--color-text-main); font: inherit; font-size: 14px;
    font-weight: 600; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  button.name { cursor: pointer; }
  button.name::after { content: ""; position: absolute; inset: 0; border-radius: var(--radius-panel); }
  button.name:focus-visible { outline: none; }
  button.name:focus-visible::after { box-shadow: var(--focus-ring); }
  .problems { flex: none; padding: 2px 8px; border-radius: 999px; background: color-mix(in srgb, var(--color-warning) 12%, transparent); color: var(--color-warning); font-size: 11px; white-space: nowrap; }
  /* Both rows share three columns, so the numbers fill cards of any width and line up. */
  .main, .more { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); margin: 0 -8px; }
  .count, .more button { position: relative; z-index: 1; border: 0; background: transparent; color: var(--color-text-muted); font: inherit; font-size: 11px; cursor: pointer; }
  .count { display: flex; flex-direction: column; align-items: flex-start; padding: 4px 8px; border-radius: 8px; }
  .count strong { color: var(--color-text-main); font-size: 20px; font-weight: 600; line-height: 1.3; font-variant-numeric: tabular-nums; }
  .count:disabled { opacity: 0.4; pointer-events: none; }
  .more { min-height: 24px; }
  .more button { padding: 3px 8px; border-radius: 6px; text-align: left; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .count:hover, .more button:hover { background: var(--bg-active); color: var(--color-text-main); }
  @media (prefers-reduced-motion: reduce) { .card::before { transition: none; } }
</style>
