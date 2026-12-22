// Purpose: Keep the saved interface scale in step with the page, the setting and the zoom shortcuts.
import { get, writable } from "svelte/store";
import { getUiScale, setUiScale } from "../api/settings.js";

// The native side owns the same names and factors when it zooms the page and sizes the window.
const FACTORS = /** @type {Record<string, number>} */ ({ small: 0.9, standard: 1, large: 1.1, xlarge: 1.25 });
export const UI_SCALES = Object.keys(FACTORS);
export const uiScale = writable("standard");

/** The toolbar divides by this factor, because the system window buttons beside it never zoom. @param {string} scale */
function showScale(scale) {
  uiScale.set(scale);
  globalThis.document?.documentElement.style.setProperty("--ui-scale", String(FACTORS[scale]));
}

export async function loadUiScale() {
  const saved = await getUiScale().catch(() => "standard");
  showScale(UI_SCALES.includes(saved) ? saved : "standard");
}

/** @param {string} scale */
export async function changeUiScale(scale) {
  const previous = get(uiScale);
  if (scale === previous || !UI_SCALES.includes(scale)) return;
  showScale(scale);
  try {
    await setUiScale(scale);
  } catch (error) {
    if (get(uiScale) === scale) showScale(previous);
    throw error;
  }
}

/** @param {1 | -1} direction */
export function stepUiScale(direction) {
  const next = UI_SCALES[UI_SCALES.indexOf(get(uiScale)) + direction];
  return next ? changeUiScale(next) : Promise.resolve();
}
