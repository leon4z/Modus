// Purpose: Point out what the user came to a page for. app.css draws the highlight.

const HIGHLIGHT_MS = 2600;
/** The page may still be loading when it is asked for. After this, a late highlight would only confuse. */
const WAIT_MS = 5000;

/** @type {HTMLElement[]} */
let lit = [];
/** @type {ReturnType<typeof setTimeout> | undefined} */
let fading;
let stopWaiting = () => {};

function clear() {
  clearTimeout(fading);
  for (const node of lit) node.removeAttribute("data-spotlight");
  lit = [];
}

/** Highlights the elements for a moment and brings the first into view. Keyboard focus stays where it is. @param {HTMLElement[]} nodes */
export function spotlight(nodes) {
  clear();
  if (!nodes.length) return;
  const still = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
  nodes[0].scrollIntoView?.({ block: "center", behavior: still ? "auto" : "smooth" });
  lit = nodes;
  for (const node of nodes) node.setAttribute("data-spotlight", "");
  fading = setTimeout(clear, HIGHLIGHT_MS);
}

/** Highlights every element marked `data-locate` with this name, as soon as the page shows one. @param {string} name */
export function locate(name) {
  stopWaiting();
  const show = () => {
    const nodes = [.../** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll("[data-locate]"))]
      .filter((node) => node.dataset.locate === name);
    if (nodes.length) spotlight(nodes);
    return nodes.length > 0;
  };
  if (show()) return;
  const observer = new MutationObserver(() => { if (show()) stopWaiting(); });
  observer.observe(document.body, { subtree: true, childList: true });
  const timeout = setTimeout(() => stopWaiting(), WAIT_MS);
  stopWaiting = () => {
    observer.disconnect();
    clearTimeout(timeout);
    stopWaiting = () => {};
  };
}
