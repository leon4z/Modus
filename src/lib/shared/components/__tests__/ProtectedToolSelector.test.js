import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$lib/shared/components/ToolIcon.svelte", async () => {
  const mod = await import("../../../../test/stubs/EmptyStub.svelte");
  return { default: mod.default };
});

import ProtectedToolSelector from "$lib/shared/components/ProtectedToolSelector.svelte";

const tools = [
  { id: "openclaw", name: "OpenClaw" },
  { id: "claude-code", name: "Claude Code" },
  { id: "codex", name: "Codex" },
];

/** @type {undefined | (() => void)} */
let resizeCallback;
/** @type {Element[]} */
let observedElements = [];

describe("ProtectedToolSelector", () => {
  beforeEach(() => {
    resizeCallback = undefined;
    observedElements = [];
    vi.stubGlobal("ResizeObserver", class {
      /** @param {() => void} callback */
      constructor(callback) {
        resizeCallback = callback;
      }
      /** @param {Element} element */
      observe(element) {
        observedElements.push(element);
      }
      disconnect() {}
    });
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
      callback(0);
      return 1;
    });
    vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {});
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("names only the selected agent and gives the others a tooltip", async () => {
    const onSelect = vi.fn();
    const user = userEvent.setup();
    render(ProtectedToolSelector, { props: { tools, activeToolId: "codex", ariaLabel: "Agents", onSelect } });

    const group = screen.getByRole("group", { name: "Agents" });
    expect(observedElements).toContain(group);
    expect(observedElements).toContain(group.parentElement);
    const codex = screen.getByRole("button", { name: "Codex" });
    const claude = screen.getByRole("button", { name: "Claude Code" });
    expect(codex).toHaveAttribute("aria-pressed", "true");
    expect(codex).toHaveTextContent("Codex");
    expect(claude).not.toHaveTextContent("Claude Code");
    expect([...document.querySelectorAll('[role="tooltip"]')].map((node) => node.textContent)).toEqual(["OpenClaw", "Claude Code"]);

    await user.click(claude);
    expect(onSelect).toHaveBeenCalledWith("claude-code");
  });

  it("narrows icon buttons so every agent stays inside a small window", async () => {
    const many = Array.from({ length: 21 }, (_, i) => ({ id: `tool-${i}`, name: `Tool ${i}` }));
    const { container } = render(ProtectedToolSelector, { props: { tools: many, activeToolId: "tool-0", ariaLabel: "Agents" } });
    const group = screen.getByRole("group", { name: "Agents" });
    const parent = /** @type {HTMLElement} */ (group.parentElement);
    parent.style.paddingLeft = "20px";
    parent.style.paddingRight = "20px";
    Object.defineProperty(parent, "clientWidth", { configurable: true, value: 780 });
    const measured = /** @type {HTMLElement} */ (container.querySelector(".tool-selector-capsule__measure")).children[3];
    Object.defineProperty(measured, "offsetWidth", { configurable: true, value: 120 });

    resizeCallback?.();
    await waitFor(() => expect(group.style.getPropertyValue("--tool-icon-width")).toBe("28px"));
  });
});
