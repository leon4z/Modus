// @ts-nocheck
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it, vi } from "vitest";
import { get } from "svelte/store";
import { editionOverlay, launchEdition, macosEdition } from "../../../../scripts/macos-edition.js";
import { locale, t } from "../i18n/index.js";

afterEach(() => {
  vi.unstubAllEnvs();
  locale.set("zh");
});

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../../../..");

function readJson(path) {
  return JSON.parse(readFileSync(resolve(repoRoot, path), "utf8"));
}

describe("Tauri runtime flavor configs", () => {
  it("preserves portable defaults and separates native identifiers", () => {
    const releaseConfig = readJson("src-tauri/tauri.conf.json");
    const devConfig = readJson("src-tauri/tauri.dev.conf.json");
    const preReleaseConfig = readJson("src-tauri/tauri.pre-release.conf.json");

    expect(releaseConfig.productName).toBe("Modus");
    expect(devConfig.productName).toBe("Modus");
    expect(preReleaseConfig.productName).toBe("Modus");

    expect(releaseConfig.identifier).toBe("com.leon4z.modus");
    expect(devConfig.identifier).toBe("com.leon4z.modus.dev");
    expect(preReleaseConfig.identifier).toBe("com.leon4z.modus.pre-release");
    expect(new Set([
      releaseConfig.identifier,
      devConfig.identifier,
      preReleaseConfig.identifier,
    ]).size).toBe(3);
  });

  it.each([
    ["development-sandbox", "Modus Dev", "dev"],
    ["pre-release", "Modus Preview", "preview"],
  ])("binds native branding and translations for %s", (runtime, name, icon) => {
    const overlay = editionOverlay(runtime, "build", "darwin");
    expect(overlay.productName).toBe(name);
    expect(overlay.app.windows[0]).toEqual({ ...readJson("src-tauri/tauri.conf.json").app.windows[0], title: name });
    expect(editionOverlay(runtime, "build", "linux")).toBeNull();
    expect(overlay.bundle.icon).toEqual([`icons/${icon}.png`, `icons/${icon}.icns`]);
    const artwork = readFileSync(resolve(repoRoot, "src-tauri", overlay.bundle.icon[1]));
    expect(artwork.subarray(0, 4).toString()).toBe("icns");
    expect(artwork.equals(readFileSync(resolve(repoRoot, "src-tauri/icons/icon.icns")))).toBe(false);
    vi.stubEnv("MODUS_APP_NAME", name);
    for (const lang of ["en", "zh"]) {
      locale.set(lang);
      for (const key of ["settings.title.about", "settings.update.status_restart_needed", "onboarding.subtitle", "onboarding.new_tool_desc"]) {
        expect(get(t)(key)).toContain(name);
      }
    }
  });

  it.each([
    ["pre-release", "preview"],
    ["development-sandbox", "dev"],
  ])("uses separate Dock artwork only for macOS dev launches of %s", (runtime, icon) => {
    const dev = editionOverlay(runtime, "dev", "darwin");
    const packaged = editionOverlay(runtime, "build", "darwin");
    expect(dev.bundle.icon).toEqual([`icons/${icon}-dock.png`, `icons/${icon}-dock.icns`]);
    expect(packaged.bundle.icon).toEqual([`icons/${icon}.png`, `icons/${icon}.icns`]);
    expect(dev.app).toEqual(packaged.app);
    expect(editionOverlay(runtime, "dev", "linux")).toBeNull();
    for (const [index, file] of dev.bundle.icon.entries()) {
      const dock = readFileSync(resolve(repoRoot, "src-tauri", file));
      const original = readFileSync(resolve(repoRoot, "src-tauri", packaged.bundle.icon[index]));
      expect(dock.subarray(0, 4)).toEqual(original.subarray(0, 4));
      expect(dock.equals(original)).toBe(false);
    }
  });

  it.each(["pre-release", "development-sandbox", "unknown"])("ignores an inherited %s override during release builds", (value) => {
    vi.stubEnv("MODUS_RUNTIME", value);
    expect(launchEdition("release", "build")).toBe("release");
    expect(launchEdition("auto", "build")).toBe("release");
    expect(launchEdition("auto", "dev")).toBe("development-sandbox");
    expect(editionOverlay("release", "build", "darwin")).toBeNull();
    expect(() => macosEdition("unknown")).toThrow();
    expect(() => launchEdition("unknown", "build")).toThrow();
  });

  it("launch scripts bind runtime state to the matching native identifier", () => {
    const packageJson = readJson("package.json");

    for (const cmd of ["tauri:dev", "tauri:pre-release", "tauri:build:pre-release"]) {
      expect(packageJson.scripts[cmd]).toContain("scripts/tauri-edition.js");
    }
    expect(readJson("src-tauri/tauri.dev.conf.json").bundle.createUpdaterArtifacts).toBe(false);
    expect(packageJson.scripts.tauri).toContain("tauri-edition.js auto");
    expect(packageJson.scripts["tauri:build:release"]).toContain("tauri-edition.js release build");
    expect(packageJson.scripts["tauri:dev"]).toContain("tauri-edition.js development-sandbox dev");
    expect(packageJson.scripts["tauri:dev"]).toContain("--config src-tauri/tauri.dev.conf.json");
    expect(packageJson.scripts["tauri:pre-release"]).toContain("tauri-edition.js pre-release dev");
    expect(packageJson.scripts["tauri:pre-release"]).toContain("--config src-tauri/tauri.pre-release.conf.json");
  });
});
