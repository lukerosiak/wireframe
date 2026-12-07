//! Finding and starting the command-line tools Wireframe shells out to
//! (pdftotext, tesseract, pandoc and the PDF engines pandoc drives), and the
//! built-in document reader for the platform.
//!
//! An app started from Finder, the Dock or Spotlight inherits launchd's
//! minimal PATH (`/usr/bin:/bin:/usr/sbin:/sbin`), not the one a terminal
//! sets up, so Homebrew's tools aren't found by name; on Windows, tools
//! installed by winget, Chocolatey or Scoop, or into Program Files, often
//! aren't on PATH at all. `npm run tauri dev` hides this, since it starts
//! from a terminal. So look in the usual install folders as well, and give
//! the same search path to the tools we start: pandoc runs its PDF engine by
//! name.
//!
//! On Windows every tool is started without a console window: a GUI app
//! starting a console program otherwise flashes one up each time.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Where package managers and installers put tools, searched after whatever
/// PATH we inherited.
fn extra_dirs() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    #[cfg(windows)]
    {
        let pf = env("ProgramFiles").unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        let pf86 = env("ProgramFiles(x86)").unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
        let mut dirs = vec![
            pf.join("Tesseract-OCR"),
            pf86.join("Tesseract-OCR"),
            pf.join("Pandoc"),
            pf.join("LibreOffice").join("program"),
            pf.join("MiKTeX").join("miktex").join("bin").join("x64"),
        ];
        if let Some(local) = env("LOCALAPPDATA") {
            dirs.push(local.join("Pandoc")); // pandoc's per-user installer
            dirs.push(local.join("Microsoft").join("WinGet").join("Links")); // winget
            dirs.push(local.join("Programs").join("MiKTeX").join("miktex").join("bin").join("x64"));
            dirs.push(local.join("Programs").join("Tesseract-OCR"));
        }
        if let Some(data) = env("ProgramData") {
            dirs.push(data.join("chocolatey").join("bin"));
        }
        if let Some(home) = env("USERPROFILE") {
            dirs.push(home.join("scoop").join("shims"));
        }
        dirs
    }
    #[cfg(not(windows))]
    {
        let mut dirs: Vec<PathBuf> = [
            "/opt/homebrew/bin",              // Homebrew, Apple Silicon
            "/usr/local/bin",                 // Homebrew, Intel; most manual installs
            "/opt/local/bin",                 // MacPorts
            "/Library/TeX/texbin",            // MacTeX (pandoc's PDF engines)
            "/home/linuxbrew/.linuxbrew/bin", // Homebrew on Linux
            "/usr/bin",
            "/bin",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = env("HOME") {
            dirs.push(home.join(".local").join("bin")); // pipx (weasyprint)
        }
        dirs
    }
}

/// The folders searched, in order: the inherited PATH, then `extra_dirs()`.
fn dirs() -> &'static [PathBuf] {
    static DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let mut out: Vec<PathBuf> = Vec::new();
        for d in std::env::split_paths(&inherited).chain(extra_dirs()) {
            if !d.as_os_str().is_empty() && !out.contains(&d) {
                out.push(d);
            }
        }
        out
    })
}

/// The search path, as a PATH value to hand to the tools we start.
pub fn search_path() -> &'static OsString {
    static PATH: OnceLock<OsString> = OnceLock::new();
    PATH.get_or_init(|| std::env::join_paths(dirs()).unwrap_or_default())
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

/// The file names `program` may have: on Windows, `name.exe` unless it
/// already has an extension. (Batch files are left out on purpose: passing
/// arguments to them safely is its own problem.)
fn candidates(program: &str) -> Vec<String> {
    if cfg!(windows) && Path::new(program).extension().is_none() {
        vec![format!("{program}.exe"), program.to_string()]
    } else {
        vec![program.to_string()]
    }
}

/// The full path of `program`, searched for along the search path. A path
/// with a folder in it is only checked, not searched for.
pub fn find(program: &str) -> Option<PathBuf> {
    let given = Path::new(program);
    if given.is_absolute() || given.components().count() > 1 {
        let parent = given.parent().unwrap_or(Path::new(""));
        let name = given.file_name()?.to_string_lossy().into_owned();
        return candidates(&name).into_iter().map(|c| parent.join(c)).find(|p| is_executable(p));
    }
    let names = candidates(program);
    dirs().iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| is_executable(p))
}

/// Start `cmd` without a console window on Windows (no effect elsewhere).
pub fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// A `Command` for `program`, found along the search path (by name if it
/// isn't there, so the error is the usual "not found"), passing that search
/// path on to it, and without a console window on Windows.
pub fn command(program: &str) -> Command {
    let path = find(program).unwrap_or_else(|| PathBuf::from(program));
    let mut cmd = Command::new(path);
    cmd.env("PATH", search_path());
    quiet(&mut cmd);
    cmd
}

/// The platform's built-in document reader, as a command to which the mode
/// (`text`, `pages` or `ocr`) and the file are appended. It prints the text
/// and exits non-zero on failure. Run in its own process, so a PDF that
/// crashes the reader can't take the app down with it.
///
/// - macOS: `wireframe-extract` (`macos/extract.swift`: PDFKit and Vision),
///   built by `build.rs` and shipped beside the app's executable.
/// - Windows: the app's own executable with `--extract` (`winextract.rs`:
///   PDFium and Windows' OCR), so there's no second program to ship.
/// - Linux: none; poppler and tesseract do the work.
pub fn native_extractor() -> Option<Command> {
    static PROGRAM: OnceLock<Option<(PathBuf, bool)>> = OnceLock::new();
    let (path, extract_flag) = PROGRAM
        .get_or_init(|| {
            let exe = std::env::current_exe().ok()?;
            if cfg!(windows) {
                // A test binary isn't the app: tests call winextract directly.
                return (!cfg!(test)).then_some((exe, true));
            }
            if !cfg!(target_os = "macos") {
                return None;
            }
            // Beside the app's executable: in the bundle, and in
            // `target/debug` when run with `tauri dev`.
            let beside = exe.parent()?.join("wireframe-extract");
            if is_executable(&beside) {
                return Some((beside, false));
            }
            // Development builds (tests run from deep inside `target/`):
            // where build.rs puts it.
            if cfg!(debug_assertions) {
                let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries");
                let name = format!("wireframe-extract-{}", env!("WIREFRAME_TARGET"));
                return Some((dir.join(name), false)).filter(|(p, _)| is_executable(p));
            }
            None
        })
        .clone()?;
    let mut cmd = Command::new(path);
    if extract_flag {
        cmd.arg("--extract");
    }
    quiet(&mut cmd);
    Some(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_system_tools_and_keeps_the_extra_dirs() {
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        assert!(find(shell).is_some(), "{shell} should be found");
        assert!(find("no-such-tool-wireframe").is_none());
        let dirs = dirs();
        let unique: std::collections::HashSet<&PathBuf> = dirs.iter().collect();
        assert_eq!(dirs.len(), unique.len(), "no repeats: {dirs:?}");
        for extra in extra_dirs() {
            assert!(dirs.contains(&extra), "{extra:?} is searched");
        }
    }

    #[test]
    fn a_path_with_a_folder_is_checked_not_searched() {
        assert!(find("./no-such-tool-wireframe").is_none());
        #[cfg(unix)]
        assert!(find("/bin/sh").is_some());
    }

    #[test]
    fn a_command_carries_the_search_path() {
        let mut cmd = if cfg!(windows) {
            let mut c = command("cmd");
            c.args(["/C", "echo %PATH%"]);
            c
        } else {
            let mut c = command("sh");
            c.args(["-c", "echo $PATH"]);
            c
        };
        let out = cmd.output().unwrap();
        let printed = String::from_utf8_lossy(&out.stdout).into_owned();
        let first_extra = extra_dirs().remove(0);
        assert!(printed.contains(&*first_extra.to_string_lossy()), "{printed}");
    }
}
