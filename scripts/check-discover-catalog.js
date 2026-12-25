#!/usr/bin/env node

// Purpose: Check that every Skill in the Discover catalog still exists on GitHub. Needs the network,
// so it runs before a release and not with the other checks.
import { gunzipSync } from "node:zlib";
import { CATALOG } from "../src/lib/features/discover/domain/catalog.js";
import { FEATURED } from "../src/lib/features/discover/domain/discover.js";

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

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`${CATALOG.length} Skills in ${repos.length} repositories are still there.`);
