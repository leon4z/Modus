// Purpose: Tell the native side when quitting would lose a draft, and answer when it asks.
import { listen } from "@tauri-apps/api/event";
import { invoke } from "$lib/shared/api/invoke.js";

/** @param {boolean} unsaved */
export async function setUnsavedChanges(unsaved) {
  return invoke("set_unsaved_changes", { unsaved });
}

export async function quitDiscardingChanges() {
  return invoke("quit_discarding_changes");
}

/** @param {() => void} onRequest @returns {Promise<() => void>} */
export async function listenForHeldQuit(onRequest) {
  return listen("modus-quit-held", onRequest);
}
