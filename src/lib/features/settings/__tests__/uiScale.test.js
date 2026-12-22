// @ts-nocheck
import { get } from "svelte/store";
import { beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ getUiScale: vi.fn(), setUiScale: vi.fn() }));
vi.mock("$lib/features/settings/api/settings.js", () => api);

import { changeUiScale, loadUiScale, stepUiScale, uiScale } from "$lib/features/settings/stores/uiScale.js";

const pageFactor = () => document.documentElement.style.getPropertyValue("--ui-scale");

describe("interface scale", () => {
  beforeEach(async () => {
    api.setUiScale.mockReset().mockResolvedValue(undefined);
    api.getUiScale.mockResolvedValue("standard");
    await loadUiScale();
  });

  it("falls back to standard when the saved value is unknown", async () => {
    api.getUiScale.mockResolvedValue("huge");
    await loadUiScale();
    expect(get(uiScale)).toBe("standard");
    expect(pageFactor()).toBe("1");
  });

  it("steps through the sizes and stops at both ends", async () => {
    await stepUiScale(1);
    await stepUiScale(1);
    await stepUiScale(1);
    expect(api.setUiScale.mock.calls).toEqual([["large"], ["xlarge"]]);
    expect(pageFactor()).toBe("1.25");
  });

  it("returns to the previous size when saving fails", async () => {
    api.setUiScale.mockRejectedValue(new Error("disk full"));
    await expect(changeUiScale("large")).rejects.toThrow("disk full");
    expect(get(uiScale)).toBe("standard");
    expect(pageFactor()).toBe("1");
  });
});
