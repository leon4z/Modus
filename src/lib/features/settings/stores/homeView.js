// Purpose: Remember whether the home page lists agents as cards or as a table.
import { writable } from "svelte/store";

const KEY = "modus.home.view";
export const HOME_VIEWS = ["cards", "table"];

function saved() {
  try {
    const value = localStorage.getItem(KEY) || "";
    return HOME_VIEWS.includes(value) ? value : HOME_VIEWS[0];
  } catch {
    return HOME_VIEWS[0];
  }
}

export const homeView = writable(saved());

/** @param {string} view */
export function changeHomeView(view) {
  homeView.set(view);
  try {
    localStorage.setItem(KEY, view);
  } catch {
    /* The choice lasts until the app closes. */
  }
}
