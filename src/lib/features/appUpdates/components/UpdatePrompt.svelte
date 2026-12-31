<script>
  // Purpose: Offer a new version in the corner, then update and restart from a single click.
  import { X } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import {
    appUpdateFailureKey,
    appUpdateState,
    restartIntoAppUpdate,
    runAppUpdateCheck,
    updateAndRestart,
  } from "$lib/features/appUpdates/stores/appUpdateState.js";

  /** @type {{ visible?: boolean }} */
  let { visible = true } = $props();

  // Closing hides one stage of one version until the next launch. The sidebar tag stays.
  let dismissed = $state("");
  // A failed background check is not worth interrupting for, only an update started here.
  let started = $state(false);

  let version = $derived($appUpdateState.availableUpdate?.version || "");
  let stage = $derived.by(() => {
    const { autoCheck, canCheck, status } = $appUpdateState;
    if (!canCheck) return "";
    if (status === "downloading" || status === "installing") return "progress";
    if (status === "restart_needed") return "ready";
    if (status === "failed") return started ? "failed" : "";
    // Without automatic checks, a version found earlier only shows in the sidebar and Settings.
    return autoCheck && version && status !== "skipped" ? "offer" : "";
  });
  let key = $derived(`${stage}:${version}`);

  async function update() {
    started = true;
    await updateAndRestart();
  }

  async function retry() {
    const next = await runAppUpdateCheck("manual");
    if (next.status !== "failed") started = false;
  }
</script>

{#if visible && stage && key !== dismissed}
  <section class="update-prompt" role="status" aria-live="polite">
    <div class="update-prompt-text">
      <strong>
        {#if stage === "offer"}{$t("update_prompt.offer", { version })}
        {:else if stage === "progress"}{$t("update_prompt.progress", { version })}
        {:else if stage === "ready"}{$t("update_prompt.ready")}
        {:else}{$t("update_prompt.failed")}{/if}
      </strong>
      <span>
        {#if stage === "offer"}{$t("update_prompt.offer_hint")}
        {:else if stage === "progress"}{$t("settings.update.status_" + $appUpdateState.status)}
        {:else if stage === "ready"}{$t($appUpdateState.lastFailureSummary === "restart" ? "settings.update.restart_failed" : "update_prompt.ready_hint")}
        {:else}{$t(appUpdateFailureKey($appUpdateState))}{/if}
      </span>
    </div>
    {#if stage === "progress"}
      <div class="update-prompt-bar" aria-hidden="true"></div>
    {:else}
      <button type="button" class="btn-close update-prompt-close" aria-label={$t("update_prompt.later")} onclick={() => { dismissed = key; }}><X size={14} /></button>
      {#if stage === "offer"}
        <button type="button" class="btn btn-primary" disabled={$appUpdateState.status === "checking"} onclick={update}>{$t("settings.update.install")}</button>
      {:else if stage === "ready"}
        <button type="button" class="btn btn-primary" onclick={restartIntoAppUpdate}>{$t("settings.update.restart")}</button>
      {:else}
        <button type="button" class="btn btn-secondary" onclick={retry}>{$t("update_prompt.retry")}</button>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .update-prompt {
    position: fixed;
    right: 20px;
    bottom: 20px;
    z-index: 900;
    width: 280px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    border-radius: var(--radius-panel);
    background: var(--bg-menu);
    box-shadow: var(--shadow-popover);
    animation: update-prompt-in 0.25s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .update-prompt-text { display: flex; flex-direction: column; gap: 4px; padding-right: 24px; }
  .update-prompt-text strong { color: var(--color-text-main); font-size: 13px; font-weight: 600; }
  .update-prompt-text span { color: var(--color-text-muted); font-size: 12px; line-height: 1.5; }
  .update-prompt-close { position: absolute; top: 8px; right: 8px; }
  .update-prompt-bar { position: relative; height: 4px; border-radius: 2px; overflow: hidden; background: var(--bg-hover); }
  .update-prompt-bar::after {
    content: "";
    position: absolute;
    inset: 0 65% 0 0;
    border-radius: inherit;
    background: var(--accent);
    animation: update-prompt-progress 1.4s ease-in-out infinite;
  }
  @keyframes update-prompt-in { from { opacity: 0; transform: translateY(8px); } }
  @keyframes update-prompt-progress { from { transform: translateX(-100%); } to { transform: translateX(290%); } }
  @media (prefers-reduced-motion: reduce) {
    .update-prompt { animation: none; }
    .update-prompt-bar::after { animation: none; inset: 0; opacity: 0.5; }
  }
</style>
