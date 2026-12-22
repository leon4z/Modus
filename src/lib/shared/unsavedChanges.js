// Purpose: Let any editor with an unsaved draft hold back navigation and quitting until the user agrees to drop it.
import { derived, get, writable } from "svelte/store";

const holds = writable(0);
export const hasUnsavedChanges = derived(holds, (count) => count > 0);

/** @type {(() => Promise<boolean>) | null} */
let prompt = null;
let asking = false;

/** Call while a draft is dirty, normally as `$effect(() => isDirty ? holdUnsavedChanges() : undefined)`. @returns {() => void} */
export function holdUnsavedChanges() {
  holds.update((count) => count + 1);
  let held = true;
  return () => {
    if (!held) return;
    held = false;
    holds.update((count) => count - 1);
  };
}

/** The app shell owns the dialog, so it outlives the page being left. @param {(() => Promise<boolean>) | null} next */
export function setDiscardPrompt(next) {
  prompt = next;
}

/**
 * Resolves to true when it is safe to leave. Pass `dirty` when only one of several drafts would be lost.
 * @param {boolean} [dirty]
 */
export async function confirmDiscard(dirty = get(hasUnsavedChanges)) {
  if (!dirty) return true;
  if (!prompt || asking) return false;
  asking = true;
  try {
    return await prompt();
  } finally {
    asking = false;
  }
}
