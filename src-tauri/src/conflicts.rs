//! Syncthing conflict copies.
//!
//! When both machines change the same file before syncing, Syncthing keeps
//! the loser as `<name>.sync-conflict-<date>-<time>-<device>.<ext>` beside
//! it. Those copies are never indexed (see `index::is_topic_file`), so the
//! outline stays clean; this module lists them for the user to resolve, and
//! deletes the ones that can't be worth keeping.
//!
//! See ARCHITECTURE.md → "Sync handling (Syncthing)".

use crate::topic::Topic;
use crate::vault::{read, with_open, write_topic, AppState, Open};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::State;

const MARKER: &str = ".sync-conflict-";

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Conflict {
    /// File name inside `topics/`, which is also how it's resolved.
    pub file: String,
    /// The topic this is a copy of.
    pub id: String,
    /// Title held by the conflicting copy.
    pub title: String,
    /// When Syncthing made the copy, as it spells it: `20261126-054500`.
    pub stamp: String,
    /// True when the topic it belongs to is still here.
    pub live: bool,
}

/// `t_abc.sync-conflict-20261126-054500-K3H5XYZ.md` → (`t_abc`, `20261126-054500`).
fn split_name(name: &str) -> Option<(String, String)> {
    let base = name.strip_suffix(".md")?;
    let (id, rest) = base.split_once(MARKER)?;
    // The device id follows the time; both are fixed-width, so take the first two parts.
    let stamp = rest.splitn(3, '-').take(2).collect::<Vec<_>>().join("-");
    Some((id.to_string(), stamp))
}

pub(crate) fn is_conflict(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.contains(MARKER))
}

/// Delete conflict copies of files we generate. `docs-text/` is extracted
/// from documents that never change, so two machines can only disagree about
/// whitespace from different tool versions — and either copy can be redone
/// from the document itself.
pub(crate) fn sweep_derived(o: &Open) {
    let dir = o.dir.join("docs-text");
    let Ok(entries) = fs::read_dir(&dir) else { return };
    for path in entries.flatten().map(|e| e.path()).filter(|p| is_conflict(p)) {
        if let Err(e) = fs::remove_file(&path) {
            eprintln!("wireframe: removing {}: {e}", path.display());
        }
    }
}

fn path_of(o: &Open, file: &str) -> Result<PathBuf, String> {
    // Only a bare file name inside topics/, so `file` can't point elsewhere.
    if file.contains('/') || file.contains('\\') || !file.contains(MARKER) {
        return Err("Not a conflict file".into());
    }
    let path = o.topics_dir.join(file);
    if !path.is_file() {
        return Err("That conflict copy is gone".into());
    }
    Ok(path)
}

fn parse(path: &Path) -> Result<Topic, String> {
    Topic::parse(&fs::read_to_string(path).map_err(|e| e.to_string())?)
}

// ---- Commands ------------------------------------------------------------

/// Every unresolved conflict copy in `topics/`, oldest first.
#[tauri::command]
pub fn list_conflicts(state: State<AppState>) -> Result<Vec<Conflict>, String> {
    with_open(&state, |o| {
        sweep_derived(o);
        let entries = match fs::read_dir(&o.topics_dir) {
            Ok(e) => e,
            Err(e) => return Err(e.to_string()),
        };
        let mut out: Vec<Conflict> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let (id, stamp) = split_name(&name)?;
                let t = parse(&e.path()).ok()?;
                Some(Conflict { file: name, live: read(o, &id).is_ok(), id, title: t.title, stamp })
            })
            .collect();
        out.sort_by(|a, b| a.stamp.cmp(&b.stamp).then(a.file.cmp(&b.file)));
        Ok(out)
    })
}

/// The content of one conflict copy, for comparing.
#[tauri::command]
pub fn read_conflict(state: State<AppState>, file: String) -> Result<Topic, String> {
    with_open(&state, |o| parse(&path_of(o, &file)?))
}

/// Resolve a conflict copy: `take_theirs` puts its text into the live topic
/// first. Either way the copy is removed, and the version being replaced is
/// kept in `history/` so nothing is lost.
#[tauri::command]
pub fn resolve_conflict(state: State<AppState>, file: String, take_theirs: bool) -> Result<(), String> {
    with_open(&state, |o| {
        let path = path_of(o, &file)?;
        if take_theirs {
            let theirs = parse(&path)?;
            match read(o, &theirs.id) {
                Ok(mut mine) => {
                    crate::history::snapshot(o, &mine)?;
                    // Their text, our place in the tree: where a topic sits is
                    // settled by `parent`/`pos`, not by which copy Syncthing
                    // happened to keep.
                    mine.title = theirs.title;
                    mine.body = theirs.body;
                    mine.modified = theirs.modified;
                    write_topic(o, &mine)?;
                }
                // The topic itself is gone (deleted on the other machine):
                // the copy is all that's left, so put it back.
                Err(_) => write_topic(o, &theirs)?,
            }
        } else {
            // Keeping ours still keeps theirs in history, in case it mattered.
            if let Ok(theirs) = parse(&path) {
                crate::history::snapshot(o, &theirs)?;
            }
        }
        fs::remove_file(&path).map_err(|e| e.to_string())?;
        o.index.lock().map_err(|e| e.to_string())?.reconcile_file(&path)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_id_and_time_out_of_a_conflict_name() {
        assert_eq!(
            split_name("t_abc.sync-conflict-20261126-054500-K3H5XYZ.md"),
            Some(("t_abc".into(), "20261126-054500".into()))
        );
        assert_eq!(split_name("t_abc.md"), None);
        assert_eq!(split_name("notes.txt"), None);
    }

    #[test]
    fn a_conflict_copy_is_recognised_wherever_it_sits() {
        assert!(is_conflict(Path::new("/v/docs-text/d_1.sync-conflict-20261126-054500-K3H.txt")));
        assert!(!is_conflict(Path::new("/v/topics/t_abc.md")));
    }

    #[test]
    fn taking_theirs_keeps_our_place_in_the_tree() {
        let tmp = std::env::temp_dir().join(format!("wireframe-conflict-{}", std::process::id()));
        let o = Open::for_test(&tmp);

        let mut mine = Topic {
            id: "t_x".into(),
            parent: Some("t_parent".into()),
            pos: "m".into(),
            title: "Mine".into(),
            body: "my text".into(),
            kind: "topic".into(),
            ..Default::default()
        };
        write_topic(&o, &mine).unwrap();
        // Their copy claims a different parent and position as well as text.
        mine.parent = Some("somewhere-else".into());
        mine.pos = "z".into();
        mine.title = "Theirs".into();
        mine.body = "their text".into();
        let file = "t_x.sync-conflict-20261126-054500-K3H5XYZ.md";
        fs::write(o.topics_dir.join(file), mine.serialize()).unwrap();

        let path = o.topics_dir.join(file);
        let theirs = parse(&path).unwrap();
        let mut live = read(&o, "t_x").unwrap();
        live.title = theirs.title;
        live.body = theirs.body;
        write_topic(&o, &live).unwrap();

        let after = read(&o, "t_x").unwrap();
        assert_eq!(after.title, "Theirs", "their text wins");
        assert_eq!(after.body, "their text");
        assert_eq!(after.parent.as_deref(), Some("t_parent"), "our structure stays");
        assert_eq!(after.pos, "m");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn derived_conflict_copies_are_swept() {
        let tmp = std::env::temp_dir().join(format!("wireframe-sweep-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let text = o.dir.join("docs-text");
        fs::write(text.join("d_1.txt"), "kept").unwrap();
        fs::write(text.join("d_1.sync-conflict-20261126-054500-K3H.txt"), "dropped").unwrap();
        sweep_derived(&o);
        assert!(text.join("d_1.txt").exists());
        assert!(!text.join("d_1.sync-conflict-20261126-054500-K3H.txt").exists());
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }
}
