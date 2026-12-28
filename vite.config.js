import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";

import { macosEdition } from "./scripts/macos-edition.js";

const host = process.env.TAURI_DEV_HOST;
const macOS = ["darwin", "macos"].includes(process.env.TAURI_ENV_PLATFORM || process.platform);
const displayName = macOS ? macosEdition(process.env.MODUS_RUNTIME ?? "release").name : "Modus";

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [sveltekit()],
  define: process.env.VITEST ? {} : { "import.meta.env.MODUS_APP_NAME": JSON.stringify(displayName) },
  resolve: {
    conditions: ["browser"],
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.js"],
    include: ["src/**/*.{test,spec}.{js,ts}"],
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    // The About tab shows the icon of this edition from where the packages take it.
    fs: { allow: ["docs/assets", "src-tauri/icons"] },
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
