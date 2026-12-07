//! Reading documents on Windows with what Windows has: PDFium (shipped with
//! the app) for PDFs, and Windows' own OCR (`Windows.Media.Ocr`, part of
//! Windows 10 and 11) for scans and images. No installs needed.
//!
//! It runs in a child process: the app starts its own executable as
//! `wireframe --extract <text|pages|ocr> <file>` (see `cli`, called first
//! thing from `main`), the same way macOS runs its Swift helper. A PDF that
//! crashes PDFium then can't take the app down with it.

use std::io::Write;
use std::path::Path;

use windows::core::HSTRING;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode,
    SoftwareBitmap,
};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

/// `wireframe --extract <mode> <file>`: do the work, print the text, and
/// return the exit status. `None` for an ordinary launch of the app.
pub fn cli() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("--extract") {
        return None;
    }
    let (Some(mode), Some(file)) = (args.get(2), args.get(3)) else {
        eprintln!("usage: wireframe --extract text|pages|ocr <file>");
        return Some(2);
    };
    match run(mode, Path::new(file)) {
        Ok(text) => {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(text.as_bytes());
            let _ = out.flush();
            Some(0)
        }
        Err(e) => {
            eprintln!("{e}");
            Some(1)
        }
    }
}

/// Text from `path`: its PDF text layer (`text`), its page count (`pages`),
/// or OCR of a PDF's pages or of an image (`ocr`).
pub fn run(mode: &str, path: &Path) -> Result<String, String> {
    let is_pdf = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    match mode {
        "text" => crate::pdfium::text(path),
        "pages" => crate::pdfium::page_count(path).map(|n| n.to_string()),
        "ocr" if is_pdf => {
            let engine = engine()?;
            let max = max_side();
            let mut pages = Vec::new();
            let mut failure = None;
            crate::pdfium::render_pages(path, max, |w, h, rgba| match recognize_rgba(&engine, w, h, rgba) {
                Ok(t) => pages.push(t),
                Err(e) => failure = Some(e),
            })?;
            if pages.is_empty() {
                if let Some(e) = failure {
                    return Err(e);
                }
            }
            Ok(pages.join("\n\u{0C}\n"))
        }
        "ocr" => recognize_file(&engine()?, path),
        _ => Err(format!("unknown mode: {mode}")),
    }
}

/// The OCR engine for the languages the user has installed in Windows.
fn engine() -> Result<OcrEngine, String> {
    // WinRT needs initialising on this thread; "already initialised" is fine.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| {
        "Windows has no OCR language installed (Settings → Time & language → Language: add one with \"Optical character recognition\")".to_string()
    })
}

/// The largest side Windows' OCR accepts (it refuses bigger images).
fn max_side() -> u32 {
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    OcrEngine::MaxImageDimension().unwrap_or(2600)
}

fn recognize(engine: &OcrEngine, bitmap: &SoftwareBitmap) -> Result<String, String> {
    let result = engine.RecognizeAsync(bitmap).and_then(|op| op.join()).map_err(|e| format!("OCR failed: {e}"))?;
    let lines = result.Lines().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for i in 0..lines.Size().map_err(|e| e.to_string())? {
        if let Ok(text) = lines.GetAt(i).and_then(|l| l.Text()) {
            out.push(text.to_string_lossy());
        }
    }
    Ok(out.join("\n"))
}

/// OCR a rendered page: RGBA pixels, as PDFium gives them.
fn recognize_rgba(engine: &OcrEngine, w: u32, h: u32, mut rgba: Vec<u8>) -> Result<String, String> {
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2); // RGBA → BGRA, the order Windows' bitmaps use
    }
    let buffer = CryptographicBuffer::CreateFromByteArray(&rgba).map_err(|e| e.to_string())?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Bgra8, w as i32, h as i32)
        .map_err(|e| e.to_string())?;
    recognize(engine, &bitmap)
}

/// OCR an image file (PNG, JPEG, TIFF, HEIC with its codec…), scaled down to
/// what the engine accepts and turned the right way up.
fn recognize_file(engine: &OcrEngine, path: &Path) -> Result<String, String> {
    let full = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    // canonicalize gives a `\\?\C:\…` path, which StorageFile doesn't take.
    let plain = full.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let wrap = |e: windows::core::Error| format!("can't read the image: {e}");
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(plain)).and_then(|op| op.join()).map_err(wrap)?;
    let stream = file.OpenAsync(FileAccessMode::Read).and_then(|op| op.join()).map_err(wrap)?;
    let decoder = BitmapDecoder::CreateAsync(&stream).and_then(|op| op.join()).map_err(wrap)?;
    let (w, h) = (decoder.OrientedPixelWidth().map_err(wrap)?, decoder.OrientedPixelHeight().map_err(wrap)?);
    let max = max_side();
    let transform = BitmapTransform::new().map_err(wrap)?;
    if w.max(h) > max {
        let scale = max as f64 / w.max(h) as f64;
        transform.SetScaledWidth(((w as f64 * scale) as u32).max(1)).map_err(wrap)?;
        transform.SetScaledHeight(((h as f64 * scale) as u32).max(1)).map_err(wrap)?;
    }
    let bitmap = decoder
        .GetSoftwareBitmapTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &transform,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )
        .and_then(|op| op.join())
        .map_err(wrap)?;
    recognize(engine, &bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
    }

    #[test]
    fn reads_a_pdf_text_layer_and_page_count() {
        let text = run("text", &fixture("report.pdf")).unwrap();
        assert!(text.contains("Turnover rose to 8.4m"), "{text}");
        assert_eq!(run("pages", &fixture("report.pdf")).unwrap(), "1");
    }

    /// Windows' OCR needs an OCR language installed, which a stripped-down
    /// Windows (some CI images) may lack: then say so rather than fail.
    #[test]
    fn ocrs_a_scanned_pdf_and_an_image() {
        if let Err(e) = engine() {
            eprintln!("skipped: {e}");
            return;
        }
        let text = run("ocr", &fixture("scan.pdf")).unwrap();
        assert!(text.contains("ANNUAL REPORT"), "{text}");
        let shot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../static/tutorial/documents.png");
        let text = run("ocr", &shot).unwrap();
        assert!(text.contains("Directors"), "{text}");
    }
}
