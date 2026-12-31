// @ts-nocheck
import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";

// Icons and icon-only buttons.
const ALLOWED = [/:global\(svg\)/, /^\.(file-viewer-icon-btn|refresh-btn|icon-btn|icon-btn-tiny)$/, /::placeholder/, /:disabled/, /^\.end$/];

function dimmedMutedRules(source) {
  const css = source.replace(/\/\*[\s\S]*?\*\//g, "");
  return [...css.matchAll(/([^{};>]+)\{([^{}]*)\}/g)]
    .filter(([, , body]) => /(?:^|[\s;])color:\s*var\(--color-text-muted\)/.test(body) && /(?:^|[\s;])opacity:\s*0?\.\d/.test(body))
    .map(([, selector]) => selector.trim())
    .filter((selector) => !ALLOWED.some((pattern) => pattern.test(selector)));
}

describe("muted text", () => {
  it("is not dimmed further, because its color is already close to the readable limit", () => {
    const files = readdirSync("src", { recursive: true })
      .map((file) => `src/${file}`)
      .filter((file) => /\.(svelte|css)$/.test(file));
    const dimmed = files.flatMap((file) => dimmedMutedRules(readFileSync(file, "utf8")).map((selector) => `${file}: ${selector}`));
    expect(files.length).toBeGreaterThan(50);
    expect(dimmed).toEqual([]);
  });

  it("recognizes a dimmed rule", () => {
    expect(dimmedMutedRules(".note { color: var(--color-text-muted); opacity: 0.6; }")).toEqual([".note"]);
  });
});
