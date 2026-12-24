import { describe, expect, it } from "vitest";

import { toolSelectorIconWidth } from "$lib/shared/utils/toolSelectorCapsule.js";

describe("tool selector capsule geometry", () => {
  it("shrinks icon buttons to fit one row beside the selected name, down to a minimum", () => {
    expect(toolSelectorIconWidth(0, 21, 120)).toBe(36);
    expect(toolSelectorIconWidth(500, 1, 120)).toBe(36);
    expect(toolSelectorIconWidth(1000, 21, 120)).toBe(36);
    expect(toolSelectorIconWidth(740, 21, 120)).toBe(28);
    expect(4 + 120 + 20 * (28 + 2)).toBeLessThanOrEqual(740);
    expect(toolSelectorIconWidth(740, 60, 120)).toBe(24);
  });
});
