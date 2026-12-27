// Purpose: Arrange the ordinary configuration files of an agent for display.
import { clientSourceLabels, uniqueSourceFiles } from "$lib/features/tools/index.js";

const OPENCODE_LABELS = ["opencode-cli", "opencode-tui", "opencode-tui-jsonc"];
const OPENCODE_MAIN = ["config.json", "opencode.json", "opencode.jsonc"];

/** @param {any} file */
function fileName(file) {
  if (OPENCODE_LABELS.includes(file.id)) return file.label;
  return String(file.path || "").replace(/\\/g, "/").split("/").filter(Boolean).pop() || file.label || file.id;
}

/** One row for each file, whatever number of clients share it. @param {string} toolId @param {any[]} registered @returns {any[]} */
export function configItems(toolId, registered) {
  const clients = clientSourceLabels(toolId, registered);
  return uniqueSourceFiles(registered).map((/** @type {any} */ file) => ({
    ...file, name: fileName(file), origin: "personal", client: clients.get(file.path) || "",
  }));
}

/** The files OpenCode combines, in the order it reads them. @param {string} toolId @param {any[]} items @returns {string[]} */
export function combinedConfigs(toolId, items) {
  if (toolId !== "opencode") return [];
  const names = items.filter((item) => item.exists && OPENCODE_MAIN.includes(item.label)).map((item) => item.label);
  return names.length > 1 ? names : [];
}

/** What to say about a file that cannot be changed. @param {any} item */
export function configStatus(item) {
  if (!item.exists) return "missing";
  if (item.editable) return "";
  if (["read_only", "readable"].includes(item.access)) return "read_only";
  return ["unknown", "unsupported"].includes(item.access) ? item.access : "unavailable";
}
