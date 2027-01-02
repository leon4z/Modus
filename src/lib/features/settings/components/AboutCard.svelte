<script>
  // Purpose: Say which Modus this is, keep it up to date, and lead to its pages on the web.
  import { ArrowUpRight, Clock, Globe, MessageSquare, RefreshCw, Scale, Tag } from "lucide-svelte";
  import GitHubMark from "./GitHubMark.svelte";
  import icon from "../../../../../docs/assets/icon.png";
  import devIcon from "../../../../../src-tauri/icons/dev-dock.png";
  import previewIcon from "../../../../../src-tauri/icons/preview-dock.png";
  import {
    appUpdateFailureKey,
    appUpdateProgress,
    appUpdateState,
    cancelAvailableAppUpdate,
    changeAutoUpdateCheck,
    restartIntoAppUpdate,
    runAppUpdateCheck,
    skipAvailableAppUpdate,
    updateAndRestart,
  } from "$lib/features/appUpdates/index.js";
  import { applicationName, locale, t } from "$lib/shared/i18n/index.js";

  /** @type {{ runtimeInfo: any, ready: boolean, failed: boolean, onOpenPage: (url: string, action: string) => void, onSaveFailed: (error: unknown) => void }} */
  let { runtimeInfo, ready, failed, onOpenPage, onSaveFailed } = $props();
  let autoCheckSaving = $state(false);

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

  let links = $derived([
    { icon: Tag, title: $t("settings.about.notes"), target: version ? appUpdateVersionLabel() : "GitHub Releases", url: notesUrl, action: "settings_release_notes_open" },
    { icon: Globe, title: $t("settings.about.website"), target: "modus.byleon.app", url: $locale === "zh" ? `${WEBSITE}zh/` : WEBSITE, action: "settings_website_open" },
    { icon: MessageSquare, title: $t("settings.action.feedback"), target: "GitHub Issues", url: FEEDBACK, action: "settings_feedback_open" },
    { icon: GitHubMark, title: "GitHub", target: "leon4z/Modus", url: GITHUB, action: "settings_project_github_open" },
    { icon: Scale, title: $t("settings.about.license"), target: "GPL-3.0", url: `${GITHUB}/blob/main/LICENSE`, action: "settings_license_open" },
  ]);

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
    if (state.status === "downloading") return [$t("settings.update.status_downloading"), $appUpdateProgress?.text].filter(Boolean).join(" ");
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

  /** @param {HTMLInputElement} input */
  async function changeAutoCheck(input) {
    const enabled = input.checked;
    autoCheckSaving = true;
    try {
      await changeAutoUpdateCheck(enabled);
    } catch (error) {
      input.checked = !enabled;
      onSaveFailed(error);
    } finally {
      autoCheckSaving = false;
    }
  }
</script>

<section aria-label={$t("settings.tab.about")}>
  <div class="settings-group-card identity">
    <img src={editionIcon || icon} class:full={!editionIcon} width="72" height="72" alt="" />
    <div class="info">
      <div class="name">
        <h3>{applicationName()}</h3>
        {#if showRuntimeMarker || showRuntimeDiagnostic}<span class="settings-runtime-badge">{runtimeMarkerLabel()}</span>{/if}
      </div>
      <div class="version">{appUpdateVersionLabel()}</div>
      <p>{$t("settings.about.tagline")}</p>
      {#if showRuntimeMarker || showRuntimeDiagnostic}
        <div class="settings-runtime-desc" data-testid="settings-runtime-marker">{runtimeMarkerDescription()}</div>
      {/if}
    </div>
  </div>

  <h3 class="settings-group-title">{$t("settings.about.updates")}</h3>
  <div class="settings-group-card">
    <div class="settings-list-row updates">
      <div class="settings-row-left">
        <div class="settings-icon"><Clock size={18} /></div>
        <div class="settings-info">
          <div class="settings-title">{$t("settings.about.auto_check")}</div>
          <div class="settings-desc">{$t("settings.about.auto_check_desc")}</div>
        </div>
      </div>
      <div class="settings-row-right">
        <label class="st-toggle">
          <input
            type="checkbox"
            checked={$appUpdateState.autoCheck}
            aria-label={$t("settings.about.auto_check")}
            disabled={!updateEligible || autoCheckSaving}
            onchange={(event) => changeAutoCheck(/** @type {HTMLInputElement} */ (event.currentTarget))}
          />
          <span class="st-toggle-slider"></span>
        </label>
      </div>
    </div>
    <div class="settings-divider"></div>
    <div class="settings-list-row updates">
      <div class="settings-row-left">
        <div class="settings-icon"><RefreshCw size={18} /></div>
        <div class="settings-info">
          <div class="settings-title">{$t("settings.about.software_update")}</div>
          {#if appUpdateStatusText()}
            <div class={`settings-desc settings-update-status settings-update-status--${appUpdateStatusTone()}`} data-testid="settings-update-status">{appUpdateStatusText()}</div>
          {/if}
        </div>
      </div>
      <div class="settings-row-right">
        {#if showInstallUpdateAction}<button type="button" class="settings-action-btn" onclick={skipAvailableAppUpdate}>{$t("settings.update.skip")}</button>{/if}
        <button type="button" class="settings-action-btn" disabled={!updateEligible || appUpdateBusy} onclick={checkForUpdate}>
          {$t($appUpdateState.status === "checking" ? "settings.update.checking" : "settings.action.check_update")}
        </button>
        {#if showInstallUpdateAction}<button type="button" class="settings-action-btn primary" onclick={updateAndRestart}>{$t("settings.update.install")}</button>{/if}
        {#if updateEligible && $appUpdateState.status === "downloading"}<button type="button" class="settings-action-btn" onclick={cancelAvailableAppUpdate}>{$t("confirm.cancel")}</button>{/if}
        {#if showRestartUpdateAction}<button type="button" class="settings-action-btn primary" onclick={restartIntoAppUpdate}>{$t("settings.update.restart")}</button>{/if}
      </div>
    </div>
  </div>

  <h3 class="settings-group-title">{$t("settings.about.links")}</h3>
  <div class="settings-group-card">
    {#each links as link, index (link.action)}
      {#if index > 0}<div class="settings-divider"></div>{/if}
      <button type="button" class="settings-list-row link" aria-label={link.title} onclick={() => onOpenPage(link.url, link.action)}>
        <span class="settings-row-left"><span class="settings-icon"><link.icon size={18} /></span><span class="settings-title">{link.title}</span></span>
        <span class="target">{link.target}<ArrowUpRight size={14} aria-hidden="true" /></span>
      </button>
    {/each}
  </div>
</section>

<style>
  .identity { flex-direction: row; align-items: center; gap: 14px; padding: 16px; }
  img { flex: none; }
  img.full { box-sizing: border-box; padding: 7px; }
  .info { display: flex; flex-direction: column; flex: 1; gap: 4px; min-width: 0; }
  .name { display: flex; align-items: center; gap: 8px; }
  .name h3 { margin: 0; font-size: 15px; font-weight: 600; }
  .version { font-size: 12px; color: var(--color-text-muted); }
  p { margin: 4px 0 0; font-size: 13px; line-height: 1.5; }
  .updates { gap: 16px; }
  .link { width: 100%; padding-block: 8px; gap: 16px; border: 0; background: none; color: var(--color-text-main); font: inherit; text-align: left; cursor: pointer; }
  .link:hover { background: var(--bg-hover); }
  .link:focus-visible { outline-offset: -2px; border-radius: var(--radius-panel); }
  .target { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; color: var(--color-text-muted); }
  .settings-runtime-badge { max-width: 140px; padding: 2px 7px; border-radius: 999px; background: color-mix(in srgb, var(--accent) 8%, transparent); color: var(--accent); font-size: 11px; line-height: 1.4; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .settings-runtime-desc { color: var(--color-text-muted); font-size: 11px; line-height: 1.4; overflow-wrap: anywhere; }
  .settings-update-status { line-height: 1.45; overflow-wrap: anywhere; }
  .settings-update-status--available { color: var(--color-warning); }
  .settings-update-status--failed { color: var(--color-danger); }
  .settings-update-status--restart { color: var(--color-success); }
</style>
