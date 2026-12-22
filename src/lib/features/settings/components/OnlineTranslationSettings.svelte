<script>
  // Each change is saved by the settings page at once. Checks contact a service only when the user asks.
  import { ArrowDown, ArrowUp, RefreshCw } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import { getOnlineTranslationStatus } from "../api/settings.js";
  import { defaultTranslationProviderState } from "../stores/translationProvider.js";

  /** @typedef {{strategy: string, services: string[]}} Preferences */
  /** @typedef {{service: string, status: string, weight: number, latencyMs: number | null, retrySeconds: number}} Status */
  /** @type {{online: Preferences, disabled: boolean, checking: boolean, checkingService: string | null, message: string, messageFailed: boolean,
   *  onchange: (prefs: Preferences) => void, oncheck: (service?: string | null) => void }} */
  let { online, disabled, checking, checkingService, message, messageFailed, onchange, oncheck } = $props();
  let rows = $state(/** @type {Status[]} */ ([]));
  let failed = $state(false);
  let invalid = $state(false);
  let priority = $derived(online.strategy === "priority");
  let ordered = $derived(priority
    ? [...rows].sort((a, b) => rank(a.service) - rank(b.service))
    : rows);

  /** @param {string} id */
  function rank(id) {
    const index = online.services.indexOf(id);
    return index === -1 ? Infinity : index;
  }

  $effect(() => {
    const prefs = $state.snapshot(online);
    if (checking) return;
    let active = true;
    let timer = /** @type {ReturnType<typeof setTimeout> | undefined} */ (undefined);
    // This reads local counters only. Opening the panel must not contact translation sites.
    async function refresh() {
      try {
        const next = /** @type {Status[]} */ (await getOnlineTranslationStatus(prefs));
        if (!active) return;
        failed = false;
        invalid = false;
        rows = next;
        const delays = next.map((row) => row.retrySeconds).filter((delay) => delay > 0);
        if (delays.length) timer = setTimeout(refresh, Math.min(...delays) * 1000 + 100);
      } catch (error) {
        if (!active) return;
        failed = true;
        invalid = String(error) === "online_invalid";
      }
    }
    void refresh();
    return () => { active = false; clearTimeout(timer); };
  });

  /** @param {string} id */
  function toggle(id) {
    const services = online.services.includes(id)
      ? online.services.filter((service) => service !== id)
      : [...online.services, id];
    if (services.length) onchange({ ...online, services });
  }

  /** @param {number} index @param {number} delta */
  function move(index, delta) {
    const services = [...online.services];
    const to = index + delta;
    if (index < 0 || to < 0 || to >= services.length) return;
    [services[index], services[to]] = [services[to], services[index]];
    onchange({ ...online, services });
  }
</script>

<section class="pool" aria-label={$t("settings.translation.online.services")}>
  <div class="strategy" role="group" aria-label={$t("settings.translation.online.strategy")}>
    {#each ["smart", "priority"] as value}
      <button type="button" {disabled} aria-pressed={online.strategy === value}
        onclick={() => onchange({ ...online, strategy: value })}>
        {$t("settings.translation.online." + value)}
      </button>
    {/each}
  </div>
  {#if online.strategy === "smart" || priority}
    <p>{$t("settings.translation.online." + online.strategy + "_hint")}</p>
  {/if}
  {#if (!rows.length || failed) && !invalid}
    <p>{online.services.map((id) => $t("settings.translation.service." + id)).join(" · ")}</p>
  {/if}

  <div class="summary">
    <strong>{$t("settings.translation.online.services")} · {online.services.length}/{rows.length || online.services.length}</strong>
    <button type="button" class="check-all" disabled={disabled || failed || !rows.length}
      onclick={() => oncheck(null)}>
      <RefreshCw size={13} />
      {$t(checking && !checkingService ? "settings.translation.testing" : "settings.translation.online.check_all")}
    </button>
  </div>
  {#if message}<p class="message" class:failed={messageFailed} role="status">{message}</p>{/if}
  {#if failed}
    <p role="alert">{$t("settings.translation.online_invalid")}</p>
    {#if invalid}
      <button type="button" class="check-all" {disabled}
        onclick={() => onchange(defaultTranslationProviderState().online)}>
        {$t("settings.translation.online.reset")}
      </button>
    {/if}
  {:else}
    <ul>
      {#each ordered as row (row.service)}
        {@const id = row.service}
        {@const name = $t("settings.translation.service." + id)}
        {@const position = online.services.indexOf(id)}
        {@const enabled = position !== -1}
        {@const testing = checking && enabled && (!checkingService || checkingService === id)}
        <li class:inactive={!enabled}>
          <div class="identity">
            <strong>{name}</strong>
            <span class="status" class:ready={enabled && row.status === "ready" && !testing}
              class:cooling={enabled && row.retrySeconds > 0}>
              {#if testing}
                {$t("settings.translation.testing")}
              {:else if !enabled}
                {$t("settings.translation.online.off")}
              {:else}
                {$t("settings.translation.online." + row.status)}
                {#if row.status === "ready" && row.latencyMs != null} · {row.latencyMs} ms{/if}
              {/if}
            </span>
          </div>
          {#if enabled && priority}
            <div class="order">
              <span>{position + 1}</span>
              <button type="button" disabled={disabled || position === 0}
                aria-label={$t("settings.translation.online.up", { name })} onclick={() => move(position, -1)}>
                <ArrowUp size={14} />
              </button>
              <button type="button" disabled={disabled || position === online.services.length - 1}
                aria-label={$t("settings.translation.online.down", { name })} onclick={() => move(position, 1)}>
                <ArrowDown size={14} />
              </button>
            </div>
          {:else if enabled}
            <span class="share">
              <span class="meter"><span style:width={row.weight + "%"}></span></span>
              {row.weight.toFixed(1)}%
            </span>
          {/if}
          <button type="button" class="probe" disabled={disabled || !enabled || row.retrySeconds > 0}
            aria-label={$t("settings.translation.online.check", { name })}
            title={$t("settings.translation.online.check", { name })} onclick={() => oncheck(id)}>
            <RefreshCw size={14} />
          </button>
          <button type="button" class="toggle" role="switch" aria-checked={enabled}
            aria-label={$t("settings.translation.online.enable", { name })}
            disabled={disabled || (enabled && online.services.length === 1)} onclick={() => toggle(id)}>
            <span></span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <p>{$t("settings.translation.online.note")}</p>
</section>

<style>
  .pool { margin-left: 108px; display: grid; gap: 9px; min-width: 0; font-size: 12px; }
  .strategy, .summary, .order, li, button, .share { display: flex; align-items: center; }
  button { justify-content: center; border: 0; background: transparent; color: inherit; font: inherit;
    cursor: pointer; border-radius: 8px; padding: 5px; }
  button:hover:not(:disabled) { background: var(--bg-hover); }
  button:disabled { opacity: .46; cursor: default; }
  .strategy { padding: 2px; border-radius: 999px; gap: 3px; background: var(--toolbar-pill-bg); box-shadow: var(--toolbar-pill-shadow); }
  .strategy button { flex: 1; min-height: 28px; color: var(--color-text-main); border-radius: 999px; }
  .strategy button[aria-pressed="true"] { background: var(--toolbar-pill-selected); }
  p, ul { margin: 0; padding: 0; }
  p { line-height: 1.55; color: var(--color-text-muted); }
  .message { color: var(--accent); }
  .message.failed { color: var(--color-danger); }
  .summary { justify-content: space-between; gap: 8px; margin-top: 4px; flex-wrap: wrap; }
  strong { font-weight: 500; }
  .check-all { gap: 5px; color: var(--accent); }
  ul { border: 1px solid var(--border-color); border-radius: 12px; list-style: none; }
  li { padding: 8px 12px; gap: 12px; font-variant-numeric: tabular-nums; }
  li + li { border-top: 1px solid var(--border-color); }
  .identity { display: grid; gap: 3px; margin-right: auto; }
  .inactive strong, .probe, .order, .status { color: var(--color-text-muted); }
  .status { font-size: 11px; }
  .ready { color: var(--color-success); }
  .cooling { color: var(--color-warning); }
  .order { gap: 4px; }
  .share { justify-content: space-between; gap: 10px; min-width: 110px; font-size: 11px; }
  .meter { height: 4px; width: 56px; background: var(--border-color); border-radius: 4px; }
  .meter span { display: block; background: var(--accent); height: 100%; border-radius: inherit; }
  .toggle { width: 36px; height: 16px; flex-shrink: 0; padding: 1.5px; border-radius: 999px; justify-content: flex-start; }
  button.toggle, button.toggle:hover:not(:disabled) { background: var(--switch-off); }
  button.toggle[aria-checked="true"], button.toggle[aria-checked="true"]:hover:not(:disabled) { background: var(--accent); }
  .toggle span { width: 22px; height: 13px; background: white; border-radius: 999px; }
  .toggle[aria-checked="true"] span { transform: translateX(11px); }
  @media (max-width: 940px) {
    .pool { margin-left: 0; }
    li { gap: 5px; padding: 7px 9px; }
    .meter { display: none; }
    .share { min-width: 0; }
  }
</style>
