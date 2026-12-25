#!/usr/bin/env node

// Purpose: Check that every Skill and MCP server in the Discover catalogs still exists. Needs the network,
// so it runs before a release and not with the other checks.
import { gunzipSync } from "node:zlib";
import { CATALOG } from "../src/lib/features/discover/domain/catalog.js";
import { FEATURED } from "../src/lib/features/discover/domain/discover.js";
import { SERVERS } from "../src/lib/features/discover/domain/serverCatalog.js";

/** Names in the headers of all SKILL.md files. @param {Buffer} tar */
function skillNames(tar) {
  const names = new Set();
  for (let at = 0; at + 512 <= tar.length; ) {
    const path = tar.toString("utf8", at, at + 100).replace(/\0.*$/s, "");
    const prefix = tar.toString("utf8", at + 345, at + 500).replace(/\0.*$/s, "");
    const size = parseInt(tar.toString("ascii", at + 124, at + 136), 8) || 0;
    if (`${prefix}/${path}`.endsWith("/SKILL.md")) {
      const text = tar.toString("utf8", at + 512, at + 512 + size);
      const name = text.match(/^---\r?\n[\s\S]*?^name:\s*["']?([^\s"']+)/m)?.[1];
      if (name) names.add(name);
    }
    at += 512 + Math.ceil(size / 512) * 512;
  }
  return names;
}

const repos = [...new Set([...FEATURED, ...CATALOG.map((row) => row.repo)])];
const problems = (await Promise.all(repos.map(async (repo) => {
  const response = await fetch(`https://github.com/${repo}/archive/HEAD.tar.gz`);
  if (!response.ok) return [`${repo}: ${response.status}`];
  const names = skillNames(gunzipSync(Buffer.from(await response.arrayBuffer())));
  if (!names.size) return [`${repo}: no Skills`];
  return CATALOG.filter((row) => row.repo === repo && !names.has(row.skill)).map((row) => `${repo}: ${row.skill} is gone`);
}))).flat();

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
console.log(`${CATALOG.length} Skills in ${repos.length} repositories are still there, and ${SERVERS.length} MCP servers.`);
