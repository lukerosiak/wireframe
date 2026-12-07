//! PDFs through PDFium, Chrome's PDF engine: the text layer, the page count,
//! and pages rendered as images for OCR. It's how Windows reads PDFs, which
//! has no PDFKit and no poppler. `pdfium.dll` is fetched by `build.rs` and
//! shipped beside the app (`tauri.windows.conf.json`).
//!
//! Compiled on other platforms only for tests, which can be pointed at a
//! PDFium library with `WIREFRAME_PDFIUM`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pdfium_render::prelude::*;

/// Where the PDFium library is: `WIREFRAME_PDFIUM`, beside the executable
/// (the installed app, and `target/debug` under `tauri dev`), or where
/// build.rs puts it, for development builds.
pub fn library_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("WIREFRAME_PDFIUM") {
        return Some(PathBuf::from(p)).filter(|p| p.is_file());
    }
    let name = Pdfium::pdfium_platform_library_name();
    let exe = std::env::current_exe().ok()?;
    let beside = exe.parent()?.join(&name);
    if beside.is_file() {
        return Some(beside);
    }
    if cfg!(debug_assertions) {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries").join("pdfium").join(&name);
        return Some(built).filter(|p| p.is_file());
    }
    None
}

/// The library, loaded once per process (PDFium can only be bound once).
fn pdfium() -> Result<&'static Pdfium, String> {
    static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();
    PDFIUM
        .get_or_init(|| {
            let lib = library_path().ok_or("PDFium isn't installed with the app")?;
            let bindings = Pdfium::bind_to_library(&lib).map_err(|e| format!("loading {}: {e}", lib.display()))?;
            Ok(Pdfium::new(bindings))
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn open<'a>(pdfium: &'a Pdfium, path: &Path) -> Result<PdfDocument<'a>, String> {
    pdfium.load_pdf_from_file(path, None).map_err(|e| match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            "the PDF is password-protected".to_string()
        }
        e => format!("not a readable PDF: {e}"),
    })
}

/// The text layer, page by page (pages separated by a form feed, as
/// pdftotext and the macOS helper do).
pub fn text(path: &Path) -> Result<String, String> {
    let pdfium = pdfium()?;
    let doc = open(pdfium, path)?;
    let mut pages = Vec::new();
    for page in doc.pages().iter() {
        pages.push(page.text().map(|t| t.all()).unwrap_or_default());
    }
    Ok(pages.join("\n\u{0C}\n"))
}

pub fn page_count(path: &Path) -> Result<usize, String> {
    let pdfium = pdfium()?;
    Ok(open(pdfium, path)?.pages().len() as usize)
}

/// Render each page at about 216 dpi (no side longer than `max_side`), white
/// behind it, and hand `f` its width, height and RGBA pixels.
pub fn render_pages(path: &Path, max_side: u32, mut f: impl FnMut(u32, u32, Vec<u8>)) -> Result<(), String> {
    let pdfium = pdfium()?;
    let doc = open(pdfium, path)?;
    let config = PdfRenderConfig::new()
        .scale_page_by_factor(3.0)
        .set_maximum_width(max_side as Pixels)
        .set_maximum_height(max_side as Pixels)
        .set_clear_color(PdfColor::WHITE)
        .render_form_data(true);
    for page in doc.pages().iter() {
        let Ok(bitmap) = page.render_with_config(&config) else { continue };
        let (w, h) = (bitmap.width() as u32, bitmap.height() as u32);
        f(w, h, bitmap.as_rgba_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
    }

    /// Runs wherever a PDFium library can be found: always on Windows (build.rs
    /// fetches it), elsewhere when `WIREFRAME_PDFIUM` points at one.
    #[test]
    fn reads_text_counts_pages_and_renders() {
        if library_path().is_none() {
            eprintln!("skipped: no PDFium library (set WIREFRAME_PDFIUM to run this here)");
            return;
        }
        let text = text(&fixture("report.pdf")).unwrap();
        assert!(text.contains("Turnover rose to 8.4m"), "{text}");
        assert_eq!(page_count(&fixture("report.pdf")).unwrap(), 1);

        // A scan: no text layer, but it renders.
        assert!(text_is_thin(&fixture("scan.pdf")));
        let mut pages = 0;
        render_pages(&fixture("scan.pdf"), 2600, |w, h, rgba| {
            pages += 1;
            assert!(w > 0 && h > 0 && w.max(h) <= 2600, "{w}×{h}");
            assert_eq!(rgba.len(), (w * h * 4) as usize);
        })
        .unwrap();
        assert_eq!(pages, 1);

        let err = super::text(&fixture("not-a-pdf.pdf")).unwrap_err();
        assert!(err.contains("not a readable PDF"), "{err}");
    }

    fn text_is_thin(p: &Path) -> bool {
        super::text(p).unwrap().trim().len() < 80
    }
}
