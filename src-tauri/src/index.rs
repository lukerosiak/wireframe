//! Local, unsynced SQLite index over `wireframe/topics/*.md`.
//!
//! Disposable: it can always be deleted and rebuilt from the files. Lives in
//! the app data dir, outside the Syncthing folder.

use crate::topic::Topic;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const SCHEMA_VERSION: i64 = 3;

/// Private-use characters wrapping each match inside an excerpt. The frontend
/// splits on them and renders the pieces as text, so nothing from a topic is
/// ever interpreted as markup. Real notes don't contain these.
pub const HL_OPEN: &str = "\u{e000}";
pub const HL_CLOSE: &str = "\u{e001}";

const SCHEMA: &str = "
CREATE TABLE topics(
  id     TEXT PRIMARY KEY,
  parent TEXT,
  pos    TEXT NOT NULL,
  title  TEXT NOT NULL,
  kind   TEXT NOT NULL,
  file   TEXT NOT NULL UNIQUE,
  mtime  INTEGER NOT NULL,
  size   INTEGER NOT NULL,
  hash   TEXT NOT NULL
);
CREATE INDEX topics_parent ON topics(parent, pos, id);
CREATE TABLE refs(
  from_id TEXT NOT NULL,
  ord     INTEGER NOT NULL,
  kind    TEXT NOT NULL,
  to_id   TEXT NOT NULL,
  PRIMARY KEY (from_id, ord)
);
CREATE INDEX refs_to ON refs(to_id);
CREATE VIRTUAL TABLE fts USING fts5(id UNINDEXED, title, body, tokenize = 'porter unicode61');
";

#[derive(Serialize, Clone, Debug)]
pub struct OutlineNode {
    pub id: String,
    pub parent: Option<String>,
    pub pos: String,
    pub title: String,
    pub kind: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RefRow {
    pub from: String,
    pub kind: String,
    pub to: String,
}

/// One search result. `excerpt` has matches wrapped in [`HL_OPEN`]/[`HL_CLOSE`].
#[derive(Serialize, Clone, Debug)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub excerpt: String,
}

/// Which topics a search looks at.
#[derive(Clone, Copy, PartialEq)]
pub enum Scope<'a> {
    All,
    /// Written topics only — not the generated document tree.
    Topics,
    /// Documents only, searching their extracted text.
    Documents,
    /// A topic and everything under it.
    Under(&'a str),
}

pub struct Index {
    conn: Connection,
    topics_dir: PathBuf,
    /// `docs-text/`, holding the extracted text of each document.
    text_dir: PathBuf,
}

pub fn hash(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Files in `topics/` that are topics: `*.md`, not hidden/temp files, not
/// Syncthing conflict copies (handled separately in a later step).
pub fn is_topic_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    name.ends_with(".md") && !name.starts_with('.') && !name.contains(".sync-conflict-")
}

/// Turn what the user typed into an FTS5 expression, or `None` if there's
/// nothing to search for.
///
/// Every word is quoted, so FTS5 operators (`*`, `:`, `^`, `AND`, `NEAR`) are
/// read as text and a half-typed query is never a syntax error. Words are
/// ANDed; a `"quoted phrase"` stays one phrase; the last word gets a `*` so
/// results narrow as you type, which is what a search-as-you-type box has to
/// do to feel alive.
fn fts_query(input: &str) -> Option<String> {
    let mut terms: Vec<String> = Vec::new();
    let mut rest = input.trim();
    while !rest.is_empty() {
        let (term, tail) = match rest.strip_prefix('"') {
            // An unclosed quote takes the remainder: the user is mid-phrase.
            Some(after) => match after.split_once('"') {
                Some((phrase, tail)) => (phrase, tail),
                None => (after, ""),
            },
            None => match rest.split_once(char::is_whitespace) {
                Some((word, tail)) => (word, tail),
                None => (rest, ""),
            },
        };
        if !term.trim().is_empty() {
            terms.push(term.replace('"', "\"\""));
        }
        rest = tail.trim_start();
    }
    if terms.is_empty() {
        return None;
    }
    let last = terms.len() - 1;
    // Only a bare last word gets the prefix star: a finished phrase shouldn't
    // suddenly match more because it happens to be last.
    let prefixed = !input.trim_end().ends_with('"') && !terms[last].contains(' ');
    Some(
        terms
            .iter()
            .enumerate()
            .map(|(i, t)| if i == last && prefixed { format!("\"{t}\"*") } else { format!("\"{t}\"") })
            .collect::<Vec<_>>()
            .join(" AND "),
    )
}

/// What search looks at for a topic. A document's own body is empty — what
/// it says lives in `docs-text/<id>.txt`, written by extraction or OCR.
fn searchable_body(text_dir: &Path, t: &Topic) -> String {
    if t.kind != "document" {
        return t.body.clone();
    }
    fs::read_to_string(text_dir.join(format!("{}.txt", t.id))).unwrap_or_default()
}

/// `docs-text/`, beside `topics/` in the vault.
fn text_dir(topics_dir: &Path) -> PathBuf {
    match topics_dir.parent() {
        Some(dir) => dir.join("docs-text"),
        None => PathBuf::from("docs-text"),
    }
}

fn stat(path: &Path) -> Option<(i64, i64)> {
    let m = fs::metadata(path).ok()?;
    let mtime = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos() as i64;
    Some((mtime, m.len() as i64))
}

impl Index {
    pub fn open(db_path: &Path, topics_dir: &Path) -> Result<Index, String> {
        if let Some(dir) = db_path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
        if version != SCHEMA_VERSION {
            // Disposable cache: on schema change just rebuild.
            conn.execute_batch("DROP TABLE IF EXISTS topics; DROP TABLE IF EXISTS fts; DROP TABLE IF EXISTS refs;")
                .map_err(|e| e.to_string())?;
            conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
            conn.pragma_update(None, "user_version", SCHEMA_VERSION).map_err(|e| e.to_string())?;
        }
        conn.pragma_update(None, "journal_mode", "WAL").map_err(|e| e.to_string())?;
        Ok(Index { conn, text_dir: text_dir(topics_dir), topics_dir: topics_dir.to_path_buf() })
    }

    #[cfg(test)]
    pub fn open_in_memory(topics_dir: &Path) -> Index {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        Index { conn, text_dir: text_dir(topics_dir), topics_dir: topics_dir.to_path_buf() }
    }

    /// Bring the index in line with every file in `topics/`. Returns ids that changed.
    pub fn reconcile_all(&mut self) -> Result<Vec<String>, String> {
        let mut seen = HashSet::new();
        let mut changed = Vec::new();
        for entry in fs::read_dir(&self.topics_dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if !is_topic_file(&path) {
                continue;
            }
            seen.insert(path.file_name().unwrap().to_string_lossy().into_owned());
            changed.extend(self.reconcile_file(&path)?);
        }
        // Rows whose file disappeared.
        let mut stmt = self.conn.prepare("SELECT id, file FROM topics").map_err(|e| e.to_string())?;
        let gone: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .filter(|(_, f)| !seen.contains(f))
            .collect();
        drop(stmt);
        for (id, _) in gone {
            self.remove(&id)?;
            changed.push(id);
        }
        Ok(changed)
    }

    /// Re-index one file (created, modified or deleted). Returns changed ids.
    /// A file whose content hash matches the index (e.g. our own write) is a no-op.
    pub fn reconcile_file(&mut self, path: &Path) -> Result<Vec<String>, String> {
        self.reconcile_path(path, false)
    }

    /// Re-index a file this app just wrote, reading it even if its mtime and
    /// size are unchanged. Two writes inside one filesystem timestamp tick
    /// can produce the same mtime, and rewriting a header field (a `pos`, a
    /// one-character title edit) often leaves the size identical — the cheap
    /// check would then skip the file and leave the index stale.
    pub fn reconcile_written(&mut self, path: &Path) -> Result<Vec<String>, String> {
        self.reconcile_path(path, true)
    }

    fn reconcile_path(&mut self, path: &Path, force: bool) -> Result<Vec<String>, String> {
        let file = path.file_name().ok_or("no file name")?.to_string_lossy().into_owned();
        let row: Option<(String, i64, i64, String)> = self
            .conn
            .query_row("SELECT id, mtime, size, hash FROM topics WHERE file = ?", [&file], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((mtime, size)) = stat(path) else {
            // Deleted.
            return match row {
                Some((id, ..)) => self.remove(&id).map(|_| vec![id]),
                None => Ok(vec![]),
            };
        };
        if let Some((_, m, s, _)) = &row {
            if !force && *m == mtime && *s == size {
                return Ok(vec![]);
            }
        }
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let h = hash(&bytes);
        if let Some((id, _, _, old_hash)) = &row {
            if *old_hash == h {
                self.conn
                    .execute("UPDATE topics SET mtime = ?, size = ? WHERE id = ?", params![mtime, size, id])
                    .map_err(|e| e.to_string())?;
                return Ok(vec![]);
            }
        }
        let topic = match Topic::parse(&String::from_utf8_lossy(&bytes)) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("wireframe: skipping {file}: {e}");
                return Ok(vec![]);
            }
        };
        let mut changed = vec![topic.id.clone()];
        if let Some((old_id, ..)) = row.filter(|(old, ..)| *old != topic.id) {
            self.remove(&old_id)?;
            changed.push(old_id);
        }
        self.upsert(&topic, &file, mtime, size, &h)?;
        Ok(changed)
    }

    fn upsert(&mut self, t: &Topic, file: &str, mtime: i64, size: i64, h: &str) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        // Another file claiming the same id (shouldn't happen) — last one wins.
        tx.execute("DELETE FROM topics WHERE file = ? OR id = ?", params![file, t.id])
            .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO topics(id, parent, pos, title, kind, file, mtime, size, hash)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![t.id, t.parent, t.pos, t.title, t.kind, file, mtime, size, h],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM fts WHERE id = ?", [&t.id]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM refs WHERE from_id = ?", [&t.id]).map_err(|e| e.to_string())?;
        for (ord, (kind, to)) in crate::topic::references(&t.body).into_iter().enumerate() {
            tx.execute(
                "INSERT INTO refs(from_id, ord, kind, to_id) VALUES (?, ?, ?, ?)",
                params![t.id, ord as i64, kind, to],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute(
            "INSERT INTO fts(id, title, body) VALUES (?, ?, ?)",
            params![t.id, t.title, searchable_body(&self.text_dir, t)],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    /// Re-index a document's searchable text after it has been extracted.
    /// The topic file itself hasn't changed, so reconciling wouldn't notice.
    pub fn reindex_text(&mut self, id: &str) -> Result<(), String> {
        let text = fs::read_to_string(self.text_dir.join(format!("{id}.txt"))).unwrap_or_default();
        self.conn
            .execute("UPDATE fts SET body = ? WHERE id = ?", params![text, id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        self.conn.execute("DELETE FROM topics WHERE id = ?", [id]).map_err(|e| e.to_string())?;
        self.conn.execute("DELETE FROM fts WHERE id = ?", [id]).map_err(|e| e.to_string())?;
        self.conn.execute("DELETE FROM refs WHERE from_id = ?", [id]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn outline(&self) -> Result<Vec<OutlineNode>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, parent, pos, title, kind FROM topics ORDER BY parent, pos, id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(OutlineNode { id: r.get(0)?, parent: r.get(1)?, pos: r.get(2)?, title: r.get(3)?, kind: r.get(4)? })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    /// Ids of every topic of these kinds (`document`, `folder`), in order.
    pub fn ids_of_kind(&self, kinds: &[&str]) -> Result<Vec<String>, String> {
        let list = kinds.iter().map(|k| format!("'{k}'")).collect::<Vec<_>>().join(",");
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT id FROM topics WHERE kind IN ({list}) ORDER BY id"))
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    /// Sibling (id, pos) pairs under `parent`, in order.
    pub fn children(&self, parent: Option<&str>) -> Result<Vec<(String, String)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, pos FROM topics WHERE parent IS ? ORDER BY pos, id")
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([parent], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    /// Every reference: (from, kind, to), in body order per topic.
    pub fn all_refs(&self) -> Result<Vec<RefRow>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT from_id, kind, to_id FROM refs ORDER BY from_id, ord")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok(RefRow { from: r.get(0)?, kind: r.get(1)?, to: r.get(2)? }))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    /// `id` and all its descendants (depth first).
    pub fn subtree(&self, id: &str) -> Result<Vec<String>, String> {
        let mut out = vec![id.to_string()];
        let mut i = 0;
        while i < out.len() {
            if out.len() > 100_000 {
                break; // cycle guard
            }
            let kids = self.children(Some(&out[i].clone()))?;
            for (k, _) in kids {
                if !out.contains(&k) {
                    out.push(k);
                }
            }
            i += 1;
        }
        Ok(out)
    }

    /// Full-text search, best match first. Returns at most `limit` hits, each
    /// with an excerpt around the match.
    pub fn search(&self, query: &str, scope: Scope, limit: usize) -> Result<Vec<Hit>, String> {
        let Some(match_expr) = fts_query(query) else { return Ok(vec![]) };

        // The scope narrows the rows, not the match, so a wide vault doesn't
        // pay for ranking topics it will throw away.
        let mut args: Vec<String> = vec![match_expr];
        let filter = match scope {
            Scope::All => String::new(),
            Scope::Topics => " AND t.kind NOT IN ('document', 'folder')".into(),
            Scope::Documents => " AND t.kind = 'document'".into(),
            Scope::Under(id) => {
                let ids = self.subtree(id)?;
                let holes = vec!["?"; ids.len()].join(",");
                args.extend(ids);
                format!(" AND t.id IN ({holes})")
            }
        };

        // Title matches outrank body matches: bm25 takes one weight per
        // column, the UNINDEXED id included. The highlight markers and the
        // limit are ours, not the user's, so they go straight into the SQL.
        let sql = format!(
            "SELECT f.id, t.title, t.kind, snippet(fts, 2, '{HL_OPEN}', '{HL_CLOSE}', '…', 14)
             FROM fts f JOIN topics t ON t.id = f.id
             WHERE fts MATCH ?1{filter}
             ORDER BY bm25(fts, 1.0, 10.0, 1.0)
             LIMIT {limit}"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                Ok(Hit { id: r.get(0)?, title: r.get(1)?, kind: r.get(2)?, excerpt: r.get(3)? })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    pub fn parent_of(&self, id: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row("SELECT parent FROM topics WHERE id = ?", [id], |r| r.get::<_, Option<String>>(0))
            .optional()
            .map(Option::flatten)
            .map_err(|e| e.to_string())
    }

    pub fn file_of(&self, id: &str) -> Result<Option<PathBuf>, String> {
        self.conn
            .query_row("SELECT file FROM topics WHERE id = ?", [id], |r| r.get::<_, String>(0))
            .optional()
            .map(|f| f.map(|f| self.topics_dir.join(f)))
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wireframe-idx-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn write(dir: &Path, t: &Topic) {
        fs::write(dir.join(format!("{}.md", t.id)), t.serialize()).unwrap();
    }

    fn topic(id: &str, parent: Option<&str>, pos: &str, title: &str) -> Topic {
        Topic {
            id: id.into(),
            parent: parent.map(Into::into),
            pos: pos.into(),
            title: title.into(),
            kind: "topic".into(),
            ..Default::default()
        }
    }

    #[test]
    fn reconcile_add_change_delete() {
        let dir = tmpdir("rc");
        let mut idx = Index::open_in_memory(&dir);
        write(&dir, &topic("a", None, "V", "Alpha"));
        write(&dir, &topic("b", Some("a"), "V", "Beta"));
        fs::write(dir.join("a.sync-conflict-20261125-1.md"), "junk").unwrap();
        fs::write(dir.join(".a.md.tmp~"), "junk").unwrap();
        let mut changed = idx.reconcile_all().unwrap();
        changed.sort();
        assert_eq!(changed, ["a", "b"]);
        assert_eq!(idx.outline().unwrap().len(), 2);
        assert!(idx.reconcile_all().unwrap().is_empty(), "no-op second pass");

        // Same content rewritten (our own save) → not a change.
        write(&dir, &topic("a", None, "V", "Alpha"));
        assert!(idx.reconcile_file(&dir.join("a.md")).unwrap().is_empty());

        write(&dir, &topic("a", None, "V", "Alpha renamed"));
        assert_eq!(idx.reconcile_file(&dir.join("a.md")).unwrap(), ["a"]);
        assert_eq!(idx.outline().unwrap().iter().find(|n| n.id == "a").unwrap().title, "Alpha renamed");

        fs::remove_file(dir.join("b.md")).unwrap();
        assert_eq!(idx.reconcile_all().unwrap(), ["b"]);
        assert_eq!(idx.children(None).unwrap(), [("a".to_string(), "V".to_string())]);
        let _ = fs::remove_dir_all(&dir); // best effort: Windows keeps open files
    }

    /// Our own writes must always re-read: a same-size change (here a `pos`)
    /// inside one filesystem timestamp tick looks unchanged to mtime+size,
    /// and skipping it would leave the index — and so the outline — stale.
    #[test]
    fn our_own_write_is_reread_even_if_mtime_and_size_match() {
        let dir = tmpdir("rewrite");
        let mut idx = Index::open_in_memory(&dir);
        write(&dir, &topic("a", None, "V", "Alpha"));
        idx.reconcile_all().unwrap();

        // Rewrite with a different pos of the same length, forcing the stored
        // mtime and size to look untouched.
        let moved = topic("a", None, "W", "Alpha");
        write(&dir, &moved);
        let (mtime, size) = stat(&dir.join("a.md")).unwrap();
        idx.conn
            .execute("UPDATE topics SET mtime = ?, size = ? WHERE id = 'a'", params![mtime, size])
            .unwrap();

        assert!(idx.reconcile_file(&dir.join("a.md")).unwrap().is_empty(), "cheap path skips it");
        assert_eq!(idx.children(None).unwrap(), [("a".to_string(), "V".to_string())], "index is stale");

        assert_eq!(idx.reconcile_written(&dir.join("a.md")).unwrap(), ["a"]);
        assert_eq!(idx.children(None).unwrap(), [("a".to_string(), "W".to_string())]);
        let _ = fs::remove_dir_all(&dir); // best effort: Windows keeps open files
    }

    #[test]
    fn indexes_references() {
        let dir = tmpdir("refs");
        let mut idx = Index::open_in_memory(&dir);
        let mut a = topic("a", None, "V", "A");
        a.body = "x\n@ref(b)\n@doc(d_1)\n".into();
        write(&dir, &a);
        write(&dir, &topic("b", None, "W", "B"));
        idx.reconcile_all().unwrap();
        let r = |f: &str, k: &str, t: &str| RefRow { from: f.into(), kind: k.into(), to: t.into() };
        assert_eq!(idx.all_refs().unwrap(), [r("a", "ref", "b"), r("a", "doc", "d_1")]);
        a.body = "no refs".into();
        write(&dir, &a);
        idx.reconcile_all().unwrap();
        assert!(idx.all_refs().unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir); // best effort: Windows keeps open files
    }

    /// A vault-shaped temp dir: `topics/` with `docs-text/` beside it.
    fn vault(tag: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("wireframe-idxv-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let topics = root.join("topics");
        fs::create_dir_all(&topics).unwrap();
        fs::create_dir_all(root.join("docs-text")).unwrap();
        (root, topics)
    }

    fn found(idx: &Index, q: &str, scope: Scope) -> Vec<String> {
        idx.search(q, scope, 50).unwrap().into_iter().map(|h| h.id).collect()
    }

    #[test]
    fn search_finds_titles_and_bodies_and_ranks_titles_first() {
        let (root, dir) = vault("find");
        let mut idx = Index::open_in_memory(&dir);
        let mut body_hit = topic("body", None, "a", "Unrelated title");
        body_hit.body = "The Brookstreet Group filed twice.".into();
        write(&dir, &body_hit);
        write(&dir, &topic("title", None, "b", "Brookstreet Group LLC"));
        write(&dir, &topic("miss", None, "c", "Nothing to see"));
        idx.reconcile_all().unwrap();

        assert_eq!(found(&idx, "brookstreet", Scope::All), ["title", "body"], "title match ranks first");
        assert_eq!(found(&idx, "filed", Scope::All), ["body"]);
        assert!(found(&idx, "absent", Scope::All).is_empty());

        // The excerpt marks the match, and search is case- and stem-insensitive.
        let hit = &idx.search("filing", Scope::All, 50).unwrap()[0];
        assert_eq!(hit.id, "body");
        assert!(hit.excerpt.contains(&format!("{HL_OPEN}filed{HL_CLOSE}")), "excerpt: {:?}", hit.excerpt);
        let _ = fs::remove_dir_all(&root); // best effort: Windows keeps open files
    }

    #[test]
    fn search_reads_document_text_and_scopes_by_kind() {
        let (root, dir) = vault("docs");
        let mut idx = Index::open_in_memory(&dir);
        let mut doc = topic("d_1", Some("documents"), "a", "exhibit.pdf");
        doc.kind = "document".into();
        write(&dir, &doc);
        let mut note = topic("t_1", None, "a", "A note");
        note.body = "mentions subpoena once".into();
        write(&dir, &note);
        // The document's words live in docs-text/, not in its (empty) body.
        fs::write(root.join("docs-text/d_1.txt"), "A subpoena for the Brookstreet ledger.").unwrap();
        idx.reconcile_all().unwrap();

        assert_eq!(found(&idx, "ledger", Scope::All), ["d_1"], "document text is searchable");
        assert_eq!(found(&idx, "subpoena", Scope::Topics), ["t_1"], "documents excluded");
        assert_eq!(found(&idx, "subpoena", Scope::Documents), ["d_1"], "topics excluded");

        // Text extracted after the topic was indexed still becomes searchable.
        fs::write(root.join("docs-text/d_1.txt"), "A subpoena for the Brookstreet payroll.").unwrap();
        idx.reindex_text("d_1").unwrap();
        assert_eq!(found(&idx, "payroll", Scope::All), ["d_1"]);
        assert!(found(&idx, "ledger", Scope::All).is_empty(), "the old text is gone");
        let _ = fs::remove_dir_all(&root); // best effort: Windows keeps open files
    }

    #[test]
    fn search_under_a_topic_covers_its_whole_subtree() {
        let (root, dir) = vault("under");
        let mut idx = Index::open_in_memory(&dir);
        for (id, parent) in [("root", None), ("child", Some("root")), ("grandchild", Some("child")), ("other", None)] {
            let mut t = topic(id, parent, "a", id);
            t.body = "shared word".into();
            write(&dir, &t);
        }
        idx.reconcile_all().unwrap();

        let mut under = found(&idx, "shared", Scope::Under("root"));
        under.sort();
        assert_eq!(under, ["child", "grandchild", "root"], "the whole subtree, and nothing outside it");
        assert_eq!(found(&idx, "shared", Scope::All).len(), 4);
        let _ = fs::remove_dir_all(&root); // best effort: Windows keeps open files
    }

    #[test]
    fn a_half_typed_query_is_never_a_syntax_error() {
        let (root, dir) = vault("qsafe");
        let mut idx = Index::open_in_memory(&dir);
        let mut t = topic("t", None, "a", "Quarterly report");
        t.body = "AND OR NOT NEAR a* b^c d:e".into();
        write(&dir, &t);
        idx.reconcile_all().unwrap();

        // Every one of these would be an FTS5 syntax error unquoted.
        for q in ["AND", "quarterly AND", "a*", "b^c", "d:e", "\"unclosed", "NEAR(", "*", ":", "^"] {
            idx.search(q, Scope::All, 50).unwrap_or_else(|e| panic!("{q:?} failed: {e}"));
        }
        // Typing towards a word narrows as you go, and a phrase stays a phrase.
        assert_eq!(found(&idx, "quar", Scope::All), ["t"], "prefix match while typing");
        assert_eq!(found(&idx, "\"quarterly report\"", Scope::All), ["t"]);
        assert!(found(&idx, "\"report quarterly\"", Scope::All).is_empty(), "a phrase keeps its order");
        assert!(idx.search("", Scope::All, 50).unwrap().is_empty());
        assert!(idx.search("   ", Scope::All, 50).unwrap().is_empty());
        let _ = fs::remove_dir_all(&root); // best effort: Windows keeps open files
    }

    #[test]
    fn children_ordered() {
        let dir = tmpdir("ord");
        let mut idx = Index::open_in_memory(&dir);
        write(&dir, &topic("x", Some("p"), "b", "X"));
        write(&dir, &topic("y", Some("p"), "a", "Y"));
        write(&dir, &topic("z", Some("p"), "a", "Z")); // tie → by id
        idx.reconcile_all().unwrap();
        let ids: Vec<_> = idx.children(Some("p")).unwrap().into_iter().map(|(i, _)| i).collect();
        assert_eq!(ids, ["y", "z", "x"]);
        let _ = fs::remove_dir_all(&dir); // best effort: Windows keeps open files
    }
}
