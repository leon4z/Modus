// Purpose: Pure rules for adding an MCP server: its name, its kinds, and what goes into a file.

/** Every tool accepts letters, digits and hyphens. DeepSeek Harness stops at 32 characters. */
const LONGEST_NAME = 32;

/** A short name for a server from the directory. @param {{ id: string, title: string }} server */
export function serverName({ id, title }) {
  const slug = (/** @type {string} */ text) => text.normalize("NFKD").toLowerCase()
    .replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "")
    .replace(/^mcp-(server-)?|(-server)?-mcp(-server)?$|-server$/g, "")
    .slice(0, LONGEST_NAME).replace(/-$/, "");
  return slug(title) || slug(id.split("/").pop() || "") || "mcp";
}

/** @param {any} way */
export function wayId(way) {
  return `${way.transport}:${way.url || way.args.join(" ")}`;
}

/** Labels for a card: how it runs, and what it asks for. @param {any} server @returns {string[]} */
export function serverTags(server) {
  const { ways } = server;
  if (!ways.length) return ["discover.server.tag.manual"];
  const inputs = ways[0].inputs;
  return [
    ways.some((/** @type {any} */ way) => way.url) && "discover.server.tag.online",
    ways.some((/** @type {any} */ way) => way.command) && "discover.server.tag.local",
    server.login && "discover.server.tag.login",
    inputs.some((/** @type {any} */ input) => input.required) ? "discover.server.tag.key"
      : inputs.length > 0 && "discover.server.tag.key_optional",
  ].filter((/** @type {any} */ tag) => typeof tag === "string");
}

/** What to write when a needed value is left for later. @param {any} input */
export function placeholder(input) {
  return `YOUR_${input.name.replace(/[^A-Za-z0-9]+/g, "_").toUpperCase()}`;
}

/**
 * The server as it goes to the backend.
 * @param {string} name @param {any} way @param {Record<string, string>} values What was typed, by input name.
 */
export function buildServer(name, way, values) {
  const headers = { ...way.headers };
  const env = { ...way.env };
  for (const input of way.inputs) {
    let typed = (values[input.name] || "").trim();
    // People often paste a token together with the word in front of it.
    if (input.before && typed.toLowerCase().startsWith(input.before.toLowerCase())) typed = typed.slice(input.before.length).trim();
    if (!typed && !input.required) continue;
    (input.place === "env" ? env : headers)[input.name] = `${input.before}${typed || placeholder(input)}${input.after}`;
  }
  return { name, transport: way.transport, url: way.url, headers, command: way.command, args: way.args, env };
}

const KNOWN_ERRORS = new Set([
  "mcp_exists", "mcp_no_sse", "mcp_not_preserved", "mcp_unreadable", "mcp_unsupported", "mcp_invalid", "mcp_name", "configuration_changed",
  "member_gone", "member_settings_linked",
]);

/** @param {unknown} cause */
export function serverErrorKey(cause) {
  return KNOWN_ERRORS.has(String(cause)) ? `discover.server.error.${cause}` : "discover.server.error.other";
}
