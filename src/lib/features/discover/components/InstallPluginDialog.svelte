<script>
  // Purpose: Install a plugin: choose the agents, see what will run, then let each agent's own command do it.
  import { onMount, untrack } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import Notice from "./Notice.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { changePlugin, getPluginCommand, getPluginTargets, inspectPlugin } from "../api/discover.js";
  import { madeForAnother, pluginErrorKey, pluginParts } from "../domain/plugins.js";

  /**
   * `plugin` stays as it was when the window opened.
   * @type {{ agent: string, plugin: any, nameOf: (agent: string) => string, onClose: () => void, onChanged: (agent: string, state: string) => void, onOpenAgent: (agent: string) => void }}
   */
  let { agent, plugin, nameOf, onClose, onChanged, onOpenAgent } = $props();

  /** @typedef {{ agent: string, state: string | null, problem: string | null }} Target */
  /** `parts` is missing when `unread` says why. @typedef {{ parts: any, unread: string, command: string, problem: string }} Look */
  let targets = $state.raw(/** @type {Target[] | null} */ (null));
  /** @type {string[]} */
  let picked = $state([]);
  /** What each agent would get. They can take a plugin from different places. */
  let looks = $state.raw(/** @type {Record<string, Look>} */ ({}));
  let error = $state("");
  /** The agent whose command is running. */
  let running = $state("");
  /** @type {{ agent: string, ok: boolean, output: string }[]} */
  let outcome = $state.raw([]);

  let chosen = $derived(picked.map((id) => looks[id]).filter(Boolean));
  let commands = $derived(chosen.map((look) => look.command).filter(Boolean));
  // Nobody should agree before the notice about hooks can show up.
  let ready = $derived(picked.length > 0 && picked.every((id) => looks[id]?.command));
  let hooks = $derived(chosen.some((look) => look.parts?.hooks));
  let unread = $derived(chosen.find((look) => look.unread)?.unread || "");
  /** One line when all agents get the same, otherwise one for each. */
  let contents = $derived.by(() => {
    const lines = picked.filter((id) => looks[id]?.parts).map((id) => ({ id, text: summary(looks[id].parts) }));
    const same = lines.every((line) => line.text === lines[0].text);
    return same ? lines.slice(0, 1).map((line) => line.text) : lines.map((line) => `${nameOf(line.id)}${$t("discover.colon")}${line.text}`);
  });
  let installed = $derived(outcome.filter((item) => item.ok));

  /** @param {any} parts */
  function summary(parts) {
    const rows = pluginParts(parts).map((row) => $t(`discover.plugin.part.${row.kind}`, { count: row.parts.length }));
    return rows.join(" · ") || $t(parts.hooks ? "discover.plugin.only_hooks" : "discover.plugin.nothing_listed");
  }

  /** @param {unknown} cause @param {string} id */
  function message(cause, id) {
    return $t(pluginErrorKey(cause), { err: String(cause), agent: nameOf(id) });
  }

  let gone = false;
  onMount(() => {
    void getPluginTargets(agent, plugin.id).then(
      (found) => {
        if (gone) return;
        targets = found;
        picked = found.filter((/** @type {Target} */ target) => target.agent === agent && isFree(target)).map((/** @type {Target} */ target) => target.agent);
      },
      (cause) => { if (!gone) error = message(cause, agent); },
    );
    return () => { gone = true; };
  });

  /** @param {Target} target */
  function isFree(target) {
    return !target.problem && target.state === "no";
  }

  const looking = new Set();
  $effect(() => picked.forEach((id) => {
    if (looking.has(id)) return;
    looking.add(id);
    void untrack(() => look(id));
  }));

  /** @param {string} id */
  async function look(id) {
    /** @type {Look} */
    const found = { parts: null, unread: "", command: "", problem: "" };
    // One after the other: reading settles the version that the command names.
    await inspectPlugin(id, plugin.id).then((parts) => (found.parts = parts), (cause) => (found.unread = message(cause, id)));
    await getPluginCommand(id, plugin.id, true).then((line) => (found.command = line), (cause) => (found.problem = message(cause, id)));
    if (!gone) looks = { ...looks, [id]: found };
  }

  /** One after the other, because two of them may download the same thing. @param {string[]} agents */
  async function install(agents) {
    if (running) return;
    for (const id of agents) {
      running = id;
      /** @type {{ agent: string, ok: boolean, output: string }} */
      let result;
      try {
        const answer = await changePlugin(id, plugin.id, true, looks[id].command);
        result = { agent: id, ok: answer.ok, output: answer.ok ? "" : answer.output || $t("discover.plugin.no_output") };
        onChanged(id, answer.state);
      } catch (cause) {
        result = { agent: id, ok: false, output: message(cause, id) };
      }
      outcome = [...outcome.filter((item) => item.agent !== id), result];
    }
    running = "";
  }
</script>

<StepDialog title={$t("discover.add_title", { name: plugin.title })} busy={Boolean(running)} {onClose}>
  {#if error}<Notice>{error}</Notice>{/if}
  {#if outcome.length}
    {#each outcome as item (item.agent)}
      <Notice done={item.ok}>
        {$t(item.ok ? "discover.plugin.added" : "discover.plugin.not_added", { agent: nameOf(item.agent) })}
        {#snippet action()}
          {#if !item.ok}<button type="button" class="file-viewer-btn" disabled={Boolean(running)} onclick={() => install([item.agent])}>{$t("discover.retry")}</button>{/if}
        {/snippet}
      </Notice>
      {#if !item.ok}<pre>{item.output}</pre>{/if}
    {/each}
    {#if installed.length && !running}<p class="muted">{$t("discover.plugin.added_hint")}</p>{/if}
  {:else if targets}
    <h4>{$t("discover.add_to")}</h4>
    <div class="item-list group">
      {#each targets as target (target.agent)}
        <label class="option" class:taken={!isFree(target)}>
          <input type="checkbox" class="check-field" value={target.agent} bind:group={picked} disabled={Boolean(running) || !isFree(target)} />
          <ToolIcon toolId={target.agent} size={16} />
          <span class="body">
            <span>{nameOf(target.agent)}</span>
            {#if target.problem}<span class="muted">{message(target.problem, target.agent)}</span>
            {:else if looks[target.agent]?.problem}<span class="muted">{looks[target.agent].problem}</span>{/if}
          </span>
          {#if target.state === "yes" || target.state === "account"}<span class="tag">{$t("discover.copy.same")}</span>{/if}
        </label>
      {/each}
    </div>
    {#if madeForAnother(plugin.id, picked)}<p class="muted note">{$t("discover.plugin.other_agent", { agent: nameOf("claude-code") })}</p>{/if}
    {#if picked.length}
      <h4>{$t("discover.plugin.brings")}</h4>
      {#if hooks}<Notice>{$t("discover.plugin.hooks")}{$t("discover.plugin.hooks_agree")}</Notice>{/if}
      {#if unread}<Notice>{$t("discover.plugin.contents_failed")}{unread}</Notice>{/if}
      {#if chosen.length < picked.length}
        <p class="muted note" role="status">{$t("discover.plugin.reading")}</p>
      {:else}
        <div class="note">{#each contents as line (line)}<p>{line}</p>{/each}</div>
      {/if}
    {/if}
    {#if commands.length}
      <h4>{$t("discover.plugin.will_run")}</h4>
      <pre>{commands.join("\n")}</pre>
      <p class="muted">{$t("discover.plugin.scope")}</p>
    {/if}
  {:else if !error}
    <PrimaryState message={$t("discover.server.preparing")} />
  {/if}
  {#if running}<p class="muted" role="status">{$t("discover.plugin.running", { agent: nameOf(running) })}</p>{/if}
  {#snippet footer()}
    {#if outcome.length}
      {#if installed.length}<button type="button" class="btn btn-secondary" disabled={Boolean(running)} onclick={() => onOpenAgent(installed[0].agent)}>{$t("discover.plugin.view_added")}</button>{/if}
      <button type="button" class="btn btn-primary" disabled={Boolean(running)} onclick={onClose}>{$t("discover.done")}</button>
    {:else}
      <button type="button" class="btn btn-secondary" disabled={Boolean(running)} onclick={onClose}>{$t("discover.cancel")}</button>
      <button type="button" class="btn btn-primary" disabled={Boolean(running) || !ready} onclick={() => install([...picked])}>
        {$t(running ? "discover.adding" : "discover.add")}
      </button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; }
  p { margin: 0 2px 6px; font-size: 13px; line-height: 1.6; }
  .note { margin-bottom: 16px; }
  .muted { font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
  .group { margin-bottom: 16px; }
  .option { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 6px 14px; font-size: 13px; cursor: pointer; }
  .option:hover { background: var(--bg-hover); }
  .option.taken { cursor: default; }
  .option.taken .body { color: var(--color-text-muted); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  pre { max-height: 220px; overflow: auto; margin: 0 0 12px; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
