<script>
  // Purpose: One row per agent. A count opens its page, the rest of the row opens the agent.
  import { ChevronRight } from "lucide-svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { t } from "$lib/shared/i18n/index.js";

  /** @type {{ tools: any[], hasPage: (toolId: string) => boolean, onOpen: (view: string, toolId: string) => void }} */
  let { tools, hasPage, onOpen } = $props();

  const COLUMNS = [
    { view: "rules", label: "dashboard.metrics.rules", field: "rule_count" },
    { view: "skills", label: "dashboard.metrics.skills", field: "skill_count" },
    { view: "mcp", label: "dashboard.metrics.mcp", field: "mcp_count" },
    { view: "config", label: "dashboard.metrics.configs", field: "config_count" },
  ];
</script>

<div class="item-list">
  <table>
    <thead>
      <tr>
        <th scope="col">{$t("home.agent_name")}</th>
        {#each COLUMNS as column (column.view)}<th scope="col" class="number">{$t(column.label)}</th>{/each}
        <td class="end"></td>
      </tr>
    </thead>
    <tbody>
      {#each tools as tool (tool.tool_id)}
        {@const opens = hasPage(tool.tool_id)}
        <tr class:opens>
          <th scope="row">
            {#if opens}
              <button type="button" class="name" onclick={() => onOpen("agents", tool.tool_id)}>
                <ToolIcon toolId={tool.tool_id} size={18} /><span>{tool.tool_name}</span>
              </button>
            {:else}
              <div class="name"><ToolIcon toolId={tool.tool_id} size={18} /><span>{tool.tool_name}</span></div>
            {/if}
          </th>
          {#each COLUMNS as column (column.view)}
            {@const count = tool[column.field]}
            <td class="number">
              {#if count}
                <button
                  type="button" class="count" aria-label={`${tool.tool_name}: ${$t(column.label)} ${count}`}
                  onclick={() => onOpen(column.view, tool.tool_id)}
                >{count}</button>
              {:else}
                <span class="count zero">0</span>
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
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  thead th { height: 32px; color: var(--color-text-muted); font-size: 11px; font-weight: 400; }
  th { padding: 0 0 0 14px; font-weight: 400; text-align: left; }
  .number { width: 72px; padding: 0 4px 0 0; text-align: right; }
  thead .number { padding-right: 12px; }
  .end { width: 32px; padding: 0 12px 0 0; text-align: right; color: var(--color-text-muted); }
  .end > :global(svg) { display: block; margin-left: auto; opacity: 0.6; }
  tbody tr { position: relative; border-top: 1px solid var(--border-color); }
  tbody tr.opens:hover { background: var(--bg-hover); }
  .name {
    display: flex; align-items: center; gap: 10px; width: 100%; height: 38px; padding: 0; border: 0;
    background: transparent; color: var(--color-text-main); font: inherit; text-align: left;
  }
  button.name { cursor: pointer; }
  button.name::after { content: ""; position: absolute; inset: 0; }
  button.name:focus-visible { outline: none; }
  button.name:focus-visible::after { border-radius: 8px; box-shadow: var(--focus-ring); }
  .count {
    position: relative; z-index: 1; display: inline-block; min-width: 32px; padding: 4px 8px; box-sizing: border-box; border: 0;
    border-radius: 6px; background: transparent; color: var(--color-text-main); font: inherit; font-variant-numeric: tabular-nums; text-align: right;
  }
  button.count { cursor: pointer; }
  button.count:hover { background: var(--bg-active); }
  .zero { color: var(--color-text-muted); opacity: 0.45; pointer-events: none; }
</style>
