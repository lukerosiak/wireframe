use std::path::Path;
use std::process::Command;

fn main() {
    // The target triple, for src/tools.rs to name the helper in development.
    println!("cargo:rustc-env=WIREFRAME_TARGET={}", std::env::var("TARGET").expect("cargo sets TARGET"));
    // On macOS, build the helper that reads documents with PDFKit and Vision
    // (macos/extract.swift). Tauri bundles it as a sidecar (see
    // tauri.macos.conf.json) and copies it next to the executable in
    // development, which is where src/tools.rs looks for it.
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => build_apple_helper(),
        Ok("windows") => fetch_pdfium(),
        _ => {}
    }
    tauri_build::build()
}

/// PDFium (Chrome's PDF engine) for Windows, from bblanchon/pdfium-binaries:
/// the release that pdfium-render's `pdfium_latest` feature is written for.
/// Pinned by checksum. Tauri ships it beside the app (tauri.windows.conf.json).
const PDFIUM_RELEASE: &str = "chromium/8179";
const PDFIUM_WINDOWS: &[(&str, &str, &str)] = &[
    ("x86_64", "pdfium-win-x64.tgz", "836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6"),
    ("aarch64", "pdfium-win-arm64.tgz", "9c659bf0cd9bdefcbf7ec0e4b1675c2961e0fdfd4ce097b411efd9742832fe06"),
];

fn fetch_pdfium() {
    let dll = Path::new("binaries/pdfium/pdfium.dll");
    println!("cargo:rerun-if-changed={}", dll.display());
    println!("cargo:rerun-if-env-changed=WIREFRAME_PDFIUM_DLL");
    if dll.exists() {
        return;
    }
    std::fs::create_dir_all("binaries/pdfium").expect("create binaries/pdfium");
    // Offline builds: use a pdfium.dll from somewhere else.
    if let Ok(local) = std::env::var("WIREFRAME_PDFIUM_DLL") {
        std::fs::copy(&local, dll).unwrap_or_else(|e| panic!("copying {local}: {e}"));
        return;
    }
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let (_, file, sha) = PDFIUM_WINDOWS
        .iter()
        .find(|(a, _, _)| *a == arch)
        .unwrap_or_else(|| panic!("no PDFium build for Windows on {arch}"));
    let url = format!("https://github.com/bblanchon/pdfium-binaries/releases/download/{PDFIUM_RELEASE}/{file}");
    let tgz = Path::new("binaries/pdfium").join(file);
    // curl and tar come with Windows 10 and 11.
    let ok = Command::new("curl").args(["-fsSL", "--retry", "3", "-o"]).arg(&tgz).arg(&url).status();
    if !matches!(ok, Ok(s) if s.success()) {
        panic!("Couldn't download PDFium from {url}. Set WIREFRAME_PDFIUM_DLL to a pdfium.dll to build offline.");
    }
    let bytes = std::fs::read(&tgz).expect("read the PDFium download");
    let got = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(&bytes));
    if got != *sha {
        let _ = std::fs::remove_file(&tgz);
        panic!("PDFium download didn't match its checksum (got {got}, expected {sha})");
    }
    let ok = Command::new("tar").arg("-xzf").arg(&tgz).args(["-C", "binaries/pdfium", "bin/pdfium.dll"]).status();
    if !matches!(ok, Ok(s) if s.success()) {
        panic!("Couldn't unpack {}", tgz.display());
    }
    std::fs::rename("binaries/pdfium/bin/pdfium.dll", dll).expect("move pdfium.dll into place");
    let _ = std::fs::remove_dir("binaries/pdfium/bin");
    let _ = std::fs::remove_file(&tgz);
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
