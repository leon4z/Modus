// Purpose: Tell a capsule how much room it has and how much its names need.

/** @param {HTMLElement} element */
function contentWidth(element) {
  const style = getComputedStyle(element);
  const padding = (Number.parseFloat(style.paddingLeft) || 0) + (Number.parseFloat(style.paddingRight) || 0);
  return Math.max(0, element.clientWidth - padding);
}

/** Room taken by what sits beside the capsule in the same row. @param {HTMLElement} row @param {Element} capsule */
function takenBeside(row, capsule) {
  const others = Array.from(row.children).filter((child) => child !== capsule && /** @type {HTMLElement} */ (child).offsetWidth > 0);
  const gap = Number.parseFloat(getComputedStyle(row).columnGap) || 0;
  return others.reduce((total, child) => total + /** @type {HTMLElement} */ (child).offsetWidth + gap, 0);
}

/**
 * Svelte action for the hidden copy of a capsule that always shows every name. The copy keeps its
 * width whatever the capsule shows, so the result cannot flip back and forth. The row around the
 * capsule must not take its width from its content, or the names never come back.
 * @param {HTMLElement} copy
 * @param {(size: { available: number, full: number, longest: number }) => void} onMeasure
 */
export function capsuleFit(copy, onMeasure) {
  const capsule = /** @type {HTMLElement} */ (copy.parentElement);
  const row = /** @type {HTMLElement} */ (capsule.parentElement);
  const layout = getComputedStyle(row);
  const beside = layout.display.includes("flex") && !layout.flexDirection.startsWith("column");
  let frame = 0;

  const schedule = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      const widths = Array.from(copy.children, (child) => /** @type {HTMLElement} */ (child).offsetWidth);
      const available = contentWidth(row) - (beside ? takenBeside(row, capsule) : 0);
      if (available > 0) onMeasure({ available, full: copy.offsetWidth, longest: Math.max(0, ...widths) });
    });
  };

  const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(schedule);
  observer?.observe(row);
  observer?.observe(copy);
  schedule();
  return {
    destroy() {
      observer?.disconnect();
      cancelAnimationFrame(frame);
    },
  };
}
