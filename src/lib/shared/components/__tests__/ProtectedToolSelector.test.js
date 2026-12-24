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

/** @type {(() => void)[]} */
let resizeCallbacks = [];

describe("ProtectedToolSelector", () => {
  beforeEach(() => {
    resizeCallbacks = [];
    vi.stubGlobal("ResizeObserver", class {
      /** @param {() => void} callback */
      constructor(callback) {
        resizeCallbacks.push(callback);
      }
      observe() {}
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

  /** @param {HTMLElement} container @param {number} room @param {number} full @param {number} [longest] */
  function resize(container, room, full, longest = 0) {
    const group = screen.getByRole("group", { name: "Agents" });
    const copy = /** @type {HTMLElement} */ (container.querySelector(".tool-selector-capsule__measure"));
    Object.defineProperty(group.parentElement, "clientWidth", { configurable: true, value: room });
    Object.defineProperty(copy, "offsetWidth", { configurable: true, value: full });
    Object.defineProperty(copy.children[0], "offsetWidth", { configurable: true, value: longest });
    resizeCallbacks.forEach((callback) => callback());
    return group;
  }

  const tooltips = () => [...document.querySelectorAll('[role="tooltip"]')].map((node) => node.textContent);

  it("shows every name while there is room", async () => {
    const onSelect = vi.fn();
    const user = userEvent.setup();
    const { container } = render(ProtectedToolSelector, { props: { tools, activeToolId: "codex", ariaLabel: "Agents", onSelect } });
    resize(container, 320, 320);
    for (const tool of tools) expect(screen.getByRole("button", { name: tool.name })).toHaveTextContent(tool.name);
    expect(tooltips()).toEqual([]);

    await user.click(screen.getByRole("button", { name: "Claude Code" }));
    expect(onSelect).toHaveBeenCalledWith("claude-code");
  });

  it("keeps only the selected name when the names do not fit, and brings them back", async () => {
    const { container, rerender } = render(ProtectedToolSelector, { props: { tools, activeToolId: "codex", ariaLabel: "Agents" } });
    resize(container, 319, 320);
    const claude = screen.getByRole("button", { name: "Claude Code" });
    const codex = screen.getByRole("button", { name: "Codex" });
    await waitFor(() => expect(claude).not.toHaveTextContent("Claude Code"));
    expect(codex).toHaveTextContent("Codex");
    expect(tooltips()).toEqual(["OpenClaw", "Claude Code"]);

    await rerender({ activeToolId: "claude-code" });
    expect(claude).toHaveTextContent("Claude Code");
    expect(codex).not.toHaveTextContent("Codex");

    resize(container, 320, 320);
    await waitFor(() => expect(codex).toHaveTextContent("Codex"));
  });

  it("narrows icon buttons so every agent stays inside a small window", async () => {
    const many = Array.from({ length: 21 }, (_, i) => ({ id: `tool-${i}`, name: `Tool ${i}` }));
    const { container } = render(ProtectedToolSelector, { props: { tools: many, activeToolId: "tool-0", ariaLabel: "Agents" } });
    const parent = /** @type {HTMLElement} */ (screen.getByRole("group", { name: "Agents" }).parentElement);
    parent.style.paddingLeft = "20px";
    parent.style.paddingRight = "20px";
    const group = resize(container, 780, 2400, 120);
    await waitFor(() => expect(group.style.getPropertyValue("--tool-icon-width")).toBe("28px"));
  });
});
