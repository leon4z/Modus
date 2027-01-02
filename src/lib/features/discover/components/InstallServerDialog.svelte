<script>
  // Purpose: Install an MCP server: choose the agents, see what goes into their files, then write it.
  import { onMount, untrack } from "svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import { addMcpServer, isMcpProgramFound, listMcpAddPlaces, previewMcpServer, requestedServer } from "$lib/features/mcp/index.js";
  import { activeView, clientSourceLabels, detectedSettingsPlaces, pendingSubTab, selectPlace, tools } from "$lib/features/tools/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import Notice from "./Notice.svelte";
  import StepDialog from "./StepDialog.svelte";
  import TargetOption from "./TargetOption.svelte";
  import { buildServer, serverErrorKey, wayId } from "../domain/servers.js";

  /** Typing should not ask again for every letter. */
  const PAUSE_MS = 250;

  /** @type {{ server: any, onClose: () => void }} */
  let { server, onClose } = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(server.name);
  let wayIndex = $state(0);
  let values = $state(/** @type {Record<string, string>} */ ({}));
  let revealed = $state(false);
  let places = $state.raw(/** @type {any[] | null} */ (null));
  let picked = $state(/** @type {string[]} */ ([]));
  let previews = $state.raw(/** @type {any[]} */ ([]));
  /** What the preview shows. Only this is written. @type {{ server: any, targets: any[] } | null} */
  let agreed = $state.raw(null);
  /** Why there is no preview. */
  let refused = $state("");
  let outcome = $state.raw(/** @type {any[]} */ ([]));
  let missingProgram = $state(false);
  let busy = $state(false);
  let error = $state("");
  let generation = 0;
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let typing;

  let way = $derived(server.ways[wayIndex]);
  let entry = $derived(buildServer(name.trim(), way, values));
  let targets = $derived((places || []).filter((place) => picked.includes(placeId(place))));
  let request = $derived({ server: entry, targets: targets.map(({ tool_id, source_id }) => ({ tool_id, source_id })) });
  let current = $derived(JSON.stringify(request));
  // Whatever changes after the preview has to be seen first.
  let ready = $derived(targets.length > 0 && !refused && JSON.stringify(agreed) === current);
  let written = $derived(outcome.filter((item) => item.path));

  /** @param {any} place */
  function placeId(place) {
    return `${place.tool_id}:${place.source_id}`;
  }

  /** @param {string} id */
  function toolName(id) {
    return $detectedSettingsPlaces.find((place) => place.id === id)?.name || id;
  }

  /** Tools with several files need more than their name. @param {any} place */
  function placeName(place) {
    const own = (places || []).filter((other) => other.tool_id === place.tool_id);
    if (own.length < 2) return toolName(place.tool_id);
    const labels = clientSourceLabels(place.tool_id, own.map((other) => ({ id: other.source_id, path: other.path })));
    return `${toolName(place.tool_id)} · ${labels.get(place.path) || formatPath(place.path)}`;
  }

  /** An agent with members comes before them as a heading. */
  let groups = $derived.by(() => {
    /** @type {Map<string, any[]>} */
    const found = new Map();
    for (const place of places || []) {
      const at = $detectedSettingsPlaces.find((other) => other.id === place.tool_id);
      const agentId = at?.agentId || place.tool_id;
      found.set(agentId, [...(found.get(agentId) || []), { ...place, member: at?.member || "" }]);
    }
    return [...found].map(([agentId, own]) => ({ agentId, places: own, members: own.length > 1 && own.some((place) => place.member) }));
  });

  /** @param {any} item */
  function nameOf(item) {
    const place = places?.find((other) => placeId(other) === placeId(item));
    return place ? placeName(place) : toolName(item.tool_id);
  }

  /** @param {unknown} cause */
  function message(cause) {
    return $t(serverErrorKey(cause), { err: String(cause) });
  }

  onMount(() => {
    void loadPlaces();
    return () => { generation += 1; clearTimeout(typing); };
  });

  async function loadPlaces() {
    const current = ++generation;
    missingProgram = false;
    const { command } = way;
    // Asking the shell can take a moment and must not hold up the list.
    if (command) {
      void isMcpProgramFound(command).then((found) => { if (current === generation) missingProgram = !found; }, () => {});
    }
    try {
      const found = await listMcpAddPlaces(entry);
      if (current !== generation) return;
      places = found;
      const open = new Set(found.filter((/** @type {any} */ place) => !place.problem).map(placeId));
      picked = picked.filter((id) => open.has(id));
    } catch (cause) {
      if (current === generation) error = message(cause);
    }
  }

  /** @param {number} index */
  function chooseWay(index) {
    wayIndex = index;
    values = {};
    error = "";
    void loadPlaces();
  }

  /** Another name can be free where this one is taken. */
  function rename() {
    clearTimeout(typing);
    typing = setTimeout(() => { error = ""; void loadPlaces(); }, PAUSE_MS);
  }

  $effect(() => {
    const wanted = current;
    if (!targets.length || outcome.length) return;
    let gone = false;
    const waiting = setTimeout(async () => {
      const asked = JSON.parse(wanted);
      try {
        const found = await previewMcpServer(asked.server, asked.targets);
        if (gone) return;
        previews = found;
        agreed = asked;
        refused = "";
      } catch (cause) {
        if (!gone) refused = message(cause);
      }
    }, untrack(() => agreed || refused) ? PAUSE_MS : 0);
    return () => { gone = true; clearTimeout(waiting); };
  });

  /** @param {any[]} wanted */
  async function add(wanted) {
    if (busy || !agreed) return;
    busy = true;
    error = "";
    try {
      const next = await addMcpServer(agreed.server, wanted.map(({ tool_id, source_id }) => ({ tool_id, source_id })));
      const replaced = new Map(next.map((/** @type {any} */ item) => [placeId(item), item]));
      outcome = outcome.length ? outcome.map((item) => replaced.get(placeId(item)) || item) : next;
    } catch (cause) {
      error = message(cause);
    } finally {
      busy = false;
    }
  }

  function openAdded() {
    const [first] = written;
    requestedServer.set({ toolId: first.tool_id, path: first.path, name: agreed?.server.name });
    selectPlace(first.tool_id);
    pendingSubTab.set("tool");
    onClose();
    activeView.set("mcp");
  }
</script>

<StepDialog title={$t("discover.add_title", { name: server.title })} {busy} {onClose}>
  {#if error}<Notice>{error}</Notice>{/if}
  {#if !outcome.length}
    {#if missingProgram}<Notice>{$t(`discover.server.missing.${way.command}`)}</Notice>{/if}
    {#if server.ways.length > 1}
      <h4>{$t("discover.server.how")}</h4>
      <div class="item-list group" role="radiogroup" aria-label={$t("discover.server.how")}>
        {#each server.ways as option, index (wayId(option))}
          <label class="option">
            <input type="radio" name="way" checked={wayIndex === index} disabled={busy} onchange={() => chooseWay(index)} />
            <span class="body">
              <span>{$t(option.url ? "discover.server.online" : "discover.server.local")}</span>
              <span class="muted">{option.url
                ? $t("discover.server.online_hint", { host: option.url.replace(/^https:\/\/|[?#].*$|\/$/g, "") })
                : $t("discover.server.local_hint", { command: option.command, name: option.args.find((/** @type {string} */ arg) => !arg.startsWith("-")) })}</span>
            </span>
          </label>
        {/each}
      </div>
    {/if}
    {#if places}
      <h4>{$t("discover.add_to")}</h4>
      {#if places.length}
        <div class="item-list group">
          {#each groups as group (group.agentId)}
          {#if group.members}
            <div class="agent"><ToolIcon toolId={group.agentId} size={16} />{$tools.find((/** @type {any} */ tool) => tool.id === group.agentId)?.name}</div>
          {/if}
          {#each group.places as place (placeId(place))}
            <TargetOption
              toolId={place.tool_id} name={group.members ? place.member : placeName(place)} label={group.members ? placeName(place) : undefined} inside={group.members} value={placeId(place)} bind:group={picked} {busy} taken={Boolean(place.problem)}
              hint={place.twin && !place.problem ? $t("discover.server.twin", { name: place.twin }) : ""}
              tag={place.problem ? $t(`discover.server.problem.${place.problem}`) : ""}
            />
          {/each}
          {/each}
        </div>
      {:else}
        <p class="muted">{$t("discover.server.no_agents")}</p>
      {/if}
    {:else if !error}
      <PrimaryState message={$t("discover.server.preparing")} />
    {/if}
    <label class="input name">
      <span>{$t("discover.server.name")} <span class="muted">{$t("discover.server.name_hint")}</span></span>
      <input class="field" type="text" maxlength="32" bind:value={name} oninput={rename} disabled={busy} autocomplete="off" spellcheck="false" />
    </label>
    {#if way.inputs.length}
      <h4>{$t("discover.server.keys")}</h4>
      {#each way.inputs as input (input.name)}
        <label class="input">
          <span>{input.name} <span class="muted">{$t(input.required ? "discover.server.fill_later" : "discover.server.optional")}</span></span>
          <input
            class="field" type={input.secret && !revealed ? "password" : "text"} bind:value={values[input.name]}
            placeholder={input.description} disabled={busy} autocomplete="off" spellcheck="false"
          />
        </label>
      {/each}
      <p class="muted keys">
        <span>{$t("discover.server.plain_text")}</span>
        <button type="button" class="file-viewer-btn" aria-pressed={revealed} onclick={() => (revealed = !revealed)}>{$t(revealed ? "discover.server.hide" : "discover.server.show")}</button>
      </p>
    {/if}
    {#if targets.length}
      <h4 class="changes">{$t("discover.will_write")}</h4>
      {#if refused}<Notice>{refused}</Notice>{/if}
      {#if !refused && !agreed}<p class="muted" role="status">{$t("discover.server.preparing")}</p>{/if}
      {#if !refused && agreed}
        {#each previews as item (placeId(item))}
          <p class="file"><span>{nameOf(item)}</span> <span class="muted">{formatPath(item.path)}{#if item.creates} · {$t("discover.server.new_file")}{/if}</span></p>
          <pre>{item.content}</pre>
        {/each}
        <p class="muted">{$t("discover.server.confirm_hint")}</p>
      {/if}
    {/if}
  {:else}
    {#each outcome as item (placeId(item))}
      <Notice done={Boolean(item.path)}>
        {nameOf(item)}{$t("discover.colon")}{item.path ? $t("discover.server.written") : message(item.error)}
        {#snippet action()}
          {#if !item.path}<button type="button" class="file-viewer-btn" disabled={busy} onclick={() => add([item])}>{$t("discover.retry")}</button>{/if}
        {/snippet}
      </Notice>
    {/each}
    {#if written.length}<p class="muted">{$t("discover.server.done_hint")}</p>{/if}
  {/if}
  {#snippet footer()}
    {#if !outcome.length}
      <button type="button" class="btn btn-secondary" disabled={busy} onclick={onClose}>{$t("discover.cancel")}</button>
      <button type="button" class="btn btn-primary" disabled={busy || !ready} onclick={() => add(agreed?.targets || [])}>{$t(busy ? "discover.adding" : "discover.add")}</button>
    {:else}
      {#if written.length}<button type="button" class="btn btn-secondary" disabled={busy} onclick={openAdded}>{$t("discover.server.view_added")}</button>{/if}
      <button type="button" class="btn btn-primary" disabled={busy} onclick={onClose}>{$t("discover.done")}</button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  .agent { display: flex; align-items: center; gap: 10px; min-height: 36px; padding: 6px 14px 6px 40px; font-size: 13px; }
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; overflow-wrap: anywhere; }
  .changes { margin-top: 18px; }
  .file { margin-bottom: 6px; font-size: 13px; overflow-wrap: anywhere; }
  .group { margin-bottom: 18px; }
  .option { display: flex; align-items: center; gap: 10px; min-height: 48px; padding: 6px 14px; font-size: 13px; cursor: pointer; }
  .option:hover { background: var(--bg-hover); }
  .option input[type="radio"] { flex: none; margin: 0; accent-color: var(--accent); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .muted { font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
  .input { display: flex; flex-direction: column; gap: 6px; margin-bottom: 10px; font-size: 12px; }
  .input.name { margin-bottom: 18px; }
  .field { width: 100%; min-height: 32px; padding: 0 10px; box-sizing: border-box; border: 1px solid var(--border-color); border-radius: 8px; background: var(--bg-group); color: var(--color-text-main); font: inherit; font-size: 13px; }
  .field:focus-visible { outline: none; box-shadow: var(--focus-ring); }
  p { margin: 0 2px; }
  .keys { display: flex; align-items: center; gap: 12px; }
  .keys span { flex: 1; }
  pre { max-height: 220px; overflow: auto; margin: 0 0 14px; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
