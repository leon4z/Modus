import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { locate, spotlight } from "../spotlight.js";

/** @param {string} name */
function row(name) {
  const node = document.createElement("div");
  node.dataset.locate = name;
  node.scrollIntoView = vi.fn();
  return node;
}

const flush = () => vi.advanceTimersByTimeAsync(0);

describe("spotlight", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(async () => {
    await vi.advanceTimersByTimeAsync(10_000);
    vi.useRealTimers();
    vi.unstubAllGlobals();
    document.body.replaceChildren();
  });

  it("highlights every match at once, scrolls to the first and fades", () => {
    const [a, b, other] = [row("link"), row("link"), row("hook")];
    document.body.append(a, b, other);
    locate("link");
    expect(a).toHaveAttribute("data-spotlight");
    expect(b).toHaveAttribute("data-spotlight");
    expect(other).not.toHaveAttribute("data-spotlight");
    expect(a.scrollIntoView).toHaveBeenCalledWith({ block: "center", behavior: "smooth" });
    expect(b.scrollIntoView).not.toHaveBeenCalled();
    vi.advanceTimersByTime(3000);
    expect(document.querySelector("[data-spotlight]")).toBeNull();
  });

  it("waits for a page that is still loading, but not for long", async () => {
    locate("/a/config.json");
    const late = row("/a/config.json");
    document.body.append(late);
    await flush();
    expect(late).toHaveAttribute("data-spotlight");

    locate("gone");
    await vi.advanceTimersByTimeAsync(6000);
    const tooLate = row("gone");
    document.body.append(tooLate);
    await flush();
    expect(tooLate).not.toHaveAttribute("data-spotlight");
  });

  it("drops an earlier request when another one follows", async () => {
    locate("first");
    locate("second");
    const [first, second] = [row("first"), row("second")];
    document.body.append(first);
    await flush();
    expect(first).not.toHaveAttribute("data-spotlight");
    document.body.append(second);
    await flush();
    expect(second).toHaveAttribute("data-spotlight");
  });

  it("jumps without smooth scrolling when motion is reduced", () => {
    vi.stubGlobal("matchMedia", () => ({ matches: true }));
    const node = row("a");
    document.body.append(node);
    spotlight([node]);
    expect(node.scrollIntoView).toHaveBeenCalledWith({ block: "center", behavior: "auto" });
  });
});
