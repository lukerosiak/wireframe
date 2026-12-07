//! Pasted/dropped images, saved under `wireframe/images/`. See ARCHITECTURE.md
//! → "Storage" and "In-memory model and editing" → "Images".

use crate::topic;
use crate::vault::{with_open, write_atomic, AppState};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fs;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

/// Lowercase ASCII slug: letters/digits kept, runs of anything else collapse
/// to one hyphen. Falls back to "image" if nothing alphanumeric survives.
fn slugify(title: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true; // swallow a leading hyphen
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() { "image".into() } else { out.into() }
}

/// Save image bytes under `images_dir`, named `<date>-<slug>.<ext>`, adding a
/// numeric suffix (`-2`, `-3`, …) if that name is already taken.
fn place(images_dir: &Path, data: &[u8], ext: &str, title: &str) -> Result<String, String> {
    let slug = slugify(title);
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    let ext = if ext.is_empty() { "png".to_string() } else { ext };
    let date = &topic::now()[..10];
    let base = format!("{date}-{slug}");
    let mut name = format!("{base}.{ext}");
    let mut n = 2;
    while images_dir.join(&name).exists() {
        name = format!("{base}-{n}.{ext}");
        n += 1;
    }
    write_atomic(&images_dir.join(&name), data)?;
    Ok(format!("images/{name}"))
}

/// Save pasted image bytes (from the clipboard). Returns the path to put in
/// Markdown, relative to the vault dir (e.g. `images/2026-11-25-chart.png`).
#[tauri::command]
pub fn save_image(state: State<AppState>, bytes: Vec<u8>, ext: String, title: String) -> Result<String, String> {
    with_open(&state, |o| place(&o.dir.join("images"), &bytes, &ext, &title))
}

/// Save a dropped image file, copying it from its path on disk.
#[tauri::command]
pub fn save_image_from_path(state: State<AppState>, path: String, title: String) -> Result<String, String> {
    let src = Path::new(&path);
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let data = fs::read(src).map_err(|e| e.to_string())?;
    with_open(&state, |o| place(&o.dir.join("images"), &data, ext, &title))
}

fn mime_of(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        _ => "image/png",
    }
}

/// Read an image under the vault dir, as a `data:` URL for a thumbnail.
#[tauri::command]
pub fn read_image(state: State<AppState>, rel_path: String) -> Result<String, String> {
    with_open(&state, |o| {
        let path = o.dir.join(&rel_path);
        if !path.starts_with(&o.dir) {
            return Err("invalid path".into());
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png").to_string();
        let data = fs::read(&path).map_err(|e| e.to_string())?;
        Ok(format!("data:{};base64,{}", mime_of(&ext), STANDARD.encode(data)))
    })
}

#[tauri::command]
pub fn open_image(app: AppHandle, state: State<AppState>, rel_path: String) -> Result<(), String> {
    let path = with_open(&state, |o| Ok(o.dir.join(&rel_path)))?;
    app.opener().open_path(path.to_string_lossy(), None::<String>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reveal_image(app: AppHandle, state: State<AppState>, rel_path: String) -> Result<(), String> {
    let path = with_open(&state, |o| Ok(o.dir.join(&rel_path)))?;
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugifies_titles() {
        assert_eq!(slugify("Org chart!!"), "org-chart");
        assert_eq!(slugify("  Léandre  "), "l-andre");
        assert_eq!(slugify("___"), "image");
        assert_eq!(slugify(""), "image");
    }

    #[test]
    fn places_without_collision() {
        let tmp = std::env::temp_dir().join(format!("wireframe-img-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let p1 = place(&tmp, b"a", "PNG", "Org chart").unwrap();
        let p2 = place(&tmp, b"b", "png", "Org chart").unwrap();
        let p3 = place(&tmp, b"c", "png", "Org chart").unwrap();
        assert_ne!(p1, p2);
        assert_ne!(p2, p3);
        assert!(p1.ends_with("-org-chart.png"));
        assert!(p2.ends_with("-org-chart-2.png"));
        assert!(p3.ends_with("-org-chart-3.png"));
        assert_eq!(fs::read(tmp.join(Path::new(&p1).strip_prefix("images/").unwrap())).unwrap(), b"a");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn mime_from_extension() {
        assert_eq!(mime_of("JPG"), "image/jpeg");
        assert_eq!(mime_of("gif"), "image/gif");
        assert_eq!(mime_of("xyz"), "image/png");
    }
}
