// Purpose: Show or open a real file outside the app, for every feature that displays one.
import { invoke } from "$lib/shared/api/invoke.js";

let openedElsewhere = false;

/** @param {string} path */
export async function revealInFinder(path) {
  const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
  return revealItemInDir(path);
}

/** @param {string} path */
export async function openInTextEditor(path) {
  await invoke("open_in_text_editor", { path });
  openedElsewhere = true;
}

/** True once after a file went to another editor, so coming back can reread the page. */
export function takeOpenedElsewhere() {
  const opened = openedElsewhere;
  openedElsewhere = false;
  return opened;
}
