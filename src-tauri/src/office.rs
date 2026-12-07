//! Plain text out of Word (`.docx`), OpenDocument (`.odt`) and RTF files, in
//! Rust, so no outside tool is needed on any platform. That matters most on
//! Windows, which has nothing like macOS's `textutil`, and it spares Linux
//! from needing pandoc just to read documents.
//!
//! The aim is searchable text, not a faithful rendering: paragraphs become
//! lines, table cells are separated by tabs, and formatting is dropped.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

/// Read `name` out of the zip at `path`.
fn zip_entry(path: &Path, name: &str) -> Option<String> {
    let mut archive = zip::ZipArchive::new(File::open(path).ok()?).ok()?;
    let mut entry = archive.by_name(name).ok()?;
    let mut text = String::new();
    entry.read_to_string(&mut text).ok()?;
    Some(text)
}

/// What an XML element contributes to the text.
enum Kind {
    /// Text inside it is kept, and it ends with a line break (an ODF paragraph).
    Para,
    /// Text inside it is kept (Word's `w:t`).
    Keep,
    /// It ends with a line break (a Word paragraph, a table row).
    EndLine,
    /// It ends with a tab (a table cell).
    EndTab,
    /// It stands for this text where it occurs (a tab, a line break, spaces).
    Insert(String),
    Ignore,
}

/// Walk an XML document, keeping the text `classify` says to. It's asked
/// about each element by local name, with the start tag when there is one
/// (for attributes); on a closing tag it gets `None`.
fn xml_text(xml: &str, classify: impl Fn(&str, Option<&quick_xml::events::BytesStart>) -> Kind) -> String {
    let mut reader = Reader::from_str(xml);
    let mut out = String::new();
    let mut inside = 0usize; // depth inside elements whose text is kept
    let end_line = |out: &mut String| {
        if out.ends_with('\t') {
            out.pop(); // a row's last cell: the row ends the line, not a tab
        }
        out.push('\n');
    };
    let end_tab = |out: &mut String| {
        if out.ends_with('\n') {
            out.pop(); // the paragraph inside a cell: the cell ends with a tab
        }
        out.push('\t');
    };
    // A read error ends the loop: keep what we have from a damaged file.
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(e) => match classify(e.local_name().into_inner(), Some(&e)) {
                Kind::Para | Kind::Keep => inside += 1,
                Kind::Insert(s) => out.push_str(&s),
                _ => {}
            },
            Event::Empty(e) => match classify(e.local_name().into_inner(), Some(&e)) {
                Kind::Insert(s) => out.push_str(&s),
                Kind::Para | Kind::EndLine => end_line(&mut out),
                Kind::EndTab => end_tab(&mut out),
                _ => {}
            },
            Event::End(e) => match classify(e.local_name().into_inner(), None) {
                Kind::Keep => inside = inside.saturating_sub(1),
                Kind::Para => {
                    inside = inside.saturating_sub(1);
                    end_line(&mut out);
                }
                Kind::EndLine => end_line(&mut out),
                Kind::EndTab => end_tab(&mut out),
                _ => {}
            },
            Event::Text(t) if inside > 0 => out.push_str(&t.xml10_content()),
            Event::CData(t) if inside > 0 => out.push_str(&t.into_inner()),
            Event::GeneralRef(r) if inside > 0 => {
                if let Ok(s) = quick_xml::escape::unescape(&format!("&{};", r.xml10_content())) {
                    out.push_str(&s);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    tidy(&out)
}

/// Trim trailing spaces and squeeze runs of blank lines.
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in s.lines().map(str::trim_end) {
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_string()
}

/// A Word document: the text of `word/document.xml`.
pub fn docx(path: &Path) -> Option<String> {
    let xml = zip_entry(path, "word/document.xml")?;
    Some(xml_text(&xml, |name, start| match name {
        "t" => Kind::Keep,
        "p" | "tr" => Kind::EndLine,
        "tc" => Kind::EndTab,
        "br" | "cr" => Kind::Insert("\n".into()),
        // A tab in the text, not a tab stop (`<w:tab w:val="left" w:pos=…/>`
        // in a paragraph's properties).
        "tab" if start.is_some_and(|s| s.try_get_attribute("w:val").ok().flatten().is_none()) => Kind::Insert("\t".into()),
        _ => Kind::Ignore,
    }))
}

/// An OpenDocument text: the text of `content.xml`.
pub fn odt(path: &Path) -> Option<String> {
    let xml = zip_entry(path, "content.xml")?;
    Some(xml_text(&xml, |name, start| match name {
        "p" | "h" => Kind::Para,
        "line-break" => Kind::Insert("\n".into()),
        "tab" => Kind::Insert("\t".into()),
        "s" => {
            let n = start
                .and_then(|s| s.try_get_attribute("text:c").ok().flatten())
                .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()?.parse::<usize>().ok())
                .unwrap_or(1);
            Kind::Insert(" ".repeat(n))
        }
        "table-cell" => Kind::EndTab,
        "table-row" => Kind::EndLine,
        _ => Kind::Ignore,
    }))
}

/// An RTF document. Handles groups, control words, `\'hh` (Windows-1252),
/// `\uN` with its fallback characters, and skips destinations that aren't
/// body text (font and colour tables, pictures, metadata).
pub fn rtf(path: &Path) -> Option<String> {
    rtf_text(std::fs::read(path).ok()?)
}

fn rtf_text(data: Vec<u8>) -> Option<String> {
    if !data.starts_with(b"{\\rtf") {
        return None;
    }
    // Per group: skipping it, and how many fallback characters follow \uN.
    struct Group {
        skip: bool,
        uc: usize,
    }
    let mut stack = vec![Group { skip: false, uc: 1 }];
    let mut out = String::new();
    let mut pending_skip = 0usize; // fallback characters still to drop after \uN
    let mut i = 0;
    let n = data.len();
    let mut star = false; // `{\*\dest …}`: an optional destination
    while i < n {
        let c = data[i];
        match c {
            b'{' => {
                let top = stack.last().map_or((false, 1), |g| (g.skip, g.uc));
                stack.push(Group { skip: top.0, uc: top.1 });
                star = false;
                i += 1;
            }
            b'}' => {
                if stack.len() > 1 {
                    stack.pop();
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= n {
                    break;
                }
                let d = data[i];
                if d.is_ascii_alphabetic() {
                    let start = i;
                    while i < n && data[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = &data[start..i];
                    let neg = i < n && data[i] == b'-';
                    if neg {
                        i += 1;
                    }
                    let num_start = i;
                    while i < n && data[i].is_ascii_digit() {
                        i += 1;
                    }
                    let param: Option<i64> = std::str::from_utf8(&data[num_start..i])
                        .ok()
                        .and_then(|s| s.parse().ok())
                        .map(|v: i64| if neg { -v } else { v });
                    if i < n && data[i] == b' ' {
                        i += 1; // the delimiter space belongs to the control word
                    }
                    let skipping = stack.last().is_some_and(|g| g.skip);
                    match word {
                        b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict" | b"object" | b"header"
                        | b"footer" | b"headerl" | b"headerr" | b"footerl" | b"footerr" | b"listtable"
                        | b"listoverridetable" | b"rsidtbl" | b"generator" | b"themedata" | b"colorschememapping"
                        | b"datastore" | b"latentstyles" | b"xmlnstbl" => {
                            if let Some(g) = stack.last_mut() {
                                g.skip = true;
                            }
                        }
                        _ if star => {
                            if let Some(g) = stack.last_mut() {
                                g.skip = true;
                            }
                        }
                        _ if skipping => {}
                        b"par" | b"line" | b"row" | b"sect" | b"page" => out.push('\n'),
                        b"tab" | b"cell" => out.push('\t'),
                        b"emdash" => out.push('—'),
                        b"endash" => out.push('–'),
                        b"lquote" => out.push('‘'),
                        b"rquote" => out.push('’'),
                        b"ldblquote" => out.push('“'),
                        b"rdblquote" => out.push('”'),
                        b"bullet" => out.push('•'),
                        b"uc" => {
                            if let Some(g) = stack.last_mut() {
                                g.uc = param.unwrap_or(1).max(0) as usize;
                            }
                        }
                        b"u" => {
                            if let Some(v) = param {
                                let code = if v < 0 { v + 65536 } else { v } as u32;
                                if let Some(ch) = char::from_u32(code) {
                                    out.push(ch);
                                }
                                pending_skip = stack.last().map_or(1, |g| g.uc);
                            }
                        }
                        _ => {}
                    }
                    star = false;
                } else {
                    i += 1;
                    let skipping = stack.last().is_some_and(|g| g.skip);
                    match d {
                        b'*' => star = true,
                        b'\'' => {
                            let hex = data.get(i..i + 2).and_then(|h| std::str::from_utf8(h).ok());
                            i += 2;
                            if let Some(b) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                                if pending_skip > 0 {
                                    pending_skip -= 1;
                                } else if !skipping {
                                    out.push(cp1252(b));
                                }
                            }
                        }
                        b'\\' | b'{' | b'}' if !skipping => {
                            if pending_skip > 0 {
                                pending_skip -= 1;
                            } else {
                                out.push(d as char);
                            }
                        }
                        b'~' if !skipping => out.push('\u{a0}'),
                        b'_' if !skipping => out.push('-'),
                        b'\n' | b'\r' if !skipping => out.push('\n'),
                        _ => {}
                    }
                }
            }
            b'\r' | b'\n' => i += 1, // raw line breaks in RTF source mean nothing
            _ => {
                let skipping = stack.last().is_some_and(|g| g.skip);
                if pending_skip > 0 {
                    pending_skip -= 1;
                } else if !skipping {
                    out.push(cp1252(c));
                }
                i += 1;
            }
        }
    }
    Some(tidy(&out))
}

/// A byte of Windows-1252 (RTF's usual code page) as a character.
fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}',
        '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => HIGH[(b - 0x80) as usize],
        _ => b as char, // ASCII and Latin-1 agree with Windows-1252 elsewhere
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, body) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wireframe-office-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[test]
    fn reads_word_paragraphs_tables_and_entities() {
        let p = tmp("a.docx");
        make_zip(
            &p,
            &[(
                "word/document.xml",
                r#"<?xml version="1.0"?><w:document xmlns:w="w"><w:body>
                <w:p><w:r><w:t>Larkspur</w:t></w:r><w:r><w:t xml:space="preserve"> Holdings &amp; Co</w:t></w:r></w:p>
                <w:p><w:r><w:t>Turnover</w:t><w:tab/><w:t>£8.4m</w:t><w:br/><w:t>caf&#233;</w:t></w:r></w:p>
                <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Year</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>2024</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
                <w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:instrText>IGNORED FIELD</w:instrText><w:t>End</w:t></w:r></w:p>
                </w:body></w:document>"#,
            )],
        );
        let text = docx(&p).unwrap();
        assert!(text.contains("Larkspur Holdings & Co"), "{text}");
        assert!(text.contains("Turnover\t£8.4m\ncafé"), "{text}");
        assert!(text.contains("Year\t2024\n"), "a table row is one line of cells: {text}");
        assert!(!text.contains("IGNORED"), "only w:t text counts: {text}");
        assert!(text.ends_with("End"), "{text}");
    }

    #[test]
    fn reads_opendocument_text() {
        let p = tmp("a.odt");
        make_zip(
            &p,
            &[(
                "content.xml",
                r#"<?xml version="1.0"?><office:document-content xmlns:office="o" xmlns:text="t" xmlns:style="s">
                <office:automatic-styles><style:style style:name="P1">STYLE NOISE</style:style></office:automatic-styles>
                <office:body><office:text>
                <text:h>Pell Street</text:h>
                <text:p>Bought in 2022<text:s text:c="3"/>for £2.1m<text:tab/>(deed)</text:p>
                <text:p>Line one<text:line-break/>Line two &lt;ok&gt;</text:p>
                </office:text></office:body></office:document-content>"#,
            )],
        );
        let text = odt(&p).unwrap();
        assert!(!text.contains("STYLE NOISE"), "{text}");
        assert!(text.starts_with("Pell Street\n"), "{text}");
        assert!(text.contains("Bought in 2022   for £2.1m\t(deed)"), "{text}");
        assert!(text.contains("Line one\nLine two <ok>"), "{text}");
    }

    #[test]
    fn reads_rtf_skipping_tables_and_decoding_escapes() {
        let rtf = br#"{\rtf1\ansi\deff0{\fonttbl{\f0 Times New Roman;}}{\colortbl;\red255\green0\blue0;}
{\*\generator Riched20;}{\info{\title Secret Title}}
\pard Larkspur \b Holdings\b0\par
Turnover rose to \'a38.4m \emdash  a caf\'e9.\par
Unicode: \u8364?  and \uc2\u21512\'8d\'a8 done\par
Braces \{ok\} and a backslash \\.\par
{\pict\pngblip 89504e47}Tab\tab cell\cell}"#;
        let text = rtf_text(rtf.to_vec()).unwrap();
        assert!(!text.contains("Times") && !text.contains("Secret") && !text.contains("Riched"), "{text}");
        assert!(text.starts_with("Larkspur Holdings\n"), "{text}");
        assert!(text.contains("Turnover rose to £8.4m — a café."), "{text}");
        assert!(text.contains("Unicode: €  and 合 done"), "{text}");
        assert!(text.contains("Braces {ok} and a backslash \\."), "{text}");
        assert!(!text.contains("89504e47"), "{text}");
        assert!(text.contains("Tab\tcell"), "the space after a control word is its delimiter: {text}");
        assert!(rtf_text(b"not rtf".to_vec()).is_none());
    }

    /// Real files, written by macOS's own converter, rather than hand-made XML.
    #[cfg(target_os = "macos")]
    #[test]
    fn reads_files_written_by_a_real_word_processor() {
        let html = tmp("source.html");
        std::fs::write(
            &html,
            "<html><head><meta charset=\"utf-8\"></head><body><h1>Pell Street</h1><p>Bought in 2022 for £2.1m &amp; still empty — café closed.</p>\
             <table><tr><td>Year</td><td>Revenue</td></tr><tr><td>2024</td><td>£8.4m</td></tr></table></body></html>",
        )
        .unwrap();
        for (format, read) in [("docx", docx as fn(&Path) -> Option<String>), ("odt", odt), ("rtf", rtf)] {
            let out = tmp(&format!("real.{format}"));
            let ok = std::process::Command::new("/usr/bin/textutil")
                .args(["-convert", format, "-output"])
                .arg(&out)
                .arg(&html)
                .status()
                .unwrap()
                .success();
            assert!(ok, "textutil made a .{format}");
            let text = read(&out).unwrap();
            assert!(text.contains("Pell Street"), ".{format}: {text}");
            assert!(text.contains("Bought in 2022 for £2.1m & still empty — café closed."), ".{format}: {text}");
            assert!(text.contains("2024") && text.contains("£8.4m"), ".{format}: {text}");
        }
    }

    #[test]
    fn a_damaged_or_wrong_file_gives_none_not_a_panic() {
        let p = tmp("broken.docx");
        std::fs::write(&p, b"this is not a zip").unwrap();
        assert!(docx(&p).is_none());
        assert!(odt(&p).is_none());
    }
}
