//! Export a topic and everything under it as one document.
//!
//! The tree is flattened back into headings — depth becomes `#` count, the
//! inverse of the `#` gesture that splits a topic in the editor. Markdown is
//! written directly; every other format is pandoc's job.
//!
//! See ARCHITECTURE.md → "Export".

use crate::topic::{self, Topic};
use crate::vault::{read, with_open, write_atomic, AppState, Open};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

/// What to do with `@ref(id)` lines pointing at other topics.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Refs {
    /// Quote the referenced topic's text where it's referenced.
    Inline,
    /// A "See: …" line naming it.
    List,
    /// Leave it out.
    Omit,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Format {
    pub key: String,
    pub label: String,
    pub extension: String,
    /// False when the tool it needs isn't installed.
    pub available: bool,
    /// What to install, when it isn't.
    pub needs: String,
}

/// Is `program` installed? Looked for in Homebrew's folders too: an app
/// opened from Finder doesn't get the shell's PATH (see tools.rs).
fn have(program: &str) -> bool {
    crate::tools::command(program).arg("--version").output().is_ok_and(|o| o.status.success())
}

/// The PDF engines pandoc can drive, in the order we'd rather have them.
const PDF_ENGINES: &[&str] = &["tectonic", "xelatex", "lualatex", "pdflatex", "typst", "weasyprint"];

fn pdf_engine() -> Option<&'static str> {
    PDF_ENGINES.iter().find(|e| have(e)).copied()
}

// ---- Building the document ----------------------------------------------

/// `id` and its descendants, depth first, with their depth (root = 1).
fn flatten(o: &Open, id: &str, depth: usize, out: &mut Vec<(usize, Topic)>) -> Result<(), String> {
    let t = read(o, id)?;
    // Documents and folders mirror `docs/`; they're referenced, not exported.
    if t.kind == "document" || t.kind == "folder" {
        return Ok(());
    }
    out.push((depth, t));
    let kids = o.index.lock().map_err(|e| e.to_string())?.children(Some(id))?;
    for (kid, _) in kids {
        if out.len() > 10_000 {
            break; // cycle guard, as elsewhere
        }
        flatten(o, &kid, depth + 1, out)?;
    }
    Ok(())
}

/// Point image links at the real files, in angle brackets so a vault path
/// with spaces in it still works.
fn absolutise_images(body: &str, dir: &Path) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(i) = rest.find("](images/") {
        out.push_str(&rest[..i + 2]);
        let tail = &rest[i + 2..];
        let end = tail.find([')', ' ']).unwrap_or(tail.len());
        out.push('<');
        // Forward slashes even on Windows: pandoc reads a backslash in a
        // Markdown link as an escape, and Windows takes `/` in paths.
        out.push_str(&dir.join(&tail[..end]).to_string_lossy().replace('\\', "/"));
        out.push('>');
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Is this line a footnote definition, and if so for which label?
fn definition_label(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("[^")?;
    let end = rest.find("]:")?;
    Some(&rest[..end])
}

/// Renumber one topic's footnotes into a document-wide sequence. Footnotes
/// are numbered per topic in the vault, so concatenating topics would
/// otherwise produce several `[^1]`s and pandoc would merge them.
fn renumber_footnotes(body: &str, next: &mut usize) -> String {
    let mut map: Vec<(String, usize)> = Vec::new();
    let mut number_for = |label: &str, next: &mut usize| -> usize {
        if let Some((_, n)) = map.iter().find(|(l, _)| l == label) {
            return *n;
        }
        *next += 1;
        map.push((label.to_string(), *next));
        *next
    };

    body.lines()
        .map(|line| {
            if let Some(label) = definition_label(line) {
                let n = number_for(label, next);
                return format!("[^{n}]:{}", &line[label.len() + 4..]);
            }
            // Markers inside the line.
            let mut out = String::new();
            let mut rest = line;
            while let Some(i) = rest.find("[^") {
                let after = &rest[i + 2..];
                let Some(end) = after.find(']') else { break };
                out.push_str(&rest[..i]);
                let n = number_for(&after[..end], next);
                out.push_str(&format!("[^{n}]"));
                rest = &after[end + 1..];
            }
            out.push_str(rest);
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Replace `@ref`/`@doc` lines. References become quoted text, a "See:" line
/// or nothing; documents are always named, since the file is the evidence.
fn resolve_links(o: &Open, body: &str, refs: Refs) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        let target = topic::references(trimmed).into_iter().next();
        let Some((kind, id)) = target else {
            out.push(line.to_string());
            continue;
        };
        let t = read(o, &id).ok();
        let title = t.as_ref().map(|t| t.title.clone()).unwrap_or_else(|| "deleted topic".into());
        if kind == "doc" {
            let file = t
                .as_ref()
                .and_then(|t| t.extra.iter().find(|(k, _)| k == "file").map(|(_, v)| v.clone()))
                .unwrap_or_else(|| title.clone());
            out.push(format!("*Document: {file}*"));
            continue;
        }
        match refs {
            Refs::Omit => {}
            Refs::List => out.push(format!("*See: {title}*")),
            Refs::Inline => {
                out.push(format!("> **{title}**"));
                out.push(">".into());
                // One level only: a reference inside the quoted topic stays a
                // name, so a loop like A → B → A can't run away.
                for l in t.map(|t| t.body).unwrap_or_default().lines() {
                    let inner = topic::references(l.trim()).into_iter().next();
                    match inner {
                        Some((_, inner_id)) => {
                            let name = read(o, &inner_id).map(|t| t.title).unwrap_or_else(|_| "deleted topic".into());
                            out.push(format!("> *See: {name}*"));
                        }
                        None => out.push(format!("> {l}")),
                    }
                }
            }
        }
    }
    out.join("\n")
}

/// The whole subtree as one Markdown document.
pub(crate) fn build(o: &Open, id: &str, refs: Refs) -> Result<String, String> {
    let mut topics = Vec::new();
    flatten(o, id, 1, &mut topics)?;
    if topics.is_empty() {
        return Err("Nothing to export".into());
    }
    let mut footnote = 0usize;
    let mut out = String::new();
    for (depth, t) in &topics {
        // Markdown has six heading levels; deeper topics stay at six rather
        // than turning into `#######`, which isn't a heading at all.
        out.push_str(&"#".repeat((*depth).min(6)));
        out.push(' ');
        out.push_str(if t.title.is_empty() { "Untitled" } else { &t.title });
        out.push_str("\n\n");
        let body = resolve_links(o, &t.body, refs);
        let body = absolutise_images(&body, &o.dir);
        let body = renumber_footnotes(&body, &mut footnote);
        let body = body.trim();
        if !body.is_empty() {
            out.push_str(body);
            out.push_str("\n\n");
        }
    }
    Ok(out)
}

// ---- Commands ------------------------------------------------------------

/// Which formats this machine can produce, and what's missing for the rest.
#[tauri::command]
pub fn export_formats() -> Vec<Format> {
    let pandoc = have("pandoc");
    let engine = pdf_engine();
    vec![
        Format {
            key: "md".into(),
            label: "Markdown".into(),
            extension: "md".into(),
            available: true,
            needs: String::new(),
        },
        Format {
            key: "html".into(),
            label: "HTML".into(),
            extension: "html".into(),
            available: pandoc,
            needs: if pandoc { String::new() } else { "pandoc".into() },
        },
        Format {
            key: "docx".into(),
            label: "Word".into(),
            extension: "docx".into(),
            available: pandoc,
            needs: if pandoc { String::new() } else { "pandoc".into() },
        },
        Format {
            key: "pdf".into(),
            label: "PDF".into(),
            extension: "pdf".into(),
            available: pandoc && engine.is_some(),
            needs: match (pandoc, engine) {
                (false, _) => "pandoc and a PDF engine (texlive-core, typst or weasyprint)".into(),
                (true, None) => "a PDF engine: texlive-core, typst or weasyprint".into(),
                _ => String::new(),
            },
        },
    ]
}

/// Export `id` and its sub-topics to `dest`. Returns the path written.
#[tauri::command]
pub fn export_topic(
    state: State<AppState>,
    id: String,
    format: String,
    refs: Refs,
    dest: String,
) -> Result<String, String> {
    let (markdown, dir, title) =
        with_open(&state, |o| Ok((build(o, &id, refs)?, o.dir.clone(), read(o, &id)?.title)))?;
    let dest = PathBuf::from(&dest);

    if format == "md" {
        write_atomic(&dest, markdown.as_bytes())?;
        return Ok(dest.to_string_lossy().into_owned());
    }

    // Pandoc reads the Markdown from a temp file beside the target, so a
    // vault path with odd characters never has to survive a shell.
    let tmp = dest.with_extension("wireframe-export.md");
    write_atomic(&tmp, markdown.as_bytes())?;
    // Started with the wider search path, so pandoc finds its PDF engine too.
    let mut cmd = crate::tools::command("pandoc");
    cmd.arg(&tmp)
        .arg("--from=markdown")
        .arg("--standalone")
        // Without this pandoc titles the document after the input file, which
        // is a temp name of ours rather than anything the user would know.
        .arg("--metadata")
        .arg(format!("title={}", if title.is_empty() { "Untitled" } else { &title }))
        .arg("--resource-path")
        .arg(&dir)
        .arg("-o")
        .arg(&dest);
    if format == "html" {
        cmd.arg("--embed-resources");
    }
    if format == "pdf" {
        let engine = pdf_engine().ok_or("No PDF engine installed: try texlive-core, typst or weasyprint")?;
        cmd.arg(format!("--pdf-engine={engine}"));
    }
    let out = cmd.output().map_err(|e| format!("Couldn't run pandoc: {e}"))?;
    let _ = fs::remove_file(&tmp);
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("pandoc failed: {}", why.lines().next_back().unwrap_or("unknown error")));
    }
    Ok(dest.to_string_lossy().into_owned())
}

/// Show the exported file in the system file manager.
#[tauri::command]
pub fn reveal_export(app: AppHandle, path: String) -> Result<(), String> {
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::write_topic;

    fn topic(id: &str, parent: Option<&str>, pos: &str, title: &str, body: &str) -> Topic {
        Topic {
            id: id.into(),
            parent: parent.map(Into::into),
            pos: pos.into(),
            title: title.into(),
            body: body.into(),
            kind: "topic".into(),
            ..Default::default()
        }
    }

    #[test]
    fn headings_come_back_from_depth() {
        let tmp = std::env::temp_dir().join(format!("wireframe-export-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        write_topic(&o, &topic("root", None, "a", "Root", "Opening line.")).unwrap();
        write_topic(&o, &topic("kid", Some("root"), "a", "Child", "Child text.")).unwrap();
        write_topic(&o, &topic("grand", Some("kid"), "a", "Grandchild", "")).unwrap();

        let md = build(&o, "root", Refs::List).unwrap();
        assert_eq!(
            md,
            "# Root\n\nOpening line.\n\n## Child\n\nChild text.\n\n### Grandchild\n\n",
            "got:\n{md}"
        );
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn references_follow_the_chosen_mode() {
        let tmp = std::env::temp_dir().join(format!("wireframe-exportref-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        write_topic(&o, &topic("root", None, "a", "Root", "Before.\n@ref(other)\nAfter.")).unwrap();
        write_topic(&o, &topic("other", None, "b", "Other topic", "Their text.")).unwrap();

        assert!(build(&o, "root", Refs::Omit).unwrap().contains("Before.\nAfter."));
        assert!(build(&o, "root", Refs::List).unwrap().contains("*See: Other topic*"));
        let inlined = build(&o, "root", Refs::Inline).unwrap();
        assert!(inlined.contains("> **Other topic**"), "got:\n{inlined}");
        assert!(inlined.contains("> Their text."));
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn an_inlined_reference_doesnt_follow_a_loop() {
        let tmp = std::env::temp_dir().join(format!("wireframe-exportloop-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        write_topic(&o, &topic("a", None, "a", "A", "@ref(b)")).unwrap();
        write_topic(&o, &topic("b", None, "b", "B", "B's text.\n@ref(a)")).unwrap();

        let md = build(&o, "a", Refs::Inline).unwrap();
        assert!(md.contains("> **B**"));
        assert!(md.contains("> B's text."));
        assert!(md.contains("> *See: A*"), "the second level is named, not inlined:\n{md}");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn footnotes_are_renumbered_across_topics() {
        let tmp = std::env::temp_dir().join(format!("wireframe-exportfn-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        write_topic(&o, &topic("root", None, "a", "Root", "A claim.[^1]\n\n[^1]: First source.")).unwrap();
        write_topic(&o, &topic("kid", Some("root"), "a", "Child", "Another.[^1]\n\n[^1]: Second source.")).unwrap();

        let md = build(&o, "root", Refs::List).unwrap();
        assert!(md.contains("A claim.[^1]"));
        assert!(md.contains("[^1]: First source."));
        assert!(md.contains("Another.[^2]"), "the child's footnote is renumbered:\n{md}");
        assert!(md.contains("[^2]: Second source."));
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn documents_are_named_by_file() {
        let tmp = std::env::temp_dir().join(format!("wireframe-exportdoc-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let mut doc = topic("d_1", Some("documents"), "a", "exhibit.pdf", "");
        doc.kind = "document".into();
        doc.extra = vec![("file".into(), "Court filings/exhibit.pdf".into())];
        write_topic(&o, &doc).unwrap();
        write_topic(&o, &topic("root", None, "a", "Root", "@doc(d_1)")).unwrap();

        let md = build(&o, "root", Refs::Omit).unwrap();
        assert!(md.contains("*Document: Court filings/exhibit.pdf*"), "got:\n{md}");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn image_links_point_at_the_real_files() {
        let dir = Path::new("/vault/My Notes/wireframe");
        let body = "![Org chart](images/2026-chart.png \"Source: 10-K\")\ntext";
        assert_eq!(
            absolutise_images(body, dir),
            "![Org chart](</vault/My Notes/wireframe/images/2026-chart.png> \"Source: 10-K\")\ntext"
        );
        assert_eq!(absolutise_images("no images here", dir), "no images here");
    }

    #[test]
    fn a_document_subtree_exports_nothing() {
        let tmp = std::env::temp_dir().join(format!("wireframe-exportskip-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let mut doc = topic("d_1", None, "a", "exhibit.pdf", "");
        doc.kind = "document".into();
        write_topic(&o, &doc).unwrap();
        assert!(build(&o, "d_1", Refs::List).is_err(), "a document isn't a document to export");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }
}
