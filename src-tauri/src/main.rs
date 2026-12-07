// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // A document-reading child process (Windows), not the app itself.
    if let Some(code) = wireframe_lib::extract_cli() {
        std::process::exit(code);
    }
    // webkit2gtk crashes at launch on Wayland with NVIDIA (a protocol error)
    // unless its DMA-BUF renderer is off. Set here rather than in the npm
    // script, so it also covers the built app, and the script stays one
    // Windows can run.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: still single-threaded; nothing else reads the environment yet.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
    wireframe_lib::run()
}
