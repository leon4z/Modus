// @ts-nocheck
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const logger = vi.hoisted(() => ({ logAppEvent: vi.fn() }));
vi.mock("$lib/shared/logging/appLogger.js", () => logger);

import { describeError, recordUnhandledErrors } from "../unhandledErrors.js";

function reject(reason) {
  window.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason }));
}

describe("unhandled errors", () => {
  let stop;
  beforeEach(() => { logger.logAppEvent.mockClear(); stop = recordUnhandledErrors(); });
  afterEach(() => stop());

  it("records the kind and place without the message", () => {
    const error = new TypeError("Bearer sk-private in /Users/visual/notes.js");
    error.stack = "TypeError: Bearer sk-private in /Users/visual/notes.js\nopen@tauri://localhost/_app/chunks/a1.js:3:120\n    at run (http://localhost/src/B.svelte?v=1:9:2)";
    expect(describeError(error)).toBe("TypeError a1.js:3:120 B.svelte:9:2");
    expect(describeError("secret text")).toBe("string");
    expect(describeError({ name: "secret text!" })).toBe("object");
    expect(describeError(undefined)).toBe("undefined");
  });

  it("records each place once and stops at the limit", () => {
    for (let i = 0; i < 2; i += 1) window.dispatchEvent(new ErrorEvent("error", { error: { name: "RangeError" } }));
    expect(logger.logAppEvent).toHaveBeenCalledTimes(1);
    for (let i = 0; i < 40; i += 1) reject({ name: "Error", stack: `f@tauri://localhost/x.js:${i}:1` });
    expect(logger.logAppEvent).toHaveBeenCalledTimes(20);
    window.dispatchEvent(new ErrorEvent("error", { message: "ResizeObserver loop" }));
    expect(logger.logAppEvent).toHaveBeenCalledTimes(20);
  });
});
