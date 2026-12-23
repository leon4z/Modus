// Purpose: Stage one verified macOS installer and its signed update together, without publishing.
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { macosEdition } from "./macos-edition.js";

export function macosAssetNames(channel, version, platform) {
  const stable = channel === "stable";
  const valid = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-test\.(0|[1-9]\d*))?$/u.exec(version);
  if (!["test", "stable"].includes(channel) || !valid || Boolean(valid[4]) === stable) {
    throw new Error("Version does not match the release channel");
  }
  if (!["darwin-aarch64", "darwin-x86_64"].includes(platform)) throw new Error("Unsupported macOS target");
  const arch = platform.slice("darwin-".length);
  const app = macosEdition(stable ? "release" : "pre-release").name + ".app";
  const prefix = stable ? "Modus" : "Modus-Preview";
  return { app, arch, archive: prefix + ".app.tar.gz", installer: `${prefix}_${version}_${arch}.dmg` };
}

// The team that signs Modus. Releases must also carry Apple's notarization ticket.
const DEVELOPER_ID = '=anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = "BCY489QTSQ"';

function verifyDistribution(path) {
  execFileSync("/usr/bin/codesign", ["--verify", "--deep", "--strict", "-R", DEVELOPER_ID, path]);
  execFileSync("/usr/bin/xcrun", ["stapler", "validate", "-q", path]);
}

function verifyDiskImage(image, mount, names, channel, version, archive, signature) {
  mkdirSync(mount);
  execFileSync("/usr/bin/hdiutil", ["attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", mount, image], { stdio: "ignore" });
  try {
    const apps = readdirSync(mount, { withFileTypes: true }).filter(entry => entry.name.endsWith(".app"));
    if (apps.length !== 1 || !apps[0].isDirectory() || apps[0].name !== names.app) throw new Error("Wrong installer application");
    const app = join(mount, names.app);
    verifyDistribution(image);
    verifyDistribution(app);
    execFileSync("cargo", [
      "run", "--quiet", "--locked", "--manifest-path", "src-tauri/Cargo.toml",
      "--example", "verify_macos_update", "--", channel, version, names.arch, archive, signature, app,
    ], { stdio: "inherit" });
  } finally {
    execFileSync("/usr/bin/hdiutil", ["detach", mount], { stdio: "ignore" });
    rmdirSync(mount);
  }
}

export function stageMacOS({ channel, version, platform, artifact, signature, installer, stageDir, makeManifest }) {
  if (!installer || !existsSync(installer)) throw new Error("A matching --installer is required");
  const names = macosAssetNames(channel, version, platform);
  const target = resolve(stageDir || "src-tauri/target/release/updates", channel, version, platform);
  if (existsSync(target)) throw new Error("A staged build already exists at " + target);
  mkdirSync(dirname(target), { recursive: true });
  const tmp = mkdtempSync(join(dirname(target), ".stage-"));
  const mount = join(tmp, ".image");
  try {
    const image = join(tmp, names.installer);
    const archive = join(tmp, names.archive);
    const sig = archive + ".sig";
    copyFileSync(installer, image);
    copyFileSync(artifact, archive);
    copyFileSync(signature, sig);
    verifyDiskImage(image, mount, names, channel, version, archive, sig);
    const manifest = makeManifest(basename(archive), sig);
    const asset = manifest.platforms[platform];
    const route = channel === "test" ? "download/modus-test" : "latest/download";
    if (manifest.version !== version || Object.keys(manifest.platforms).length !== 1
      || asset?.signature !== readFileSync(sig, "utf8").trim() || asset.url !== `https://github.com/leon4z/Modus/releases/${route}/${names.archive}`) {
      throw new Error("Unexpected manifest target");
    }
    writeFileSync(join(tmp, "latest.json"), JSON.stringify(manifest, null, 2) + "\n");
    renameSync(tmp, target);
    return target;
  } finally {
    // Never traverse a DMG that failed to detach.
    if (existsSync(mount)) {
      try { rmdirSync(mount); } catch { /* A mount that is still in use must remain untouched. */ }
    }
    if (!existsSync(mount)) rmSync(tmp, { recursive: true, force: true });
  }
}
