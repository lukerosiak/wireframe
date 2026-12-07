//! Documents: files the user drops into `wireframe/docs/` show up as topics
//! under the fixed `Documents` topic. See ARCHITECTURE.md → "Documents".
//!
//! **Sync safety.** Both machines scan the same folder, so everything written
//! here has to be byte-identical on each: ids come from content (files) or
//! path (folders), order comes from the name, and no timestamps are written.
//! A topic is only rewritten when its bytes actually change, so a scan on an
//! unchanged vault touches nothing and the watcher stays quiet.

use crate::index::hash;
use crate::topic::{self, Topic};
use crate::vault::{read, with_open, write_atomic, write_topic, AppState, Open};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

/// The fixed parent of every document and folder topic.
const ROOT: &str = "documents";

/// Short, stable id from some bytes: `<prefix>_<16 hex>`.
fn id_from(prefix: &str, bytes: &[u8]) -> String {
    format!("{prefix}_{}", &hash(bytes)[..16])
}

/// Sort key for a document or folder. Deterministic, and folders first, so
/// both machines agree on the order without consulting their own index.
fn pos_for(name: &str, is_folder: bool) -> String {
    format!("{}{}", if is_folder { "0" } else { "1" }, name.to_lowercase())
}

/// Every file and folder under `docs/`, as paths relative to it.
fn walk(base: &Path, dir: &Path, files: &mut Vec<String>, folders: &mut Vec<String>) -> Result<(), String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()), // unreadable folder: skip rather than fail the scan
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // Hidden files, and the conflict/temp files Syncthing and we leave around.
        if name.starts_with('.') || name.contains(".sync-conflict-") {
            continue;
        }
        let Ok(rel) = path.strip_prefix(base) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            folders.push(rel);
            walk(base, &path, files, folders)?;
        } else if path.is_file() {
            files.push(rel);
        }
    }
    Ok(())
}

/// The topic id of the folder holding `rel`, or the Documents topic.
fn parent_of(rel: &str) -> String {
    match rel.rsplit_once('/') {
        Some((dir, _)) => id_from("f", dir.as_bytes()),
        None => ROOT.to_string(),
    }
}

fn name_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(rel, |(_, n)| n)
}

fn extra_of(t: &Topic, key: &str) -> Option<String> {
    t.extra.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

/// Write `t` only if its bytes differ from what's on disk, so an unchanged
/// scan produces no writes (and so no Syncthing traffic, and no watcher event).
fn write_if_changed(o: &Open, t: &Topic) -> Result<bool, String> {
    if let Some(path) = o.index.lock().map_err(|e| e.to_string())?.file_of(&t.id)? {
        if fs::read_to_string(&path).is_ok_and(|cur| cur == t.serialize()) {
            return Ok(false);
        }
    }
    write_topic(o, t)?;
    Ok(true)
}

fn document_topic(id: &str, rel: &str, content_hash: &str, missing: bool) -> Topic {
    let mut extra = vec![("file".to_string(), rel.to_string()), ("hash".to_string(), content_hash.to_string())];
    if missing {
        extra.push(("missing".to_string(), "true".to_string()));
    }
    Topic {
        id: id.to_string(),
        parent: Some(parent_of(rel)),
        pos: pos_for(name_of(rel), false),
        title: topic::clean_title(name_of(rel)),
        kind: "document".into(),
        extra,
        ..Default::default()
    }
}

/// Bring the topic tree under `Documents` in line with what's in `docs/`.
/// Returns the ids of documents whose text still needs extracting.
pub(crate) fn scan(o: &Open) -> Result<Vec<String>, String> {
    let base = o.dir.join("docs");
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    walk(&base, &base, &mut files, &mut folders)?;
    files.sort();
    folders.sort();

    // What we already know about, read from the topic files themselves (the
    // index doesn't carry `file:`/`hash:`).
    let known_ids = o.index.lock().map_err(|e| e.to_string())?.ids_of_kind(&["document", "folder"])?;
    let known: Vec<Topic> = known_ids.iter().filter_map(|id| read(o, id).ok()).collect();
    // Two known topics can share a hash (the same file copied twice), so take
    // the lowest id rather than whichever the index happened to list last:
    // both machines have to pick the same one.
    let mut by_hash: BTreeMap<String, &Topic> = BTreeMap::new();
    for t in known.iter().filter(|t| t.kind == "document") {
        if let Some(h) = extra_of(t, "hash") {
            let slot = by_hash.entry(h).or_insert(t);
            if t.id < slot.id {
                *slot = t;
            }
        }
    }
    let by_path: BTreeMap<String, &Topic> = known
        .iter()
        .filter(|t| t.kind == "document")
        .filter_map(|t| extra_of(t, "file").map(|f| (f, t)))
        .collect();

    let mut seen = Vec::new();
    let mut needs_text = Vec::new();
    // Ids handed out in this scan, so no two files ever share a topic.
    let mut claimed: BTreeSet<String> = BTreeSet::new();
    let on_disk: BTreeSet<&str> = files.iter().map(String::as_str).collect();

    for rel in &folders {
        let id = id_from("f", rel.as_bytes());
        seen.push(id.clone());
        write_if_changed(
            o,
            &Topic {
                id,
                parent: Some(parent_of(rel)),
                pos: pos_for(name_of(rel), true),
                title: topic::clean_title(name_of(rel)),
                kind: "folder".into(),
                ..Default::default()
            },
        )?;
    }

    for rel in &files {
        let bytes = match fs::read(base.join(rel)) {
            Ok(b) => b,
            Err(_) => continue, // being written, or no permission: catch it next scan
        };
        let h = hash(&bytes);
        // Same content somewhere → the file moved or was renamed, but only if
        // that other file is gone. If it's still on disk this is a *copy* —
        // the same exhibit filed in two places — and it needs its own topic
        // rather than stealing the original's. Otherwise same path → the
        // content changed. Either way the id is kept.
        let moved = by_hash.get(&h).filter(|t| match extra_of(t, "file") {
            Some(old) => old == *rel || !on_disk.contains(old.as_str()),
            None => false,
        });
        let id = moved
            .or_else(|| by_path.get(rel))
            .map(|t| t.id.clone())
            .filter(|id| !claimed.contains(id))
            // A file we've never seen: its id comes from content *and* path,
            // so two copies differ while both machines still agree.
            .unwrap_or_else(|| id_from("d", &[bytes.as_slice(), rel.as_bytes()].concat()));
        claimed.insert(id.clone());
        seen.push(id.clone());
        write_if_changed(o, &document_topic(&id, rel, &h, false))?;
        if !text_path(o, &id).exists() {
            needs_text.push(id);
        }
    }

    // Anything we knew about but didn't see is gone: keep the topic (it may
    // be referenced) and mark it, so it renders as missing.
    for t in &known {
        if seen.contains(&t.id) || extra_of(t, "missing").is_some() {
            continue;
        }
        let mut gone = t.clone();
        gone.extra.push(("missing".to_string(), "true".to_string()));
        write_if_changed(o, &gone)?;
    }
    Ok(needs_text)
}

// ---- Text extraction -----------------------------------------------------

fn text_path(o: &Open, id: &str) -> PathBuf {
    o.dir.join("docs-text").join(format!("{id}.txt"))
}

/// Run a command, returning its stdout. `None` if the tool isn't installed —
/// the app degrades gracefully rather than failing. Tools are looked for in
/// Homebrew's folders too (see tools.rs).
fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = crate::tools::command(program).args(args).output().ok()?;
    if !out.status.success() && out.stdout.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Ask the platform's built-in reader: PDFKit and Vision on macOS
/// (macos/extract.swift), PDFium and Windows' OCR on Windows (winextract.rs).
/// `None` on Linux, or if it couldn't read the file, so the caller falls
/// back to poppler and tesseract.
fn native(mode: &str, path: &Path) -> Option<String> {
    // Tests can't start the app as a child process: call it directly.
    #[cfg(all(windows, test))]
    return crate::winextract::run(mode, path).ok();
    #[cfg(not(all(windows, test)))]
    {
        let mut cmd = crate::tools::native_extractor()?;
        let out = cmd.arg(mode).arg(path).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

/// Text a route produced, if it produced any.
fn nonempty(text: Option<String>) -> Option<String> {
    text.filter(|t| !t.trim().is_empty())
}

fn page_count(path: &Path) -> Option<usize> {
    if let Some(n) = native("pages", path).and_then(|n| n.trim().parse().ok()) {
        return Some(n);
    }
    let info = run("pdfinfo", &[&path.to_string_lossy()])?;
    info.lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .and_then(|n| n.trim().parse().ok())
}

/// OCR a PDF or an image: Vision (macOS) or Windows' OCR, else tesseract.
fn ocr(path: &Path) -> Option<String> {
    if let Some(t) = nonempty(native("ocr", path)) {
        return Some(t);
    }
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        ocr_pdf(path)
    } else {
        nonempty(run("tesseract", &[&path.to_string_lossy(), "stdout"]))
    }
}

/// OCR a PDF by rendering each page and running tesseract over it.
fn ocr_pdf(path: &Path) -> Option<String> {
    let tmp = std::env::temp_dir().join(format!("wireframe-ocr-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).ok()?;
    let prefix = tmp.join("page");
    run("pdftoppm", &["-r", "150", "-png", &path.to_string_lossy(), &prefix.to_string_lossy()])?;
    let mut pages: Vec<PathBuf> =
        fs::read_dir(&tmp).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    pages.sort();
    let mut text = String::new();
    for page in pages {
        if let Some(t) = run("tesseract", &[&page.to_string_lossy(), "stdout"]) {
            text.push_str(&t);
            text.push('\n');
        }
    }
    let _ = fs::remove_dir_all(&tmp);
    (!text.trim().is_empty()).then_some(text)
}

/// Below this many non-space characters, a PDF is treated as having no real
/// text layer (a scan usually yields a handful of stray marks, not nothing).
const THIN_TEXT: usize = 80;
/// Above this many pages, OCR is slow enough to need asking for.
const OCR_PAGE_LIMIT: usize = 20;

/// What to do with a PDF, given what `pdftotext` got out of it.
#[derive(PartialEq, Debug)]
pub(crate) enum PdfPlan {
    /// It has a text layer; use it.
    UseText,
    /// Little or no text, and small enough to OCR now.
    Ocr,
    /// Little or no text, but too long to OCR without being asked.
    OfferOcr,
}

pub(crate) fn pdf_plan(text: &str, pages: usize, force: bool) -> PdfPlan {
    if force {
        return PdfPlan::Ocr;
    }
    if text.trim().len() >= THIN_TEXT {
        return PdfPlan::UseText;
    }
    if pages < OCR_PAGE_LIMIT { PdfPlan::Ocr } else { PdfPlan::OfferOcr }
}

/// Extract a document's text. `force_ocr` runs OCR regardless of size.
fn extract(path: &Path, force_ocr: bool) -> Option<String> {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let p = path.to_string_lossy().into_owned();
    match ext.as_str() {
        "pdf" => {
            // PDFKit (macOS) or PDFium (Windows), else poppler.
            let text = nonempty(native("text", path))
                .or_else(|| run("pdftotext", &["-layout", &p, "-"]))
                .unwrap_or_default();
            // A page count we can't read counts as "very long", so an odd
            // PDF gets offered for OCR rather than silently chewed on.
            let pages = page_count(path).unwrap_or(usize::MAX);
            match pdf_plan(&text, pages, force_ocr) {
                PdfPlan::UseText | PdfPlan::OfferOcr => Some(text),
                // If OCR produces nothing, keep whatever the text layer had.
                PdfPlan::Ocr => ocr(path).or(Some(text)),
            }
        }
        // Read in Rust first (office.rs: no outside tool on any platform),
        // then `textutil` (macOS) or pandoc for anything that didn't parse.
        "docx" | "odt" | "rtf" => {
            let own = match ext.as_str() {
                "docx" => crate::office::docx(path),
                "odt" => crate::office::odt(path),
                _ => crate::office::rtf(path),
            };
            nonempty(own)
                .or_else(|| nonempty(textutil(&p)))
                .or_else(|| run("pandoc", &["-t", "plain", "-o", "-", &p]))
        }
        "html" | "htm" => nonempty(textutil(&p)).or_else(|| run("pandoc", &["-t", "plain", "-o", "-", &p])),
        "epub" => run("pandoc", &["-t", "plain", "-o", "-", &p]),
        // Old binary Word files: no Rust reader. `soffice` is LibreOffice's
        // name on Windows (and macOS); `libreoffice` is the Linux launcher.
        "doc" => nonempty(textutil(&p))
            .or_else(|| run("antiword", &[&p]))
            .or_else(|| run("libreoffice", &["--headless", "--cat", &p]))
            .or_else(|| run("soffice", &["--headless", "--cat", &p])),
        "txt" | "md" | "csv" | "json" | "log" => fs::read_to_string(path).ok(),
        "png" | "jpg" | "jpeg" | "tif" | "tiff" | "webp" | "heic" => ocr(path),
        _ => None,
    }
}

/// macOS's built-in converter (Word, RTF, OpenDocument, HTML → plain text).
fn textutil(p: &str) -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    run("/usr/bin/textutil", &["-convert", "txt", "-stdout", p])
}

/// Where to read a document and where its text goes.
///
/// Extraction is split in two so the vault lock is only held while working
/// this out: running `tesseract` over a scanned PDF takes minutes, and doing
/// that under the lock would freeze every other command.
pub(crate) struct Job {
    pub src: PathBuf,
    pub out: PathBuf,
}

/// What extracting `id` would need, or None if there's nothing to do.
pub(crate) fn plan(o: &Open, id: &str, force: bool) -> Result<Option<Job>, String> {
    let out = text_path(o, id);
    if out.exists() && !force {
        return Ok(None);
    }
    let t = read(o, id)?;
    let Some(rel) = extra_of(&t, "file") else { return Ok(None) };
    let src = o.dir.join("docs").join(&rel);
    Ok(src.is_file().then_some(Job { src, out }))
}

/// Run an extraction. Takes no lock, so it can be slow.
pub(crate) fn run_job(job: &Job, force: bool) -> Result<bool, String> {
    let Some(text) = extract(&job.src, force) else { return Ok(false) };
    fs::create_dir_all(job.out.parent().ok_or("no docs-text dir")?).map_err(|e| e.to_string())?;
    write_atomic(&job.out, text.as_bytes())?;
    Ok(true)
}

/// Extract the text of `id` into `docs-text/`, unless it's already there.
/// Only the tests take both steps at once: everywhere else plans under the
/// vault lock and then runs the (slow) job without holding it.
#[cfg(test)]
pub(crate) fn extract_one(o: &Open, id: &str, force: bool) -> Result<bool, String> {
    match plan(o, id, force)? {
        Some(job) => run_job(&job, force),
        None => Ok(false),
    }
}

/// Make a document's freshly extracted text searchable. Its topic file
/// didn't change, so reconciling wouldn't pick the text up on its own.
pub(crate) fn index_text(state: &State<AppState>, id: &str) {
    let done = with_open(state, |o| o.index.lock().map_err(|e| e.to_string())?.reindex_text(id));
    if let Err(e) = done {
        eprintln!("wireframe: indexing text of {id}: {e}");
    }
}

// ---- Commands ------------------------------------------------------------

/// Rescan `docs/`. Extraction is left to `extract_docs` so the scan returns
/// quickly and the outline updates before any OCR starts.
#[tauri::command]
pub fn scan_docs(state: State<AppState>) -> Result<Vec<String>, String> {
    with_open(&state, scan)
}

/// Extract each document's text, taking the lock only between documents.
#[tauri::command]
pub fn extract_docs(state: State<AppState>, ids: Vec<String>) -> Result<Vec<String>, String> {
    let mut done = Vec::new();
    for id in &ids {
        let job = with_open(&state, |o| plan(o, id, false))?;
        let Some(job) = job else { continue };
        match run_job(&job, false) {
            Ok(true) => {
                index_text(&state, id);
                done.push(id.clone());
            }
            Ok(false) => {}
            Err(e) => eprintln!("wireframe: extract {id}: {e}"),
        }
    }
    Ok(done)
}

/// "OCR anyway" for a PDF too large to have been done automatically.
#[tauri::command]
pub fn ocr_document(state: State<AppState>, id: String) -> Result<bool, String> {
    let job = with_open(&state, |o| plan(o, &id, true))?;
    match job {
        Some(job) => {
            let done = run_job(&job, true)?;
            if done {
                index_text(&state, &id);
            }
            Ok(done)
        }
        None => Ok(false),
    }
}

/// The extracted text of a document, if it has been extracted.
#[tauri::command]
pub fn document_text(state: State<AppState>, id: String) -> Result<Option<String>, String> {
    with_open(&state, |o| Ok(fs::read_to_string(text_path(o, &id)).ok()))
}

fn doc_path(o: &Open, id: &str) -> Result<PathBuf, String> {
    let t = read(o, id)?;
    let rel = extra_of(&t, "file").ok_or("Not a document")?;
    Ok(o.dir.join("docs").join(rel))
}

#[tauri::command]
pub fn open_document(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let path = with_open(&state, |o| doc_path(o, &id))?;
    app.opener().open_path(path.to_string_lossy(), None::<String>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reveal_document(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let path = with_open(&state, |o| doc_path(o, &id))?;
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

// ---- Renaming --------------------------------------------------------------

/// The file name a rename should use, or why it can't. One path component,
/// not hidden (the scan skips dot-files) and not shaped like a Syncthing
/// conflict copy. The original extension is kept if the new name doesn't
/// end with it, so a rename can't stop a PDF being read as a PDF.
pub(crate) fn checked_name(old: &str, new: &str) -> Result<String, String> {
    let new = new.trim();
    if new.is_empty() {
        return Err("The name can't be empty.".into());
    }
    if new.contains('/') || new.contains('\\') {
        return Err("The name can't contain / or \\. Move the file in your file manager to change its folder.".into());
    }
    // Names Windows can't store. Refused everywhere, not only on Windows:
    // the vault may sync to a Windows machine, where such a file would fail
    // to arrive.
    if let Some(c) = new.chars().find(|c| r#"<>:"|?*"#.contains(*c)) {
        return Err(format!("The name can't contain {c} (Windows doesn't allow < > : \" | ? * in file names)."));
    }
    if new.starts_with('.') {
        return Err("The name can't start with a dot (the file would be hidden).".into());
    }
    if new.contains(".sync-conflict-") || new.chars().any(char::is_control) {
        return Err("That name isn't allowed.".into());
    }
    let ext = Path::new(old).extension().and_then(|e| e.to_str()).unwrap_or("");
    let name = if !ext.is_empty() && !new.to_lowercase().ends_with(&format!(".{}", ext.to_lowercase())) {
        format!("{new}.{ext}")
    } else {
        new.to_string()
    };
    if name.len() > 255 {
        return Err("The name is too long.".into());
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("The name can't end with a dot or a space (Windows doesn't allow it).".into());
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    if reserved {
        return Err(format!("“{stem}” is a name Windows reserves for devices; choose another."));
    }
    Ok(name)
}

/// Rename a document's file in place (same folder), then rescan so its topic
/// follows at once. The scan matches the file by hash, so the id, and every
/// `@doc` reference to it, survives; the other machine sees Syncthing's
/// rename and reaches the same topic file by the same route.
pub(crate) fn rename(o: &Open, id: &str, new_name: &str) -> Result<(), String> {
    let t = read(o, id)?;
    if t.kind != "document" {
        return Err("Only documents can be renamed here.".into());
    }
    if extra_of(&t, "missing").is_some() {
        return Err("The file is missing, so it can't be renamed.".into());
    }
    let rel = extra_of(&t, "file").ok_or("Not a document")?;
    let name = checked_name(name_of(&rel), new_name)?;
    let new_rel = match rel.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{name}"),
        None => name,
    };
    if new_rel == rel {
        return Ok(());
    }
    let base = o.dir.join("docs");
    // `rename` would silently replace another file. A change of case only is
    // allowed: on a case-insensitive disk the "other file" is this one.
    if base.join(&new_rel).exists() && new_rel.to_lowercase() != rel.to_lowercase() {
        return Err(format!("There's already a file called “{}” there.", name_of(&new_rel)));
    }
    fs::rename(base.join(&rel), base.join(&new_rel)).map_err(|e| e.to_string())?;
    scan(o)?;
    Ok(())
}

#[tauri::command]
pub fn rename_document(state: State<AppState>, id: String, name: String) -> Result<(), String> {
    with_open(&state, |o| rename(o, &id, &name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(o: &Open, parent: &str) -> Vec<String> {
        o.index.lock().unwrap().children(Some(parent)).unwrap().into_iter().map(|(i, _)| i).collect()
    }

    fn title_of(o: &Open, id: &str) -> String {
        read(o, id).unwrap().title
    }

    #[test]
    fn scan_builds_folders_and_documents() {
        let tmp = std::env::temp_dir().join(format!("wireframe-docs-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let docs = o.dir.join("docs");
        fs::create_dir_all(docs.join("filings")).unwrap();
        fs::write(docs.join("notes.txt"), "hello").unwrap();
        fs::write(docs.join("filings/10-k.txt"), "annual report").unwrap();

        scan(&o).unwrap();
        let top = ids(&o, ROOT);
        assert_eq!(top.len(), 2, "one folder, one file");
        // Folders sort before files.
        assert_eq!(title_of(&o, &top[0]), "filings");
        assert_eq!(title_of(&o, &top[1]), "notes.txt");
        let inside = ids(&o, &top[0]);
        assert_eq!(inside.len(), 1);
        assert_eq!(title_of(&o, &inside[0]), "10-k.txt");

        // A second scan is a no-op: nothing is rewritten.
        let doc_id = top[1].clone();
        let before = fs::read_to_string(o.topics_dir.join(format!("{doc_id}.md"))).unwrap();
        scan(&o).unwrap();
        assert_eq!(fs::read_to_string(o.topics_dir.join(format!("{doc_id}.md"))).unwrap(), before);
        assert_eq!(ids(&o, ROOT).len(), 2, "no duplicates");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn rename_keeps_the_id_and_content_change_keeps_it_too() {
        let tmp = std::env::temp_dir().join(format!("wireframe-docmove-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let docs = o.dir.join("docs");
        fs::write(docs.join("a.txt"), "the same bytes").unwrap();
        scan(&o).unwrap();
        let id = ids(&o, ROOT)[0].clone();

        // Renamed: matched by hash, so the id survives and only `file:` moves.
        fs::rename(docs.join("a.txt"), docs.join("b.txt")).unwrap();
        scan(&o).unwrap();
        assert_eq!(ids(&o, ROOT), [id.clone()], "no second topic");
        let t = read(&o, &id).unwrap();
        assert_eq!(extra_of(&t, "file").unwrap(), "b.txt");
        assert_eq!(t.title, "b.txt");

        // Edited in place: matched by path, so the id survives and `hash:` moves.
        fs::write(docs.join("b.txt"), "different bytes now").unwrap();
        scan(&o).unwrap();
        assert_eq!(ids(&o, ROOT), [id.clone()]);
        assert_eq!(extra_of(&read(&o, &id).unwrap(), "hash").unwrap(), hash(b"different bytes now"));

        // Deleted: the topic stays, marked missing.
        fs::remove_file(docs.join("b.txt")).unwrap();
        scan(&o).unwrap();
        assert_eq!(ids(&o, ROOT), [id.clone()]);
        assert_eq!(extra_of(&read(&o, &id).unwrap(), "missing").unwrap(), "true");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn checked_name_rules() {
        assert_eq!(checked_name("a.pdf", "Exhibit 4").unwrap(), "Exhibit 4.pdf");
        assert_eq!(checked_name("a.pdf", " Exhibit 4.PDF ").unwrap(), "Exhibit 4.PDF");
        assert_eq!(checked_name("a.pdf", "v1.2").unwrap(), "v1.2.pdf");
        assert_eq!(checked_name("README", "notes").unwrap(), "notes");
        assert!(checked_name("a.pdf", "").is_err());
        assert!(checked_name("a.pdf", "x/y").is_err());
        assert!(checked_name("a.pdf", ".hidden").is_err());
        assert!(checked_name("a.pdf", "a.sync-conflict-1.pdf").is_err());
        // Names Windows can't store, refused on every platform.
        for bad in ["Q3: results", "what?", "a|b", "<draft>", "say \"hi\"", "star*", "CON", "nul", "com1", "LPT9.backup"] {
            assert!(checked_name("a.pdf", bad).is_err(), "{bad} should be refused");
        }
        assert!(checked_name("README", "notes.").is_err(), "a trailing dot");
        assert_eq!(checked_name("a.pdf", "Console notes").unwrap(), "Console notes.pdf");
        assert_eq!(checked_name("a.pdf", "COM0 list").unwrap(), "COM0 list.pdf");
    }

    #[test]
    fn renaming_keeps_the_topic_and_refuses_to_overwrite() {
        let tmp = std::env::temp_dir().join(format!("wireframe-docrename-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let docs = o.dir.join("docs");
        fs::create_dir_all(docs.join("filings")).unwrap();
        fs::write(docs.join("filings/scan001.pdf"), "pdf bytes").unwrap();
        fs::write(docs.join("filings/taken.pdf"), "other bytes").unwrap();
        scan(&o).unwrap();
        let folder = ids(&o, ROOT)[0].clone();
        let id = ids(&o, &folder).into_iter().find(|i| title_of(&o, i) == "scan001.pdf").unwrap();

        rename(&o, &id, "10-K 2023").unwrap();
        assert!(docs.join("filings/10-K 2023.pdf").exists());
        assert!(!docs.join("filings/scan001.pdf").exists());
        let t = read(&o, &id).unwrap();
        assert_eq!(t.title, "10-K 2023.pdf");
        assert_eq!(extra_of(&t, "file").unwrap(), "filings/10-K 2023.pdf");
        assert_eq!(ids(&o, &folder).len(), 2, "same topic, not a new one");

        let err = rename(&o, &id, "taken").unwrap_err();
        assert!(err.contains("already"), "{err}");
        assert_eq!(fs::read_to_string(docs.join("filings/taken.pdf")).unwrap(), "other bytes");

        // A change of case only goes through.
        rename(&o, &id, "10-k 2023").unwrap();
        assert_eq!(read(&o, &id).unwrap().title, "10-k 2023.pdf");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn a_copy_gets_its_own_topic_and_a_rename_still_doesnt() {
        let tmp = std::env::temp_dir().join(format!("wireframe-doccopy-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let docs = o.dir.join("docs");
        fs::write(docs.join("exhibit.pdf"), "the same bytes").unwrap();
        scan(&o).unwrap();
        let original = ids(&o, ROOT)[0].clone();
        fs::create_dir_all(docs.join("filings")).unwrap();

        // The same exhibit filed in a second place: identical content, but a
        // separate file, so it gets a topic of its own and the original keeps
        // both its id and its path.
        fs::write(docs.join("filings/exhibit.pdf"), "the same bytes").unwrap();
        scan(&o).unwrap();
        let folder = ids(&o, ROOT)[0].clone();
        let copy = ids(&o, &folder);
        assert_eq!(copy.len(), 1, "the copy has its own topic");
        assert_ne!(copy[0], original, "and its own id");
        assert_eq!(extra_of(&read(&o, &copy[0]).unwrap(), "file").unwrap(), "filings/exhibit.pdf");
        let still = read(&o, &original).unwrap();
        assert_eq!(extra_of(&still, "file").unwrap(), "exhibit.pdf", "the original didn't move");
        assert!(extra_of(&still, "missing").is_none());

        // Deleting the original is a deletion, not a rename of it onto the
        // copy: the copy keeps its id and the original is marked missing.
        fs::remove_file(docs.join("exhibit.pdf")).unwrap();
        scan(&o).unwrap();
        assert_eq!(ids(&o, &folder), copy, "the copy is untouched");
        assert_eq!(extra_of(&read(&o, &original).unwrap(), "missing").unwrap(), "true");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn two_machines_agree_on_a_copy() {
        // Two copies of one file, scanned by two separate vaults: the ids are
        // derived from content *and* path, so both machines still agree.
        let mk = |suffix: &str| {
            let tmp = std::env::temp_dir().join(format!("wireframe-detcopy{suffix}-{}", std::process::id()));
            let o = Open::for_test(&tmp);
            fs::create_dir_all(o.dir.join("docs/sub")).unwrap();
            fs::write(o.dir.join("docs/one.txt"), "same").unwrap();
            fs::write(o.dir.join("docs/sub/one.txt"), "same").unwrap();
            scan(&o).unwrap();
            let mut got: Vec<String> = fs::read_dir(&o.topics_dir)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            got.sort();
            let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
            got
        };
        let (a, b) = (mk("a"), mk("b"));
        assert_eq!(a.len(), 4, "Documents, the folder and both copies");
        assert_eq!(a, b);
    }

    #[test]
    fn two_machines_produce_identical_files() {
        // The same docs/ folder scanned by two separate vaults must give
        // byte-identical topic files, or Syncthing sees a conflict.
        let mk = |suffix: &str| {
            let tmp = std::env::temp_dir().join(format!("wireframe-det{suffix}-{}", std::process::id()));
            let o = Open::for_test(&tmp);
            fs::create_dir_all(o.dir.join("docs/sub")).unwrap();
            fs::write(o.dir.join("docs/one.txt"), "one").unwrap();
            fs::write(o.dir.join("docs/sub/two.txt"), "two").unwrap();
            scan(&o).unwrap();
            let mut files: Vec<(String, String)> = fs::read_dir(&o.topics_dir)
                .unwrap()
                .flatten()
                .map(|e| {
                    (e.file_name().to_string_lossy().into_owned(), fs::read_to_string(e.path()).unwrap())
                })
                .collect();
            files.sort();
            (tmp, files)
        };
        let (tmp_a, a) = mk("a");
        let (tmp_b, b) = mk("b");
        assert_eq!(a, b);
        assert!(a.len() >= 3, "documents topic, folder, two files");
        let _ = fs::remove_dir_all(&tmp_a); // best effort: Windows keeps open files
        let _ = fs::remove_dir_all(&tmp_b); // best effort: Windows keeps open files
    }

    #[test]
    fn pdf_ocr_decision() {
        let real = "x".repeat(THIN_TEXT);
        assert_eq!(pdf_plan(&real, 300, false), PdfPlan::UseText, "has a text layer");
        // A scan: a few stray marks, or nothing at all.
        assert_eq!(pdf_plan("", 3, false), PdfPlan::Ocr);
        assert_eq!(pdf_plan("  \n ", 3, false), PdfPlan::Ocr);
        assert_eq!(pdf_plan("page 1", 19, false), PdfPlan::Ocr, "just under the limit");
        assert_eq!(pdf_plan("page 1", 20, false), PdfPlan::OfferOcr, "too long to do unasked");
        // An unreadable page count must not trigger a silent huge OCR.
        assert_eq!(pdf_plan("", usize::MAX, false), PdfPlan::OfferOcr);
        // "OCR anyway" overrides all of it, text layer included.
        assert_eq!(pdf_plan(&real, usize::MAX, true), PdfPlan::Ocr);
    }

    /// The macOS route: PDFKit for a PDF's text layer, Vision for a scan.
    /// Makes its own files with tools that come with macOS (cupsfilter, sips).
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_reads_pdfs_and_scans_without_poppler() {
        assert!(crate::tools::native_extractor().is_some(), "build.rs should have built wireframe-extract");
        let tmp = std::env::temp_dir().join(format!("wireframe-apple-{}", std::process::id()));
        fs::create_dir_all(&tmp).unwrap();

        // A PDF with a text layer.
        let txt = tmp.join("report.txt");
        fs::write(&txt, "LARKSPUR HOLDINGS LLC\nTurnover rose to 8.4m pounds.\n").unwrap();
        let pdf = std::process::Command::new("/usr/sbin/cupsfilter").arg(&txt).output().unwrap().stdout;
        fs::write(tmp.join("report.pdf"), pdf).unwrap();
        let text = extract(&tmp.join("report.pdf"), false).unwrap();
        assert!(text.contains("Turnover rose to 8.4m"), "{text}");
        assert_eq!(page_count(&tmp.join("report.pdf")), Some(1));

        // A scan: an image-only PDF of a screenshot, so it goes to OCR.
        let shot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../static/tutorial/documents.png");
        let scan = tmp.join("scan.pdf");
        let ok = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "pdf"])
            .arg(&shot)
            .arg("--out")
            .arg(&scan)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok);
        let text = extract(&scan, false).unwrap();
        assert!(text.contains("ANNUAL REPORT AND ACCOUNTS"), "{text}");

        // An image on its own.
        let text = extract(&shot, false).unwrap();
        assert!(text.contains("Directors"), "{text}");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn extracts_plain_text() {
        let tmp = std::env::temp_dir().join(format!("wireframe-doctext-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        fs::write(o.dir.join("docs/notes.txt"), "findings here").unwrap();
        let needs = scan(&o).unwrap();
        assert_eq!(needs.len(), 1);
        assert!(extract_one(&o, &needs[0], false).unwrap());
        assert_eq!(fs::read_to_string(text_path(&o, &needs[0])).unwrap(), "findings here");
        // Already extracted: skipped.
        assert!(!extract_one(&o, &needs[0], false).unwrap());
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }
}
