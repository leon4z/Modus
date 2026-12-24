<script>
  // Purpose: List the commands an agent runs by itself, when they run, and what is wrong with them.
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import UnknownRow from "./UnknownRow.svelte";
  import { hookEvent, isHookProblem, sortHooks } from "../domain/agentContext.js";

  /** @type {{ hooks: any[], unknown: any[], agent: string, onPlugin?: ((plugin: string) => void) | null }} */
  let { hooks, unknown, agent, onPlugin = null } = $props();

  const SHOWN_EVENTS = 3;
  let rows = $derived(sortHooks(hooks));
  let summary = $derived.by(() => {
    if (!hooks.length) return "";
    const problems = hooks.filter(isHookProblem).length;
    const parts = [$t("agents.hooks.count", { count: hooks.filter((hook) => hook.state !== "blocked").length })];
    if (problems) parts.push($t("agents.hooks.problems", { count: problems }));
    return parts.join(" · ");
  });

  /** @param {string} event */
  function eventName(event) {
    const key = hookEvent(event);
    return key ? $t(`agents.event.${key}`) : event;
  }

  /** @param {any} hook */
  function allEvents(hook) {
    return hook.events.map(eventName).join($t("home.problem.separator"));
  }

  /** @param {any} hook */
  function title(hook) {
    const events = hook.events.length > SHOWN_EVENTS
      ? $t("agents.hooks.more_events", { events: hook.events.slice(0, SHOWN_EVENTS).map(eventName).join($t("home.problem.separator")), count: hook.events.length })
      : allEvents(hook);
    return hook.matcher ? `${events} · ${hook.matcher}` : events;
  }

  /** @param {any} hook */
  function note(hook) {
    if (!hook.reason || hook.state !== "blocked") return "";
    return $t(`agents.reason.${hook.reason}`, { agent, path: formatPath(hook.missing || "") });
  }
</script>

<section>
  <h3>{$t("agents.hooks.title")} <span>{summary}</span></h3>
  {#if rows.length || unknown.length}
    <div class="item-list">
      {#each rows as hook, index (index)}
        <div class="row" class:off={hook.state === "blocked" && !isHookProblem(hook)}>
          <div class="body">
            <span class="name" title={hook.events.length > SHOWN_EVENTS ? allEvents(hook) : undefined}>{title(hook)}</span>
            <span class="detail">
              {#if note(hook)}<span class="note" class:warning={isHookProblem(hook)}>{note(hook)}</span>{/if}
              {#if !hook.missing}<code>{hook.command}</code>{/if}
            </span>
          </div>
          {#if hook.state !== "blocked" && hook.reason}
            <Tooltip label={$t(`agents.reason.${hook.reason}`, { agent })} placement="left">
              <span class="tag warning">{$t(`agents.state.${hook.reason}`)}</span>
            </Tooltip>
          {/if}
          {#if hook.plugin && onPlugin}
            <Tooltip label={$t("agents.plugin.show", { name: hook.plugin })} placement="left">
              <button type="button" class="tag tag-button" onclick={() => onPlugin?.(hook.plugin)}>{$t("agents.origin.plugin")}</button>
            </Tooltip>
          {:else}
            <span class="tag">{$t(`agents.origin.${hook.origin}`)}</span>
          {/if}
          <span class="end"><FileLocationMenu path={hook.path} /></span>
        </div>
      {/each}
      {#each unknown as source (`${source.reason}:${source.path || ""}`)}<UnknownRow {source} {agent} />{/each}
    </div>
  {:else}
    <p class="none">{$t("agents.hooks.none")}</p>
  {/if}
</section>

<style>
  section { margin-bottom: 20px; }
  h3 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  h3 span { margin-left: 6px; font-size: 12px; font-weight: 400; color: var(--color-text-muted); }
  .none { margin: 0 2px; font-size: 12px; color: var(--color-text-muted); }
  .row { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 8px 0 14px; }
  .row.off .name { color: var(--color-text-muted); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; padding: 8px 0; }
  .name, .detail { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { font-size: 13px; font-weight: 500; }
  .detail { font-size: 11px; color: var(--color-text-muted); }
  .detail code { font-family: var(--font-mono, ui-monospace, monospace); font-size: 11px; }
  .note { margin-right: 6px; }
  .note.warning { color: var(--color-warning); }
  .tag {
    flex: none; padding: 2px 8px; border: 0; border-radius: 999px; background: var(--bg-subtle);
    color: var(--color-text-muted); font: inherit; font-size: 11px; white-space: nowrap;
  }
  .tag.warning { color: var(--color-warning); background: color-mix(in srgb, var(--color-warning) 12%, transparent); }
  .tag-button { cursor: pointer; }
  .tag-button:hover { background: var(--bg-active); color: var(--color-text-main); }
  .end { display: inline-flex; justify-content: center; width: 36px; flex: none; }
</style>
