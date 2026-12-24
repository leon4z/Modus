const ICON_WIDTH = 36;
/** Narrowest icon button: a 16px icon with 4px on each side. */
const ICON_MIN_WIDTH = 24;
const TRACK_PADDING = 2;
const GAP = 2;

/**
 * Width of each unselected icon button, so that they fit in one row next to the selected name.
 * Below the minimum the capsule wraps.
 * @param {number} availableWidth
 * @param {number} toolCount
 * @param {number} selectedWidth
 * @returns {number}
 */
export function toolSelectorIconWidth(availableWidth, toolCount, selectedWidth) {
  if (!(availableWidth > 0) || !(toolCount > 1)) return ICON_WIDTH;
  const inner = availableWidth - TRACK_PADDING * 2 - selectedWidth;
  const width = Math.floor(inner / (toolCount - 1)) - GAP;
  return Math.min(ICON_WIDTH, Math.max(ICON_MIN_WIDTH, width));
}
