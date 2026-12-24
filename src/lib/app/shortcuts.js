// Purpose: Translate app-wide key presses into shell actions.

const VIEW_KEYS = /** @type {Record<string, string>} */ ({
  1: "dashboard", 2: "agents", 3: "rules", 4: "skills", 5: "mcp", 6: "config", 7: "discover", ",": "settings",
});
const SCALE_KEYS = /** @type {Record<string, string>} */ ({ "=": "larger", "+": "larger", "-": "smaller", 0: "reset" });

/**
 * @param {KeyboardEvent} event
 * @returns {{ type: "view" | "scale" | "refresh", value: string } | null}
 */
export function shortcutAction(event) {
  if (!event.metaKey || event.ctrlKey || event.altKey || event.isComposing) return null;
  const key = event.key.toLowerCase();
  if (SCALE_KEYS[key]) return { type: "scale", value: SCALE_KEYS[key] };
  if (event.shiftKey) return null;
  if (VIEW_KEYS[key]) return { type: "view", value: VIEW_KEYS[key] };
  return key === "r" ? { type: "refresh", value: "" } : null;
}
