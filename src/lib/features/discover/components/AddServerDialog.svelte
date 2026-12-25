<script>
  // Purpose: Choose how a server runs and which agents get it, look at the entries, then write them.
  import { onMount } from "svelte";
  import PrimaryState from "$lib/shared/components/PrimaryState.svelte";
  import ToolIcon from "$lib/shared/components/ToolIcon.svelte";
  import { addMcpServer, isMcpProgramFound, listMcpAddPlaces, previewMcpServer, requestedServer } from "$lib/features/mcp/index.js";
  import { activeToolId, activeView, clientSourceLabels, pendingSubTab, tools } from "$lib/features/tools/index.js";
  import { t } from "$lib/shared/i18n/index.js";
  import { formatPath } from "$lib/shared/utils/utils.js";
  import Notice from "./Notice.svelte";
  import StepDialog from "./StepDialog.svelte";
  import { buildServer, serverErrorKey, wayId } from "../domain/servers.js";

  /** @type {{ server: any, onClose: () => void }} */
  let { server, onClose } = $props();

  /** @type {"choose" | "confirm" | "done"} */
  let step = $state("choose");
  // svelte-ignore state_referenced_locally
  let name = $state(server.name);
  let wayIndex = $state(0);
  let values = $state(/** @type {Record<string, string>} */ ({}));
  let revealed = $state(false);
  let places = $state.raw(/** @type {any[] | null} */ (null));
  let picked = $state(/** @type {string[]} */ ([]));
  let previews = $state.raw(/** @type {any[]} */ ([]));
  /** What the preview showed. Only this is written. @type {{ server: any, targets: any[] } | null} */
  let agreed = $state.raw(null);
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
  let written = $derived(outcome.filter((item) => item.path));

  /** @param {any} place */
  function placeId(place) {
    return `${place.tool_id}:${place.source_id}`;
  }

  /** @param {string} id */
  function toolName(id) {
    return $tools.find((/** @type {any} */ tool) => tool.id === id)?.name || id;
  }

  /** Tools with several files need more than their name. @param {any} place */
  function placeName(place) {
    const own = (places || []).filter((other) => other.tool_id === place.tool_id);
    if (own.length < 2) return toolName(place.tool_id);
    const labels = clientSourceLabels(place.tool_id, own.map((other) => ({ id: other.source_id, path: other.path })));
    return `${toolName(place.tool_id)} · ${labels.get(place.path) || formatPath(place.path)}`;
  }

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
    typing = setTimeout(() => { error = ""; void loadPlaces(); }, 250);
  }

  async function preview() {
    if (busy || !targets.length) return;
    busy = true;
    error = "";
    try {
      const request = { server: entry, targets: targets.map(({ tool_id, source_id }) => ({ tool_id, source_id })) };
      previews = await previewMcpServer(request.server, request.targets);
      agreed = request;
      step = "confirm";
    } catch (cause) {
      error = message(cause);
      void loadPlaces();
    } finally {
      busy = false;
    }
  }

  /** @param {any[]} wanted */
  async function add(wanted) {
    if (busy || !agreed) return;
    busy = true;
    error = "";
    try {
      const next = await addMcpServer(agreed.server, wanted.map(({ tool_id, source_id }) => ({ tool_id, source_id })));
      const replaced = new Map(next.map((/** @type {any} */ item) => [placeId(item), item]));
      outcome = outcome.length ? outcome.map((item) => replaced.get(placeId(item)) || item) : next;
      step = "done";
    } catch (cause) {
      error = message(cause);
    } finally {
      busy = false;
    }
  }

  function openAdded() {
    const [first] = written;
    requestedServer.set({ toolId: first.tool_id, path: first.path, name: agreed?.server.name });
    activeToolId.set(first.tool_id);
    pendingSubTab.set("tool");
    onClose();
    activeView.set("mcp");
  }
</script>

<StepDialog title={$t(step === "confirm" ? "discover.server.confirm_title" : "discover.add_title", { name: server.title })} {busy} {onClose}>
  {#if error}<Notice>{error}</Notice>{/if}
  {#if step === "choose"}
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
          {#each places as place (placeId(place))}
            <label class="option place" class:taken={place.problem}>
              <input type="checkbox" class="check-field" value={placeId(place)} bind:group={picked} disabled={busy || Boolean(place.problem)} />
              <ToolIcon toolId={place.tool_id} size={16} />
              <span class="body">
                <span>{placeName(place)}</span>
                {#if place.twin && !place.problem}<span class="muted">{$t("discover.server.twin", { name: place.twin })}</span>{/if}
              </span>
              {#if place.problem}<span class="tag">{$t(`discover.server.problem.${place.problem}`)}</span>{/if}
            </label>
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
  {:else if step === "confirm"}
    {#each previews as item (placeId(item))}
      <h4>{nameOf(item)} <span class="muted">{formatPath(item.path)}{#if item.creates} · {$t("discover.server.new_file")}{/if}</span></h4>
      <pre>{item.content}</pre>
    {/each}
    <p class="muted">{$t("discover.server.confirm_hint")}</p>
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
    {#if step === "choose"}
      <button type="button" class="btn btn-secondary" onclick={onClose}>{$t("discover.cancel")}</button>
      <button type="button" class="btn btn-primary" disabled={busy || !targets.length} onclick={preview}>{$t("discover.next")}</button>
    {:else if step === "confirm"}
      <button type="button" class="btn btn-secondary" disabled={busy} onclick={() => { step = "choose"; error = ""; }}>{$t("discover.previous")}</button>
      <button type="button" class="btn btn-primary" disabled={busy} onclick={() => add(agreed?.targets || [])}>{$t(busy ? "discover.adding" : "discover.add")}</button>
    {:else}
      {#if written.length}<button type="button" class="btn btn-secondary" disabled={busy} onclick={openAdded}>{$t("discover.server.view_added")}</button>{/if}
      <button type="button" class="btn btn-primary" disabled={busy} onclick={onClose}>{$t("discover.done")}</button>
    {/if}
  {/snippet}
</StepDialog>

<style>
  h4 { margin: 0 2px 8px; font-size: 13px; font-weight: 600; overflow-wrap: anywhere; }
  h4 .muted { margin-left: 4px; font-weight: 400; }
  .group { margin-bottom: 18px; }
  .option { display: flex; align-items: center; gap: 10px; min-height: 48px; padding: 6px 14px; font-size: 13px; cursor: pointer; }
  .option.place { min-height: 38px; }
  .option:hover { background: var(--bg-hover); }
  .option.taken { cursor: default; }
  .option.taken .body { color: var(--color-text-muted); }
  .option input[type="radio"] { flex: none; margin: 0; accent-color: var(--accent); }
  .body { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .muted { font-size: 12px; line-height: 1.6; color: var(--color-text-muted); }
  .tag { flex: none; padding: 2px 8px; border-radius: 999px; background: var(--bg-subtle); color: var(--color-text-muted); font-size: 11px; white-space: nowrap; }
  .input { display: flex; flex-direction: column; gap: 6px; margin-bottom: 10px; font-size: 12px; }
  .input.name { margin-bottom: 18px; }
  .field { width: 100%; min-height: 32px; padding: 0 10px; box-sizing: border-box; border: 1px solid var(--border-color); border-radius: 8px; background: var(--bg-group); color: var(--color-text-main); font: inherit; font-size: 13px; }
  .field:focus-visible { outline: none; box-shadow: var(--focus-ring); }
  p { margin: 0 2px; }
  .keys { display: flex; align-items: center; gap: 12px; }
  .keys span { flex: 1; }
  pre { margin: 0 0 16px; padding: 10px 12px; border-radius: 10px; background: var(--bg-group); font-family: var(--font-mono); font-size: 12px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
</style>
