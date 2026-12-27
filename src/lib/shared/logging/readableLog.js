// Purpose: Turn a JSON Lines log into short lines in local time, newest first. Exports keep the original.

/** @param {number} value */
const two = (value) => String(value).padStart(2, "0");

/** The date is kept: files are split by UTC day, so one can hold two local days. @param {Date} at */
function localTime(at) {
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}:${two(at.getSeconds())}`;
}

/** @param {unknown} value */
function isBlank(value) {
  return value === null || value === undefined || value === ""
    || (typeof value === "object" && !Object.keys(/** @type {object} */ (value)).length);
}

/** @param {string} line */
function readableLine(line) {
  /** @type {any} */
  let record;
  try {
    record = JSON.parse(line);
  } catch {
    return line;
  }
  const at = new Date(record?.timestamp);
  if (!record || typeof record !== "object" || Number.isNaN(at.getTime())) return line;
  const { timestamp, level, category, action, result, ...rest } = record;
  const head = [localTime(at), level && String(level).toUpperCase(), category, action, result].filter((part) => !isBlank(part));
  const details = Object.entries(rest)
    .filter(([, value]) => !isBlank(value))
    .map(([key, value]) => `${key}=${typeof value === "object" ? JSON.stringify(value) : value}`);
  return [...head, ...details].join("  ");
}

/**
 * `truncated` means only the end of the file was read, so its first line may be cut off.
 * @param {string} content @param {boolean} [truncated]
 */
export function readableLog(content, truncated = false) {
  const lines = content.split("\n");
  if (truncated && !lines[0].startsWith("{")) lines.shift();
  return lines.filter((line) => line.trim()).map(readableLine).reverse().join("\n");
}
