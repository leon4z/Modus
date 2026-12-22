// Purpose: Apply macOS-only branding on top of the portable Tauri configuration.
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** @param {string | undefined} runtime */
export function macosEdition(runtime) {
  if (runtime === "pre-release") return { name: "Modus Preview", icon: "preview" };
  if (runtime === "development-sandbox") return { name: "Modus Dev", icon: "dev" };
  if (runtime === "release") return { name: "Modus", icon: "icon" };
  throw new Error("Unknown Modus edition");
}

/** @param {string} selected @param {string} command */
export function launchEdition(selected, command) {
  // Pin both the generic npm entry and named builds without reading shell overrides.
  const runtime = selected === "auto" ? (command === "dev" ? "development-sandbox" : "release") : selected;
  macosEdition(runtime);
  if (command === "dev" && runtime === "release") throw new Error("Use a development or Preview identity for dev");
  return runtime;
}

/** @param {string} runtime @param {string} command @param {NodeJS.Platform} [platform] */
export function editionOverlay(runtime, command, platform = process.platform) {
  if (platform !== "darwin" || runtime === "release") return null;
  const { name, icon } = macosEdition(runtime);
  // Tauri sets the Dock image directly in dev. Packaged apps get their mask from macOS.
  const artwork = command === "dev" ? `${icon}-dock` : icon;
  const base = JSON.parse(readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "../src-tauri/tauri.conf.json"), "utf8"));
  // Tauri merge patches replace the entire windows array, including the title bar options.
  return {
    productName: name,
    app: { windows: base.app.windows.map((/** @type {Record<string,unknown>} */ window) => ({ ...window, title: name })) },
    bundle: { icon: [`icons/${artwork}.png`, `icons/${artwork}.icns`] },
  };
}
