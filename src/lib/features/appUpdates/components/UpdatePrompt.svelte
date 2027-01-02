<script>
  // Purpose: Offer a new version in the corner, then update and restart from a single click.
  import { X } from "lucide-svelte";
  import { t } from "$lib/shared/i18n/index.js";
  import {
    appUpdateFailureKey,
    appUpdateProgress,
    appUpdateState,
    cancelAvailableAppUpdate,
    restartIntoAppUpdate,
    runAppUpdateCheck,
    updateAndRestart,
  } from "$lib/features/appUpdates/stores/appUpdateState.js";

  /** @type {{ visible?: boolean }} */
  let { visible = true } = $props();

  // Closing hides one stage of one version until the next launch. The sidebar tag stays.
  let dismissed = $state("");

  let version = $derived($appUpdateState.availableUpdate?.version || "");
  let stage = $derived.by(() => {
    const { autoCheck, canCheck, installFailed, status } = $appUpdateState;
    if (!canCheck) return "";
    if (status === "downloading" || status === "installing") return "progress";
    if (status === "restart_needed") return "ready";
    if (status === "failed") return installFailed ? "failed" : "";
    // Without automatic checks, a version found earlier only shows in the sidebar and Settings.
    return autoCheck && version && status !== "skipped" ? "offer" : "";
  });
  let key = $derived(`${stage}:${version}`);

</script>

{#if visible && stage && key !== dismissed}
  <section class="update-prompt" role="status" aria-live="polite">
    <div class="update-prompt-text" class:wide={stage === "progress"}>
      <strong>
        {#if stage === "offer"}{$t("update_prompt.offer", { version })}
        {:else if stage === "progress"}{$t("update_prompt.progress", { version })}
        {:else if stage === "ready"}{$t("update_prompt.ready")}
        {:else}{$t("update_prompt.failed")}{/if}
      </strong>
      <span>
        {#if stage === "offer"}{$t("update_prompt.offer_hint")}
        {:else if stage === "progress"}{$t("settings.update.status_" + $appUpdateState.status)}
          <!-- Hidden from screen readers, which would read out every change. The bar carries the value. -->
          {#if $appUpdateProgress}<span class="update-prompt-size" aria-hidden="true">{$appUpdateProgress.text}</span>{/if}
        {:else if stage === "ready"}{$t($appUpdateState.lastFailureSummary === "restart" ? "settings.update.restart_failed" : "update_prompt.ready_hint")}
        {:else}{$t(appUpdateFailureKey($appUpdateState))}{/if}
      </span>
    </div>
    {#if stage === "progress"}
      <div
        class="update-prompt-bar"
        class:measured={$appUpdateProgress?.percent !== undefined}
        role="progressbar"
        aria-label={$t("settings.update.status_downloading")}
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={$appUpdateProgress?.percent}
        style:--done={`${$appUpdateProgress?.percent ?? 0}%`}
      ></div>
      <button type="button" class="btn btn-secondary" disabled={$appUpdateState.status !== "downloading"} onclick={cancelAvailableAppUpdate}>{$t("confirm.cancel")}</button>
    {:else}
      <button type="button" class="btn-close update-prompt-close" aria-label={$t("update_prompt.later")} onclick={() => { dismissed = key; }}><X size={14} /></button>
      {#if stage === "offer"}
        <button type="button" class="btn btn-primary" disabled={$appUpdateState.status === "checking"} onclick={updateAndRestart}>{$t("settings.update.install")}</button>
      {:else if stage === "ready"}
        <button type="button" class="btn btn-primary" onclick={restartIntoAppUpdate}>{$t("settings.update.restart")}</button>
      {:else}
        <button type="button" class="btn btn-secondary" onclick={() => runAppUpdateCheck("manual")}>{$t("update_prompt.retry")}</button>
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
  .update-prompt-text.wide { padding-right: 0; }
  .update-prompt-text strong { color: var(--color-text-main); font-size: 13px; font-weight: 600; }
  .update-prompt-text span { color: var(--color-text-muted); font-size: 12px; line-height: 1.5; }
  .update-prompt-size { float: right; font-variant-numeric: tabular-nums; }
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
  .update-prompt-bar.measured::after { inset: 0 auto 0 0; width: var(--done); animation: none; transition: width 0.2s linear; }
  @keyframes update-prompt-in { from { opacity: 0; transform: translateY(8px); } }
  @keyframes update-prompt-progress { from { transform: translateX(-100%); } to { transform: translateX(290%); } }
  @media (prefers-reduced-motion: reduce) {
    .update-prompt { animation: none; }
    .update-prompt-bar:not(.measured)::after { animation: none; inset: 0; opacity: 0.5; }
    .update-prompt-bar.measured::after { transition: none; }
  }
</style>
