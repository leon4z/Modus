// Purpose: Create a static Tauri updater manifest for GitHub Release assets.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";
import { mkdirSync } from "node:fs";
import { stageMacOS } from "./stage-macos-update.js";

const repo = "leon4z/Modus";
const channelTags = {
  stable: "latest",
  test: "modus-test",
};

function fail(message) {
  console.error(`[updater-manifest] ${message}`);
  process.exit(1);
}

function argValue(name) {
  const index = process.argv.indexOf(`--${name}`);
  if (index === -1) return "";
  return String(process.argv[index + 1] || "");
}

function currentPlatformKey() {
  if (process.platform === "darwin" && process.arch === "arm64") return "darwin-aarch64";
  if (process.platform === "darwin" && process.arch === "x64") return "darwin-x86_64";
  if (process.platform === "win32" && process.arch === "x64") return "windows-x86_64";
  if (process.platform === "linux" && process.arch === "x64") return "linux-x86_64";
  fail(`unsupported updater platform ${process.platform}/${process.arch}`);
}

const channel = argValue("channel");
if (!channel) fail("--channel is required");
const version = argValue("version");
const artifactPath = argValue("artifact");
const signaturePath = argValue("signature");
const outPath = argValue("out") || "latest.json";
const platform = argValue("platform") || currentPlatformKey();

if (!Object.hasOwn(channelTags, channel)) fail(`unknown channel ${channel}`);
if (!version) fail("--version is required");
if (!artifactPath) fail("--artifact is required");
if (!signaturePath) fail("--signature is required");

const artifact = resolve(artifactPath);
const signature = resolve(signaturePath);
if (!existsSync(artifact)) fail(`artifact not found: ${artifactPath}`);
if (!existsSync(signature)) fail(`signature not found: ${signaturePath}`);

const releaseTag = channelTags[channel];
function makeManifest(artifactName, signatureFile) {
  const route = channel === "stable" ? "latest/download" : `download/${releaseTag}`;
  return {
    version,
    notes: channel === "test" ? "Modus Preview update." : "Modus update.",
    pub_date: new Date().toISOString(),
    platforms: {
      [platform]: {
        signature: readFileSync(signatureFile, "utf8").trim(),
        url: `https://github.com/${repo}/releases/${route}/${encodeURIComponent(artifactName)}`,
      },
    },
  };
}

if (platform.startsWith("darwin-")) {
  if (argValue("out")) fail("macOS uses --stage-dir instead of --out");
  const stage = stageMacOS({
    channel, version, platform, artifact, signature, installer: argValue("installer"),
    stageDir: argValue("stage-dir"), makeManifest,
  });
  console.log(`[updater-manifest] verified and staged ${stage}`);
} else {
  const output = resolve(outPath);
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, JSON.stringify(makeManifest(basename(artifact), signature), null, 2) + "\n");
  console.log(`[updater-manifest] wrote ${output}`);
}
