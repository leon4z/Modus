// Purpose: Remember the chosen project while the user moves between agents and pages.
import { writable } from "svelte/store";

/** @type {import("svelte/store").Writable<string | null>} */
export const agentProject = writable(null);
