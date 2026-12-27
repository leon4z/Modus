#!/usr/bin/env node

// Purpose: Cargo never deletes old build results, so frequent changes fill the disk. This removes
// `src-tauri/target/debug` once it is larger than 10 GB, or at any size with `--all`. A rebuild takes about a minute.
import { spawnSync } from "node:child_process";
import { lstatSync, rmSync } from "node:fs";
import { resolve } from "node:path";

const LARGEST_GB = 10;
const cache = resolve(import.meta.dirname, "../src-tauri/target/debug");

/** Whether a build holds Cargo's lock or an app started from here is running. Unknown counts as yes. */
function inUse() {
  const lock = spawnSync("lsof", ["-t", `${cache}/.cargo-lock`], { encoding: "utf8" });
  const apps = spawnSync("pgrep", ["-f", `${cache}/`], { encoding: "utf8" });
  return Boolean(lock.error || apps.error || lock.stdout.trim() || apps.status !== 1);
}

const found = lstatSync(cache, { throwIfNoEntry: false });
if (found?.isDirectory()) {
  const size = Number(spawnSync("du", ["-sk", cache], { encoding: "utf8" }).stdout.split("\t")[0]) / 1024 ** 2;
  const text = `Build cache: ${size.toFixed(1)} GB`;
  if (!process.argv.includes("--all") && size <= LARGEST_GB) console.log(`${text}, kept.`);
  else if (inUse()) console.log(`${text}, in use, kept.`);
  else {
    rmSync(cache, { recursive: true, force: true });
    console.log(`${text}, removed.`);
  }
}
