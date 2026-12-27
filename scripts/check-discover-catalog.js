#!/usr/bin/env node

// Purpose: Check that everything in the Discover catalogs still exists and can be added. Needs the network,
// so it runs before a release and not with the other checks.
import { gunzipSync } from "node:zlib";
import { CATALOG } from "../src/lib/features/discover/domain/catalog.js";
import { PUBLISHERS, publisherOfSkill } from "../src/lib/features/discover/domain/publishers.js";
import { SERVERS } from "../src/lib/features/discover/domain/serverCatalog.js";

/** The app refuses larger downloads, see `fetch.rs`. */
const LARGEST_ARCHIVE = 60 * 1024 * 1024;

/** Folders and names of all SKILL.md files. @param {Buffer} tar */
function skillFolders(tar) {
  /** @type {Map<string, string>} */
  const found = new Map();
  for (let at = 0; at + 512 <= tar.length; ) {
    const path = tar.toString("utf8", at, at + 100).replace(/\0.*$/s, "");
    const prefix = tar.toString("utf8", at + 345, at + 500).replace(/\0.*$/s, "");
    const size = parseInt(tar.toString("ascii", at + 124, at + 136), 8) || 0;
    if (`${prefix}/${path}`.endsWith("/SKILL.md")) {
      const text = tar.toString("utf8", at + 512, at + 512 + size);
      const name = text.match(/^---\r?\n[\s\S]*?^name:\s*["']?([^\s"']+)/m)?.[1];
      const folder = `${prefix && `${prefix}/`}${path}`.split("/").slice(1, -1).join("/");
      if (name) found.set(folder, name);
    }
    at += 512 + Math.ceil(size / 512) * 512;
  }
  return found;
}

const repos = [...new Set(CATALOG.map((row) => row.repo))];
const problems = (await Promise.all(repos.map(async (repo) => {
  const response = await fetch(`https://github.com/${repo}/archive/HEAD.tar.gz`);
  if (!response.ok) return [`${repo}: ${response.status}`];
  const archive = Buffer.from(await response.arrayBuffer());
  if (archive.length > LARGEST_ARCHIVE) return [`${repo}: too large to add`];
  const folders = skillFolders(gunzipSync(archive));
  const names = new Set(folders.values());
  return CATALOG.filter((row) => row.repo === repo && !(row.folder ? folders.get(row.folder) === row.skill : names.has(row.skill)))
    .map((row) => `${repo}: ${row.skill} is gone`);
}))).flat();

const ids = CATALOG.map((row) => `${row.repo}/${row.skill}`);
problems.push(...ids.filter((id, at) => ids.indexOf(id) !== at).map((id) => `${id} is listed twice`));
problems.push(...CATALOG.filter((row) => !publisherOfSkill(row)).map((row) => `${row.repo}: ${row.skill} has no publisher`));
problems.push(...PUBLISHERS.flatMap((one) => one.servers.filter((id) => !SERVERS.some((server) => server.id === id)).map((id) => `${one.name}: no server ${id}`)));

/** Codex keeps its list on GitHub next to the plugins. */
const PLUGIN_LISTS = /** @type {Record<string, string>} */ ({
  "claude-code": "anthropics/claude-plugins-official/HEAD/.claude-plugin/marketplace.json",
  codex: "openai/plugins/HEAD/.agents/plugins/marketplace.json",
});
let plugins = 0;
for (const [agent, path] of Object.entries(PLUGIN_LISTS)) {
  const response = await fetch(`https://raw.githubusercontent.com/${path}`);
  const listed = new Set(response.ok ? (await response.json()).plugins.map((/** @type {{ name: string }} */ plugin) => plugin.name) : []);
  if (!listed.size) problems.push(`${agent}: no plugin list (${response.status})`);
  for (const one of PUBLISHERS) {
    for (const name of one.plugins[agent] || []) {
      plugins += 1;
      if (listed.size && !listed.has(name)) problems.push(`${one.name}: ${agent} plugin ${name} is gone`);
    }
  }
}

/** An online server answers the first message, or asks to sign in. @param {string} url */
async function serverProblem(url) {
  const response = await fetch(url, {
    method: "POST", signal: AbortSignal.timeout(30_000),
    headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "modus-check", version: "1" } } }),
  });
  if (response.status === 401) return "";
  return response.ok && (await response.text()).includes('"protocolVersion"') ? "" : `${response.status}`;
}

/** @param {string} address */
async function packageProblem(address) {
  const name = address.replace(/(.)@[^/@]+$/, "$1");
  const response = await fetch(`https://registry.npmjs.org/${name}/latest`, { signal: AbortSignal.timeout(30_000) });
  if (!response.ok) return `${response.status}`;
  return (await response.json()).deprecated ? "deprecated" : "";
}

problems.push(...(await Promise.all(SERVERS.flatMap((server) => server.ways.map(async (way) => {
  const target = way.url || way.args.find((arg) => !arg.startsWith("-")) || "";
  const problem = await (way.url ? serverProblem(target) : packageProblem(target)).catch((cause) => String(cause));
  return problem ? `${server.name}: ${target}: ${problem}` : "";
})))).filter(Boolean));

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`${CATALOG.length} Skills in ${repos.length} repositories are still there, with ${SERVERS.length} MCP servers and ${plugins} plugins of ${PUBLISHERS.length} publishers.`);
