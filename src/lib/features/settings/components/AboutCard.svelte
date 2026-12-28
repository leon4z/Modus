<script>
  // Purpose: Say which Modus this is, keep it up to date, and lead to its pages on the web.
  import icon from "../../../../../docs/assets/icon.png";
  import devIcon from "../../../../../src-tauri/icons/dev-dock.png";
  import previewIcon from "../../../../../src-tauri/icons/preview-dock.png";
  import {
    appUpdateFailureKey,
    appUpdateState,
    restartIntoAppUpdate,
    runAppUpdateCheck,
    skipAvailableAppUpdate,
    updateAndRestart,
  } from "$lib/features/appUpdates/index.js";
  import { applicationName, locale, t } from "$lib/shared/i18n/index.js";

  /** @type {{ runtimeInfo: any, ready: boolean, failed: boolean, onOpenPage: (url: string, action: string) => void }} */
  let { runtimeInfo, ready, failed, onOpenPage } = $props();

  const GITHUB = "https://github.com/leon4z/Modus";
  const FEEDBACK = `${GITHUB}/issues/new/choose`;
  const WEBSITE = "https://modus.byleon.app/";
  /** These two come with a margin, the other one fills its square. @type {Record<string, string>} */
  const EDITION_ICONS = { "Modus Preview": previewIcon, "Modus Dev": devIcon };
  const editionIcon = EDITION_ICONS[applicationName()];

  let runtimeShape = $derived(String(runtimeInfo?.shape || "release"));
  let showRuntimeMarker = $derived(runtimeShape === "development-sandbox" || runtimeShape === "pre-release");
  let showRuntimeDiagnostic = $derived(failed && (isFrontendDevBuild() || applicationName() !== "Modus"));
  let updateEligible = $derived(ready && !failed && runtimeInfo.canCheckForUpdates
    && $appUpdateState.canCheck && runtimeInfo.updateChannel === $appUpdateState.channel);
  let hasCurrentCandidate = $derived(updateEligible && $appUpdateState.availableUpdate?.channel === runtimeInfo.updateChannel);
  let appUpdateBusy = $derived($appUpdateState.status === "checking" || $appUpdateState.status === "downloading" || $appUpdateState.status === "installing");
  let showInstallUpdateAction = $derived(hasCurrentCandidate && Boolean($appUpdateState.availableUpdate?.version) && !appUpdateBusy && !["failed", "restart_needed"].includes($appUpdateState.status));
  let showRestartUpdateAction = $derived(updateEligible && $appUpdateState.status === "restart_needed");
  // All test versions share one page, which describes the newest.
  let version = $derived(String($appUpdateState.currentVersion || ""));
  let notesUrl = $derived(`${GITHUB}/releases${!version ? "" : version.includes("-test.") ? "/tag/modus-test" : `/tag/${appUpdateVersionLabel()}`}`);

  function isFrontendDevBuild() {
    return Boolean(import.meta.env?.DEV);
  }

  function runtimeMarkerLabel() {
    if (showRuntimeDiagnostic) return $t("settings.runtime.unavailable.label");
    if (runtimeShape === "pre-release") return $t("settings.runtime.pre_release.label");
    return $t("settings.runtime.development_sandbox.label");
  }

  function runtimeMarkerDescription() {
    if (showRuntimeDiagnostic) return $t("settings.runtime.unavailable.desc");
    if (runtimeShape === "pre-release") return $t("settings.runtime.pre_release.desc");
    return $t("settings.runtime.development_sandbox.desc");
  }

  function appUpdateVersionLabel() {
    const version = String($appUpdateState.currentVersion || "0.1.0");
    return version.startsWith("v") ? version : `v${version}`;
  }

  /** @param {string} channel */
  function appUpdateChannelLabel(channel) {
    if (channel === "test") return $t("settings.update.channel.test");
    if (channel === "stable") return $t("settings.update.channel.stable");
    return $t("settings.update.channel.disabled");
  }

  function appUpdateStatusText() {
    const state = $appUpdateState;
    const update = hasCurrentCandidate ? state.availableUpdate : null;
    if (failed) return $t("settings.update.failure_unknown");
    if (!updateEligible || state.status === "disabled") return $t("settings.update.status_disabled");
    if (state.status === "checking") return $t("settings.update.status_checking");
    if (state.status === "current") return $t("settings.update.status_current");
    if (state.status === "skipped") return $t("settings.update.status_skipped");
    if (state.status === "downloading") return $t("settings.update.status_downloading");
    if (state.status === "installing") return $t("settings.update.status_installing");
    if (state.status === "restart_needed") {
      return $t(state.lastFailureSummary === "restart" ? "settings.update.restart_failed" : "settings.update.status_restart_needed");
    }
    if (state.status === "changed" && update?.version) {
      return $t("settings.update.status_changed", { version: update.version, channel: appUpdateChannelLabel(state.channel) });
    }
    if (state.status === "failed") return $t(appUpdateFailureKey(state));
    if (update?.version) {
      return $t("settings.update.status_available", {
        version: update.version,
        channel: appUpdateChannelLabel(update.channel || state.channel),
      });
    }
    return "";
  }

  function appUpdateStatusTone() {
    const status = $appUpdateState.status;
    if (!$appUpdateState.canCheck || status === "disabled") return "muted";
    if (status === "failed") return "failed";
    if (status === "restart_needed") return "restart";
    if (status === "available" || $appUpdateState.availableUpdate?.version) return "available";
    return "muted";
  }

  async function checkForUpdate() {
    if (!updateEligible || appUpdateBusy) return;
    await runAppUpdateCheck("manual");
  }
</script>

<section class="about" aria-label={$t("settings.tab.about")}>
  <img src={editionIcon || icon} class:full={!editionIcon} width="72" height="72" alt="" />
  <div class="info">
    <div class="name">
      <h3>{applicationName()}</h3>
      {#if showRuntimeMarker || showRuntimeDiagnostic}<span class="settings-runtime-badge">{runtimeMarkerLabel()}</span>{/if}
    </div>
    <div class="version">{appUpdateVersionLabel()} · {$t("settings.about.license")}</div>
    <p class="tagline">{$t("settings.about.tagline")}</p>
    <p>{$t("settings.about.intro")}</p>
    {#if showRuntimeMarker || showRuntimeDiagnostic}
      <div class="settings-runtime-desc" data-testid="settings-runtime-marker">{runtimeMarkerDescription()}</div>
    {/if}
    {#if appUpdateStatusText()}
      <div class={`settings-update-status settings-update-status--${appUpdateStatusTone()}`} data-testid="settings-update-status">{appUpdateStatusText()}</div>
    {/if}
    <div class="links">
      <button type="button" class="settings-action-btn" onclick={() => onOpenPage(notesUrl, "settings_release_notes_open")}>{$t("settings.about.notes")}</button>
      <button type="button" class="settings-action-btn" onclick={() => onOpenPage($locale === "zh" ? `${WEBSITE}zh/` : WEBSITE, "settings_website_open")}>{$t("settings.about.website")}</button>
      <button type="button" class="settings-action-btn" onclick={() => onOpenPage(FEEDBACK, "settings_feedback_open")}>{$t("settings.action.feedback")}</button>
      <button type="button" class="settings-action-btn" onclick={() => onOpenPage(GITHUB, "settings_project_github_open")}>{$t("settings.about.star")}</button>
    </div>
  </div>
  <div class="updates">
    {#if showInstallUpdateAction}<button type="button" class="settings-action-btn" onclick={skipAvailableAppUpdate}>{$t("settings.update.skip")}</button>{/if}
    <button type="button" class="settings-action-btn" disabled={!updateEligible || appUpdateBusy} onclick={checkForUpdate}>
      {$t($appUpdateState.status === "checking" ? "settings.update.checking" : "settings.action.check_update")}
    </button>
    {#if showInstallUpdateAction}<button type="button" class="settings-action-btn primary" onclick={updateAndRestart}>{$t("settings.update.install")}</button>{/if}
    {#if showRestartUpdateAction}<button type="button" class="settings-action-btn primary" onclick={restartIntoAppUpdate}>{$t("settings.update.restart")}</button>{/if}
  </div>
</section>

<style>
  .about { display: flex; align-items: flex-start; gap: 14px; padding: 16px; border-radius: var(--radius-panel); background: var(--bg-group); }
  img { flex: none; }
  img.full { box-sizing: border-box; padding: 7px; }
  .info { display: flex; flex-direction: column; flex: 1; gap: 4px; min-width: 0; padding-top: 6px; }
  .name { display: flex; align-items: center; gap: 8px; }
  h3 { margin: 0; font-size: 15px; font-weight: 600; }
  .version { font-size: 12px; color: var(--color-text-muted); }
  p { margin: 0; font-size: 12px; line-height: 1.5; }
  .tagline { margin-top: 6px; font-size: 13px; font-weight: 500; }
  .links { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
  .updates { display: flex; flex: none; gap: 8px; }
  .settings-runtime-badge { max-width: 140px; padding: 2px 7px; border-radius: 999px; background: color-mix(in srgb, var(--accent) 8%, transparent); color: var(--accent); font-size: 11px; line-height: 1.4; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .settings-runtime-desc { color: var(--color-text-muted); font-size: 11px; line-height: 1.4; overflow-wrap: anywhere; }
  .settings-update-status { max-width: 560px; color: var(--color-text-muted); font-size: 11px; line-height: 1.45; overflow-wrap: anywhere; }
  .settings-update-status--available { color: var(--color-warning); }
  .settings-update-status--failed { color: var(--color-danger); }
  .settings-update-status--restart { color: var(--color-success); }
</style>
