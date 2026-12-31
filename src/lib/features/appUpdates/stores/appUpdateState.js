// Purpose: Share Modus app update state between the app shell, sidebar, and Settings.
import { derived, get, writable } from "svelte/store";
import { confirmDiscard, hasUnsavedChanges } from "$lib/shared/unsavedChanges.js";
import {
  checkAppUpdate,
  getAppUpdateState,
  installAppUpdate,
  restartAppForUpdate,
  setAutoUpdateCheckEnabled,
  skipAppUpdate,
} from "$lib/features/appUpdates/api/appUpdates.js";

const DEFAULT_STATE = {
  status: "idle",
  channel: "disabled",
  canCheck: false,
  autoCheck: true,
  source: null,
  currentVersion: "0.1.0",
  availableUpdate: null,
  lastStartupCheckAt: null,
  lastSuccessfulCheckAt: null,
  lastFailureAt: null,
  lastFailureSummary: null,
};

const LOCAL_TRANSIENT_STATUSES = new Set(["downloading", "installing"]);
const NON_ACTIONABLE_AVAILABLE_STATUSES = new Set(["downloading", "installing", "restart_needed", "skipped"]);

/** @param {any} raw */
export function normalizeAppUpdateState(raw) {
  const input = raw && typeof raw === "object" ? raw : {};
  return {
    ...DEFAULT_STATE,
    ...input,
    status: String(input.status || DEFAULT_STATE.status),
    channel: String(input.channel || DEFAULT_STATE.channel),
    canCheck: input.canCheck === true && ["stable", "test"].includes(input.channel),
    autoCheck: input.autoCheck !== false,
    availableUpdate: input.canCheck === true && ["stable", "test"].includes(input.channel)
      && input.availableUpdate?.channel === input.channel ? input.availableUpdate : null,
    lastFailureSummary: input.lastFailureSummary || null,
  };
}

export const appUpdateState = writable(normalizeAppUpdateState(null));

export const appUpdateAvailable = derived(
  appUpdateState,
  ($state) => Boolean($state?.availableUpdate?.version) && !NON_ACTIONABLE_AVAILABLE_STATUSES.has($state.status)
);

/** @param {unknown} error */
function errorMessage(error) {
  if (error && typeof error === "object" && "message" in error) {
    return String(error.message);
  }
  return String(error);
}

export async function loadAppUpdateState() {
  const next = normalizeAppUpdateState(await getAppUpdateState());
  const current = get(appUpdateState);
  if (shouldKeepLocalAppUpdateState(current, next)) {
    return current;
  }
  appUpdateState.set(next);
  return next;
}

/** @param {any} current @param {any} next */
function shouldKeepLocalAppUpdateState(current, next) {
  if (LOCAL_TRANSIENT_STATUSES.has(current?.status)) return true;
  return current?.status === "restart_needed";
}

/**
 * @param {"startup" | "manual"} reason
 */
export async function runAppUpdateCheck(reason) {
  const current = get(appUpdateState);
  if (!current.canCheck || LOCAL_TRANSIENT_STATUSES.has(current.status)) return current;
  const shouldRestoreRestartNeeded = current.status === "restart_needed";
  appUpdateState.set({ ...current, status: "checking", lastFailureSummary: null });
  try {
    const next = normalizeAppUpdateState(await checkAppUpdate(reason));
    const resolved = shouldRestoreRestartNeeded ? restoreRestartNeededState(current, next) : next;
    appUpdateState.set(resolved);
    return resolved;
  } catch (error) {
    if (shouldRestoreRestartNeeded) {
      const restored = {
        ...current,
        status: "restart_needed",
        lastFailureSummary: errorMessage(error),
      };
      appUpdateState.set(restored);
      return restored;
    }
    const failed = {
      ...get(appUpdateState),
      status: "failed",
      lastFailureSummary: errorMessage(error),
    };
    appUpdateState.set(failed);
    return failed;
  }
}

/** @param {any} current @param {any} next */
function restoreRestartNeededState(current, next) {
  return {
    ...next,
    status: "restart_needed",
    availableUpdate: current.availableUpdate || next.availableUpdate || null,
    lastFailureSummary: next.lastFailureSummary || null,
  };
}

export async function installAvailableAppUpdate() {
  const current = get(appUpdateState);
  if (!current.canCheck || !current.availableUpdate || current.status === "checking"
    || NON_ACTIONABLE_AVAILABLE_STATUSES.has(current.status)) return current;
  const candidateId = current.availableUpdate.candidateId || "";
  appUpdateState.set({ ...current, status: "downloading", lastFailureSummary: null });
  try {
    const next = normalizeAppUpdateState(await installAppUpdate(candidateId, () => {
      appUpdateState.update((state) => state.status === "downloading" ? { ...state, status: "installing" } : state);
    }));
    // An install that returns an offer needs a fresh decision, even for the same version.
    if (next.status === "available" && next.availableUpdate) next.status = "changed";
    appUpdateState.set(next);
    return next;
  } catch (error) {
    const failed = {
      ...get(appUpdateState),
      status: "failed",
      lastFailureSummary: errorMessage(error),
    };
    appUpdateState.set(failed);
    return failed;
  }
}

/** One confirmation covers the restart too, unless a draft was started in the meantime. */
export async function updateAndRestart() {
  const next = await installAvailableAppUpdate();
  if (next.status === "restart_needed" && !get(hasUnsavedChanges)) await restartIntoAppUpdate();
}

/** @param {any} state */
export function appUpdateFailureKey(state) {
  const failure = state?.lastFailureSummary;
  return ["source", "candidate", "destination", "download", "package", "install"].includes(failure)
    ? "settings.update.failure_" + failure
    : "settings.update.status_failed";
}

export async function skipAvailableAppUpdate() {
  const current = get(appUpdateState);
  if (!current.canCheck || !current.availableUpdate || current.status === "checking"
    || NON_ACTIONABLE_AVAILABLE_STATUSES.has(current.status)) return current;
  try {
    const next = normalizeAppUpdateState(await skipAppUpdate());
    appUpdateState.set(next);
    return next;
  } catch (error) {
    const failed = {
      ...get(appUpdateState),
      status: "failed",
      lastFailureSummary: errorMessage(error),
    };
    appUpdateState.set(failed);
    return failed;
  }
}

/** @param {boolean} enabled */
export async function changeAutoUpdateCheck(enabled) {
  await setAutoUpdateCheckEnabled(enabled);
  appUpdateState.update((state) => ({ ...state, autoCheck: enabled }));
}

export async function restartIntoAppUpdate() {
  const state = get(appUpdateState);
  if (!state.canCheck || state.status !== "restart_needed") return;
  // Restarting bypasses the quit guard.
  if (!(await confirmDiscard())) return;
  try {
    await restartAppForUpdate();
  } catch {
    appUpdateState.set({ ...state, lastFailureSummary: "restart" });
  }
}
