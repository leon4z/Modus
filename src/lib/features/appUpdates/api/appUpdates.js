// Purpose: Keep Modus app update command wrappers in one frontend domain API.
import { listen } from "@tauri-apps/api/event";
import { invoke } from "$lib/shared/api/invoke.js";

export async function getAppUpdateState() {
  return invoke("get_app_update_state");
}

/**
 * @param {"startup" | "manual"} reason
 */
export async function checkAppUpdate(reason) {
  return invoke("check_app_update", { reason });
}

/**
 * @param {string} candidateId
 * @param {number} attempt
 * @param {() => void} onInstalling
 * @param {(progress: { received: number, total: number | null }) => void} onProgress
 */
export async function installAppUpdate(candidateId, attempt, onInstalling, onProgress) {
  const stopListening = await Promise.all([
    listen("modus-update-installing", onInstalling),
    listen("modus-update-progress", (event) => onProgress(/** @type {any} */ (event.payload))),
  ]);
  try {
    return await invoke("install_app_update", { candidateId, attempt });
  } finally {
    stopListening.forEach((stop) => stop());
  }
}

/** @param {number} attempt the one given to installAppUpdate */
export async function cancelAppUpdate(attempt) {
  return invoke("cancel_app_update", { attempt });
}

export async function skipAppUpdate() {
  return invoke("skip_app_update");
}

/** @param {boolean} enabled */
export async function setAutoUpdateCheckEnabled(enabled) {
  return invoke("set_auto_update_check_enabled", { enabled });
}

export async function restartAppForUpdate() {
  return invoke("restart_app_for_update");
}
