// Purpose: Let other pages ask the Skills page to open one skill.
import { writable } from "svelte/store";

/**
 * `action` is empty, `compare`, or `add:` followed by the target agent.
 * @type {import("svelte/store").Writable<{ path: string, name: string, tab: string, action: string } | null>}
 */
export const requestedSkill = writable(null);
