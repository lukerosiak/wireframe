use std::path::Path;
use std::process::Command;

fn main() {
    // The target triple, for src/tools.rs to name the helper in development.
    println!("cargo:rustc-env=WIREFRAME_TARGET={}", std::env::var("TARGET").expect("cargo sets TARGET"));
    // On macOS, build the helper that reads documents with PDFKit and Vision
    // (macos/extract.swift). Tauri bundles it as a sidecar (see
    // tauri.macos.conf.json) and copies it next to the executable in
    // development, which is where src/tools.rs looks for it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_apple_helper();
    }
    tauri_build::build()
}

fn build_apple_helper() {
    let src = "macos/extract.swift";
    println!("cargo:rerun-if-changed={src}");
    let target = std::env::var("TARGET").expect("cargo sets TARGET");
    let out = format!("binaries/wireframe-extract-{target}");
    let arch = if target.starts_with("aarch64") { "arm64" } else { "x86_64" };
    if Path::new(&out).exists()
        && Path::new(&out).metadata().and_then(|m| m.modified()).ok() >= Path::new(src).metadata().and_then(|m| m.modified()).ok()
    {
        return; // up to date: swiftc takes a while
    }
    std::fs::create_dir_all("binaries").expect("create binaries/");
    let status = Command::new("xcrun")
        .args(["swiftc", "-O", "-target", &format!("{arch}-apple-macos11"), src, "-o", &out])
        .status();
    match status {
        Ok(s) if s.success() => {}
        _ => panic!(
            "Couldn't compile {src}. It needs Apple's command line tools: run `xcode-select --install`, then build again."
        ),
    }
}
