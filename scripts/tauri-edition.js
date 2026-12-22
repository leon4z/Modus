// Purpose: Bind the chosen runtime to its native product name before Tauri builds or launches it.
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { editionOverlay, launchEdition } from "./macos-edition.js";

const [selected, ...args] = process.argv.slice(2);
const runtime = launchEdition(selected, args[0]);
if (selected === "auto" && args[0] === "dev") {
  args.push("--config", "src-tauri/tauri.dev.conf.json");
}
const overlay = editionOverlay(runtime, args[0]);
if (overlay) args.push("--config", JSON.stringify(overlay));
const cli = createRequire(import.meta.url).resolve("@tauri-apps/cli/tauri.js");
const child = spawnSync(process.execPath, [cli, ...args], {
  stdio: "inherit",
  env: { ...process.env, MODUS_RUNTIME: runtime },
});
if (child.error) throw child.error;
process.exitCode = child.status ?? 1;
