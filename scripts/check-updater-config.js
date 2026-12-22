// Purpose: Verify that release updater configuration keeps stable and test channels separated.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { editionOverlay } from "./macos-edition.js";
import { macosAssetNames } from "./stage-macos-update.js";

const repoRoot = fileURLToPath(new URL("..", import.meta.url));
const stableEndpoint = "https://github.com/leon4z/Modus/releases/latest/download/latest.json";
const testEndpoint = "https://github.com/leon4z/Modus/releases/download/modus-test/latest.json";

function fail(message) {
  console.error(`[updater-config] ${message}`);
  process.exit(1);
}

function readText(path) {
  return readFileSync(join(repoRoot, path), "utf8");
}

const tauriConfig = JSON.parse(readText("src-tauri/tauri.conf.json"));
const preReleaseConfig = JSON.parse(readText("src-tauri/tauri.pre-release.conf.json"));
const packageManifest = JSON.parse(readText("package.json"));
const updaterConfig = tauriConfig.plugins?.updater || {};
const configuredEndpoints = updaterConfig.endpoints || [];
const preReleaseUpdaterConfig = preReleaseConfig.plugins?.updater || {};
const preReleaseEndpoints = preReleaseUpdaterConfig.endpoints || [];

if (tauriConfig.bundle?.createUpdaterArtifacts !== true) {
  fail("bundle.createUpdaterArtifacts must be true");
}

if (typeof updaterConfig.pubkey !== "string" || updaterConfig.pubkey.trim().length < 32) {
  fail("plugins.updater.pubkey must contain the public update signing key");
}

if (updaterConfig.pubkey.includes("/Users/") || updaterConfig.pubkey.includes("PRIVATE")) {
  fail("plugins.updater.pubkey must not contain local paths or private key material");
}

if (configuredEndpoints.length !== 1 || configuredEndpoints[0] !== stableEndpoint) {
  fail(`stable must use only ${stableEndpoint}`);
}

if (preReleaseEndpoints.length !== 1 || preReleaseEndpoints[0] !== testEndpoint) {
  fail(`pre-release must use only ${testEndpoint}`);
}

if (updaterConfig.dangerousInsecureTransportProtocol || preReleaseUpdaterConfig.dangerousInsecureTransportProtocol) {
  fail("release builds may only use secure update sources");
}

const devConfig = JSON.parse(readText("src-tauri/tauri.dev.conf.json"));
if (devConfig.bundle?.createUpdaterArtifacts !== false || preReleaseConfig.bundle?.createUpdaterArtifacts === false) {
  fail("only packaged stable and test builds should produce updater artifacts");
}

const capability = JSON.parse(readText("src-tauri/capabilities/default.json"));
if (capability.permissions.some(entry => (entry.identifier ?? entry).startsWith("updater:"))) {
  fail("webviews must use the validated update commands");
}

for (const [runtime, config, id, name, icon] of [
  ["release", tauriConfig, "com.leon4z.modus", "Modus", "icon"],
  ["pre-release", preReleaseConfig, "com.leon4z.modus.pre-release", "Modus Preview", "preview"],
  ["development-sandbox", devConfig, "com.leon4z.modus.dev", "Modus Dev", "dev"],
]) {
  const native = runtime === "release" ? config : editionOverlay(runtime, "build", "darwin");
  if (config.identifier !== id || native.productName !== name || native.app.windows[0].title !== name
    || !native.bundle.icon.includes(`icons/${icon}.icns`)) fail("inconsistent edition " + runtime);
}
for (const [channel, version, name, asset] of [
  ["test", "1.0.0-test.1", "Modus Preview.app", "Modus-Preview.app.tar.gz"],
  ["stable", "1.0.0", "Modus.app", "Modus.app.tar.gz"],
]) {
  const names = macosAssetNames(channel, version, "darwin-aarch64");
  if (names.app !== name || names.archive !== asset) fail("incorrect macOS archive for " + channel);
}

for (const command of ["tauri:dev", "tauri:pre-release", "tauri:build:pre-release"]) {
  if (!packageManifest.scripts?.[command]?.includes("scripts/tauri-edition.js")) {
    fail(command + " must select its native identity");
  }
}

if (preReleaseUpdaterConfig.pubkey !== updaterConfig.pubkey) {
  fail("pre-release updater public key must match the stable updater public key");
}

const domainSource = readText("src-tauri/src/domains/app_updates/mod.rs");

if (!domainSource.includes(`const STABLE_UPDATE_ENDPOINT: &str =\n    "${stableEndpoint}";`)) {
  fail("stable update source constant is missing or changed");
}

if (!domainSource.includes(`const TEST_UPDATE_ENDPOINT: &str =\n    "${testEndpoint}";`)) {
  fail("test update source constant is missing or changed");
}

if (stableEndpoint === testEndpoint) {
  fail("stable and test updater endpoints must be different");
}

const preReleaseBuildScript = packageManifest.scripts?.["tauri:build:pre-release"] || "";
if (packageManifest.scripts["tauri:build:release"] !== "node scripts/tauri-edition.js release build"
  || packageManifest.scripts.tauri !== "node scripts/tauri-edition.js auto") {
  fail("the default and stable build commands must pin the release runtime");
}
if (!preReleaseBuildScript.includes("tauri-edition.js pre-release build")) {
  fail("tauri:build:pre-release must pin MODUS_RUNTIME=pre-release at build time");
}

if (!preReleaseBuildScript.includes("src-tauri/tauri.pre-release.conf.json")) {
  fail("tauri:build:pre-release must use the pre-release Tauri config");
}

if (!packageManifest.scripts?.["updater:manifest"]?.includes("create-updater-manifest.js")) {
  fail("package.json must expose the updater manifest generator");
}

console.log("[updater-config] ok: stable and test updater channels are separated");
