// Purpose: slide the selected background of a capsule control to the newly selected item.

const SELECTED = "button.active, button.is-active";

/**
 * Mirrors the selected button's box into CSS variables; app.css draws and animates the pill.
 * Until the box can be measured, buttons keep painting their own selected background.
 * @param {HTMLElement} node
 */
export function slidingPill(node) {
  /** @type {Element | null} */
  let previous = null;
  let box = "";

  const update = () => {
    const selected = /** @type {HTMLElement | null} */ (node.querySelector(SELECTED));
    if (!selected?.offsetWidth) {
      previous = null;
      box = "";
      node.removeAttribute("data-pill");
      return;
    }
    let x = 0;
    let y = 0;
    // Tooltip wrappers are positioned, so add up offsets until the capsule itself.
    for (let el = /** @type {HTMLElement | null} */ (selected); el && el !== node; el = /** @type {HTMLElement | null} */ (el.offsetParent)) {
      x += el.offsetLeft;
      y += el.offsetTop;
    }
    const next = [x, y, selected.offsetWidth, selected.offsetHeight].join(" ");
    if (next === box) return;
    // Only a change of selection slides; resizes and relabelled items follow at once.
    node.dataset.pill = previous && previous !== selected ? "slide" : "still";
    previous = selected;
    box = next;
    node.style.setProperty("--pill-x", `${x}px`);
    node.style.setProperty("--pill-y", `${y}px`);
    node.style.setProperty("--pill-w", `${selected.offsetWidth}px`);
    node.style.setProperty("--pill-h", `${selected.offsetHeight}px`);
  };

  // Offsets are only relative to the capsule when it is a positioned element.
  node.style.position = "relative";
  const mutations = new MutationObserver(update);
  mutations.observe(node, { subtree: true, childList: true, attributes: true, attributeFilter: ["class"] });
  const resizes = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(update);
  resizes?.observe(node);
  update();

  return {
    destroy() {
      mutations.disconnect();
      resizes?.disconnect();
    },
  };
}
