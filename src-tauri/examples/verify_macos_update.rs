//! Offline release check. Verify the archive with the application's trust root before comparing the DMG.
#[cfg(target_os = "macos")]
fn main() -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use minisign_verify::{PublicKey, Signature};
    use modus_lib::platform::{env::RuntimeShape, macos_package::Package};
    use std::{fs, path::Path};

    let args: Vec<_> = std::env::args().skip(1).collect();
    let [channel, version, arch, artifact, sig, app] = args.as_slice() else {
        return Err("Expected channel, version, arch, archive, signature and installed app".into());
    };
    let (edition, config) = match channel.as_str() {
        "stable" => (RuntimeShape::Release, include_str!("../tauri.conf.json")),
        "test" => (
            RuntimeShape::PreRelease,
            include_str!("../tauri.pre-release.conf.json"),
        ),
        _ => return Err("Unknown channel".into()),
    };
    let config: serde_json::Value = serde_json::from_str(config).map_err(|_| "Invalid config")?;
    let decode = |s: &str| {
        String::from_utf8(STANDARD.decode(s.trim()).map_err(|_| "Invalid encoding")?)
            .map_err(|_| "Invalid text")
    };
    let key = decode(
        config["plugins"]["updater"]["pubkey"]
            .as_str()
            .ok_or("No verification key")?,
    )?;
    let sig = decode(&fs::read_to_string(sig).map_err(|_| "Missing signature")?)?;
    let data = fs::read(artifact).map_err(|_| "Missing archive")?;
    let signature = Signature::decode(&sig).map_err(|_| "Invalid signature")?;
    PublicKey::decode(&key)
        .map_err(|_| "Invalid verification key")?
        .verify(&data, &signature, true)
        .map_err(|_| "Archive signature mismatch")?;
    let pkg = Package {
        edition,
        version,
        arch,
    };
    let app = Path::new(app);
    pkg.check_destination(&app.join("Contents/MacOS/Modus"))?;
    let original: &[u8] = match edition {
        RuntimeShape::Release => include_bytes!("../icons/icon.icns"),
        RuntimeShape::PreRelease => include_bytes!("../icons/preview.icns"),
        _ => unreachable!(),
    };
    pkg.inspect(&data, Some((app, original)))
}

#[cfg(not(target_os = "macos"))]
fn main() {
    panic!("macOS release verification requires macOS");
}
