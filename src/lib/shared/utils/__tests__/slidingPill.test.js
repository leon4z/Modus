import { afterEach, describe, expect, it } from "vitest";
import { slidingPill } from "../slidingPill.js";

/** @param {HTMLElement} el @param {Record<string, number>} box */
function layout(el, box) {
  for (const [key, value] of Object.entries(box)) Object.defineProperty(el, key, { value, configurable: true });
}

function capsule(measured = true) {
  const node = document.createElement("div");
  const buttons = [0, 1].map((index) => {
    const button = document.createElement("button");
    node.append(button);
    if (measured) layout(button, { offsetLeft: 2 + index * 60, offsetTop: 2, offsetWidth: 60, offsetHeight: 28 });
    return button;
  });
  buttons[0].className = "active";
  document.body.append(node);
  return { node, buttons };
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("slidingPill", () => {
  afterEach(() => document.body.replaceChildren());

  it("places the pill without motion, then slides it to a new selection", async () => {
    const { node, buttons } = capsule();
    const action = slidingPill(node);
    expect(node.dataset.pill).toBe("still");
    expect(node.style.getPropertyValue("--pill-x")).toBe("2px");

    buttons[0].className = "";
    buttons[1].className = "active";
    await flush();
    expect(node.dataset.pill).toBe("slide");
    expect(node.style.getPropertyValue("--pill-x")).toBe("62px");
    action.destroy();
  });

  it("follows a relabelled item without sliding", async () => {
    const { node, buttons } = capsule();
    const action = slidingPill(node);
    layout(buttons[0], { offsetWidth: 90 });
    buttons[0].append("longer");
    await flush();
    expect(node.dataset.pill).toBe("still");
    expect(node.style.getPropertyValue("--pill-w")).toBe("90px");
    action.destroy();
  });

  it("leaves the buttons' own background when nothing can be measured or selected", async () => {
    const hidden = capsule(false);
    slidingPill(hidden.node).destroy();
    expect(hidden.node.hasAttribute("data-pill")).toBe(false);

    const { node, buttons } = capsule();
    const action = slidingPill(node);
    buttons[0].className = "";
    await flush();
    expect(node.hasAttribute("data-pill")).toBe(false);
    action.destroy();
  });
});
