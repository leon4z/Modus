// Purpose: Let other pages choose the server the MCP page opens with.
import { writable } from "svelte/store";

/** @type {import("svelte/store").Writable<{ toolId: string, path: string, name: string } | null>} */
export const requestedServer = writable(null);
