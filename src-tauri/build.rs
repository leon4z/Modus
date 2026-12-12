fn main() {
    println!("cargo:rerun-if-env-changed=MODUS_RUNTIME");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    println!("cargo:rerun-if-changed=icons/128x128.png");
    println!("cargo:rerun-if-changed=icons/128x128@2x.png");
    println!("cargo:rerun-if-changed=icons/icon.icns");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    for icon in ["preview", "dev"] {
        println!("cargo:rerun-if-changed=icons/{icon}.icns");
        println!("cargo:rerun-if-changed=icons/{icon}.png");
    }
    tauri_build::build()
}
