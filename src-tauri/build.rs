fn main() {
    println!("cargo:rerun-if-env-changed=MODUS_RUNTIME");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    println!("cargo:rerun-if-changed=icons/128x128.png");
    println!("cargo:rerun-if-changed=icons/128x128@2x.png");
    println!("cargo:rerun-if-changed=icons/icon.icns");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    for icon in ["preview", "dev", "preview-dock", "dev-dock"] {
        println!("cargo:rerun-if-changed=icons/{icon}.icns");
        println!("cargo:rerun-if-changed=icons/{icon}.png");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_translation_bridge();
    }
    tauri_build::build()
}

// The Swift code ships inside the existing executable. Never compile or load code at runtime.
fn build_translation_bridge() {
    use std::{env, path::PathBuf, process::Command};

    let source = "src/domains/translation/SystemTranslation.swift";
    println!("cargo:rerun-if-changed={source}");
    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("unsupported macOS architecture"),
    };
    let compiler = Command::new("xcrun")
        .args(["--find", "swiftc"])
        .output()
        .expect("Xcode is required for system translation");
    assert!(compiler.status.success(), "Swift compiler unavailable");
    let swift = PathBuf::from(String::from_utf8(compiler.stdout).unwrap().trim());
    let runtime = swift.parent().unwrap().join("../lib/swift/macosx");
    let status = Command::new("xcrun")
        .args(["--sdk", "macosx", "swiftc"])
        .args([
            "-parse-as-library",
            "-emit-library",
            "-static",
            "-swift-version",
            "5",
            "-O",
            "-module-name",
            "ModusTranslation",
            "-target",
            &format!("{arch}-apple-macosx11.0"),
            source,
            "-o",
        ])
        .arg(out.join("libModusTranslation.a"))
        .status()
        .expect("cannot run swiftc");
    assert!(
        status.success(),
        "system translation requires a macOS 15 or newer SDK"
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", runtime.display());
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
    println!("cargo:rustc-link-lib=static=ModusTranslation");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    println!("cargo:rustc-link-arg=-Wl,-weak_framework,Translation");
}
