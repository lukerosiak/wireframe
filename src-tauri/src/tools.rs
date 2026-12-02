//! Finding the command-line tools Wireframe shells out to (pdftotext,
//! tesseract, pandoc and the PDF engines pandoc drives).
//!
//! An app started from Finder, the Dock or Spotlight inherits launchd's
//! minimal PATH (`/usr/bin:/bin:/usr/sbin:/sbin`), not the one a terminal
//! sets up, so Homebrew's tools aren't found by name. `npm run tauri dev`
//! hides this, since it starts from a terminal. So look in the usual install
//! folders as well, and give the same search path to the tools we start:
//! pandoc runs its PDF engine by name.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Where package managers put tools, after whatever PATH we inherited.
const EXTRA_DIRS: &[&str] = &[
    "/opt/homebrew/bin",              // Homebrew, Apple Silicon
    "/usr/local/bin",                 // Homebrew, Intel; most manual installs
    "/opt/local/bin",                 // MacPorts
    "/Library/TeX/texbin",            // MacTeX (pandoc's PDF engines)
    "/home/linuxbrew/.linuxbrew/bin", // Homebrew on Linux
    "/usr/bin",
    "/bin",
];

/// The search path: the inherited PATH, then `EXTRA_DIRS`, without repeats.
pub fn search_path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let inherited = std::env::var("PATH").unwrap_or_default();
        let home_local = std::env::var("HOME").map(|h| format!("{h}/.local/bin")).unwrap_or_default();
        let mut dirs: Vec<&str> = Vec::new();
        for d in inherited.split(':').chain(EXTRA_DIRS.iter().copied()).chain([home_local.as_str()]) {
            if !d.is_empty() && !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        dirs.join(":")
    })
}

fn is_executable(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// The full path of `program`, searched for along `search_path()`.
pub fn find(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let p = PathBuf::from(program);
        return is_executable(&p).then_some(p);
    }
    search_path().split(':').map(|d| Path::new(d).join(program)).find(|p| is_executable(p))
}

/// A `Command` for `program`, found along the search path (by name if it
/// isn't there, so the error is the usual "not found"), and passing that
/// search path on to it.
pub fn command(program: &str) -> Command {
    let path = find(program).unwrap_or_else(|| PathBuf::from(program));
    let mut cmd = Command::new(path);
    cmd.env("PATH", search_path());
    cmd
}

/// The helper that reads PDFs with PDFKit and does OCR with Vision
/// (`macos/extract.swift`), built by `build.rs` on macOS and shipped beside
/// the app's own executable. None elsewhere, or if it's missing.
pub fn apple_helper() -> Option<PathBuf> {
    static HELPER: OnceLock<Option<PathBuf>> = OnceLock::new();
    HELPER
        .get_or_init(|| {
            if !cfg!(target_os = "macos") {
                return None;
            }
            // Beside the app's executable: in the bundle, and in
            // `target/debug` when run with `tauri dev`.
            let exe = std::env::current_exe().ok()?;
            let beside = exe.parent()?.join("wireframe-extract");
            if is_executable(&beside) {
                return Some(beside);
            }
            // Development builds (tests run from deep inside `target/`):
            // where build.rs puts it.
            if cfg!(debug_assertions) {
                let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries");
                let name = format!("wireframe-extract-{}", env!("WIREFRAME_TARGET"));
                return Some(dir.join(name)).filter(|p| is_executable(p));
            }
            None
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_system_tools_and_keeps_the_extra_dirs() {
        assert!(find("sh").is_some_and(|p| p.ends_with("sh")));
        assert!(find("no-such-tool-wireframe").is_none());
        let path = search_path();
        assert!(path.contains("/opt/homebrew/bin"));
        assert!(path.contains("/usr/local/bin"));
        let dirs: Vec<&str> = path.split(':').collect();
        let unique: std::collections::HashSet<&&str> = dirs.iter().collect();
        assert_eq!(dirs.len(), unique.len(), "no repeats: {path}");
    }

    #[test]
    fn a_command_carries_the_search_path() {
        let out = command("sh").arg("-c").arg("echo $PATH").output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).contains("/opt/homebrew/bin"));
    }
}
