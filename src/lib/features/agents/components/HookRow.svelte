<script>
  // Purpose: One command an agent runs by itself, when it runs, and what is wrong with it.
  import FileLocationMenu from "$lib/shared/components/FileLocationMenu.svelte";
  import Tooltip from "$lib/shared/components/Tooltip.svelte";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { hookEvent, isHookProblem } from "../domain/agentContext.js";

  /** @type {{ hook: any, agent: string, nested?: boolean, showOrigin?: boolean }} */
  let { hook, agent, nested = false, showOrigin = true } = $props();

  const SHOWN_EVENTS = 3;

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

<div class="row" data-hook-problem={isHookProblem(hook) || undefined} class:nested class:off={hook.state === "blocked" && !isHookProblem(hook)}>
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
  {#if showOrigin && hook.origin !== "personal"}<span class="tag">{$t(`agents.origin.${hook.origin}`)}</span>{/if}
  <span class="end"><FileLocationMenu path={hook.path} /></span>
</div>

<style>
  .row { display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 8px 0 14px; }
  .row.nested { padding-left: var(--nested-indent, 32px); }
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
  .end { display: inline-flex; justify-content: center; width: 36px; flex: none; }
</style>
