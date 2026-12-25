// Purpose: Let other pages choose the file the Rules page opens with.
import { writable } from "svelte/store";

/** @type {import("svelte/store").Writable<{ toolId: string, path: string } | null>} */
export const requestedRule = writable(null);
