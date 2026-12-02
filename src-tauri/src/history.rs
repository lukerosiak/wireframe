//! Revision history: snapshots of a topic under `history/<id>/<stamp>.md`.
//!
//! Each snapshot is a whole topic file, named for the moment it was taken.
//! Unique names mean two machines never write the same path, so Syncthing has
//! nothing to resolve. See ARCHITECTURE.md → "Saving".
//!
//! **Sync safety.** Pruning measures age from the *newest snapshot of that
//! topic*, not from the clock, so both machines keep the same set of files
//! from the same input and don't take turns deleting and re-adding each
//! other's. The snapshot that is current is never pruned.

use crate::topic::{self, Topic};
use crate::vault::{read, with_open, write_atomic, write_topic, AppState, Open};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use tauri::State;

/// Leave at least this long between snapshots of one topic.
const SNAPSHOT_EVERY: i64 = 10 * 60;
/// Below this age, every snapshot is kept.
const KEEP_ALL: i64 = 60 * 60;
/// Up to this age, one snapshot an hour; beyond it, one a day.
const KEEP_HOURLY: i64 = 7 * 24 * 60 * 60;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Revision {
    /// RFC 3339, as in a topic header: `2026-11-26T05:50:01Z`.
    pub stamp: String,
    pub title: String,
    /// Body length in bytes, to show how much a revision changed.
    pub size: usize,
}

fn dir_of(o: &Open, id: &str) -> PathBuf {
    o.dir.join("history").join(id)
}

/// `2026-11-26T05:50:01Z` → `2026-11-26T05-50-01Z.md`, a valid name on every
/// filesystem and still sorted by time.
fn file_name(stamp: &str) -> String {
    format!("{}.md", stamp.replace(':', "-"))
}

/// The stamp a history file name refers to, in header form.
fn stamp_of(name: &str) -> Option<String> {
    let base = name.strip_suffix(".md")?;
    let (date, time) = base.split_once('T')?;
    let time = time.strip_suffix('Z')?.replace('-', ":");
    let stamp = format!("{date}T{time}Z");
    topic::stamp_secs(&stamp).map(|_| stamp)
}

/// Every snapshot of `id`, oldest first.
fn stamps(o: &Open, id: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir_of(o, id)) else { return Vec::new() };
    let mut out: Vec<String> = entries
        .flatten()
        .filter_map(|e| stamp_of(&e.file_name().to_string_lossy()))
        .collect();
    out.sort();
    out
}

/// Keep a copy of a topic as it is now. Used before anything destructive
/// (merge, delete, restore) as well as by [`snapshot_if_due`].
pub(crate) fn snapshot(o: &Open, t: &Topic) -> Result<(), String> {
    let dir = dir_of(o, &t.id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(file_name(&topic::now())), t.serialize().as_bytes())?;
    prune(o, &t.id);
    Ok(())
}

/// Snapshot after a save, unless the last one is recent. Editing produces a
/// save every few hundred milliseconds, so most saves add nothing.
pub(crate) fn snapshot_if_due(o: &Open, t: &Topic) -> Result<(), String> {
    let newest = stamps(o, &t.id).pop().and_then(|s| topic::stamp_secs(&s));
    let now = topic::stamp_secs(&topic::now()).unwrap_or(0);
    match newest {
        Some(last) if now - last < SNAPSHOT_EVERY => Ok(()),
        _ => snapshot(o, t),
    }
}

/// Which stamps to keep: all of the last hour, then one an hour for a week,
/// then one a day. Ages are measured from the newest stamp, so the answer
/// depends only on the file names — see the module comment.
fn keepers(stamps: &[String]) -> Vec<String> {
    let secs: Vec<i64> = stamps.iter().filter_map(|s| topic::stamp_secs(s)).collect();
    let Some(&newest) = secs.iter().max() else { return Vec::new() };
    let mut keep: Vec<String> = Vec::new();
    let mut last_bucket: Option<(u8, i64)> = None;
    // Newest first, so the one kept for each bucket is the latest in it.
    for (stamp, &at) in stamps.iter().zip(&secs).rev() {
        let age = newest - at;
        let bucket = if age < KEEP_ALL {
            (0, at)
        } else if age < KEEP_HOURLY {
            (1, at.div_euclid(3600))
        } else {
            (2, at.div_euclid(86_400))
        };
        if last_bucket != Some(bucket) {
            keep.push(stamp.clone());
            last_bucket = Some(bucket);
        }
    }
    keep.reverse();
    keep
}

/// Thin out old snapshots. Failures are reported but never fail a save: the
/// history is a convenience, and a stale extra file costs nothing.
fn prune(o: &Open, id: &str) {
    let all = stamps(o, id);
    let keep = keepers(&all);
    for stamp in all.iter().filter(|s| !keep.contains(s)) {
        if let Err(e) = fs::remove_file(dir_of(o, id).join(file_name(stamp))) {
            eprintln!("wireframe: pruning {id} {stamp}: {e}");
        }
    }
}

fn revision(o: &Open, id: &str, stamp: &str) -> Result<Topic, String> {
    let path = dir_of(o, id).join(file_name(stamp));
    let text = fs::read_to_string(&path).map_err(|_| "That revision is gone".to_string())?;
    Topic::parse(&text)
}

// ---- Commands ------------------------------------------------------------

/// Every kept revision of `id`, newest first.
#[tauri::command]
pub fn history_list(state: State<AppState>, id: String) -> Result<Vec<Revision>, String> {
    with_open(&state, |o| {
        let mut out: Vec<Revision> = stamps(o, &id)
            .iter()
            .filter_map(|stamp| {
                let t = revision(o, &id, stamp).ok()?;
                Some(Revision { stamp: stamp.clone(), title: t.title, size: t.body.len() })
            })
            .collect();
        out.reverse();
        Ok(out)
    })
}

/// The full text of one revision, for the preview.
#[tauri::command]
pub fn history_read(state: State<AppState>, id: String, stamp: String) -> Result<Topic, String> {
    with_open(&state, |o| revision(o, &id, &stamp))
}

/// Put a revision's title and body back. The current version is snapshotted
/// first, so restoring is itself undoable from the same list.
#[tauri::command]
pub fn history_restore(state: State<AppState>, id: String, stamp: String) -> Result<Topic, String> {
    with_open(&state, |o| {
        let old = revision(o, &id, &stamp)?;
        let mut t = read(o, &id)?;
        if t.title == old.title && t.body == old.body {
            return Ok(t);
        }
        snapshot(o, &t)?;
        t.title = old.title;
        t.body = old.body;
        t.modified = Some(topic::now());
        write_topic(o, &t)?;
        Ok(t)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(stamp: &str) -> String {
        stamp.to_string()
    }

    #[test]
    fn recent_snapshots_are_all_kept() {
        let all = vec![
            at("2026-11-26T05:00:00Z"),
            at("2026-11-26T05:20:00Z"),
            at("2026-11-26T05:40:00Z"),
            at("2026-11-26T05:50:00Z"),
        ];
        assert_eq!(keepers(&all), all, "all within the hour");
    }

    #[test]
    fn older_snapshots_thin_out_to_hourly_then_daily() {
        let all = vec![
            // Three weeks back: one a day survives.
            at("2026-11-05T01:00:00Z"),
            at("2026-11-05T11:00:00Z"),
            at("2026-11-05T23:00:00Z"),
            // Two days back: one an hour survives.
            at("2026-11-24T09:10:00Z"),
            at("2026-11-24T09:40:00Z"),
            at("2026-11-24T10:05:00Z"),
            // The last hour: kept whole.
            at("2026-11-26T05:30:00Z"),
            at("2026-11-26T05:59:00Z"),
            at("2026-11-26T06:00:00Z"),
        ];
        assert_eq!(
            keepers(&all),
            vec![
                at("2026-11-05T23:00:00Z"),
                at("2026-11-24T09:40:00Z"),
                at("2026-11-24T10:05:00Z"),
                at("2026-11-26T05:30:00Z"),
                at("2026-11-26T05:59:00Z"),
                at("2026-11-26T06:00:00Z"),
            ]
        );
    }

    #[test]
    fn pruning_is_the_same_on_both_machines() {
        // Same files in, same files out — no clock involved.
        let all: Vec<String> = (0..40)
            .map(|i| format!("2026-11-{:02}T0{}:15:00Z", 1 + i / 4, i % 4 + 1))
            .collect();
        assert_eq!(keepers(&all), keepers(&all));
        assert!(keepers(&all).len() < all.len(), "something was thinned");
        assert_eq!(keepers(&all).last(), all.last(), "the newest is never pruned");
    }

    #[test]
    fn a_single_snapshot_survives() {
        let all = vec![at("2020-01-01T00:00:00Z")];
        assert_eq!(keepers(&all), all);
        assert!(keepers(&[]).is_empty());
    }

    #[test]
    fn file_names_round_trip() {
        let stamp = "2026-11-26T05:50:01Z";
        assert_eq!(file_name(stamp), "2026-11-26T05-50-01Z.md");
        assert_eq!(stamp_of(&file_name(stamp)).as_deref(), Some(stamp));
        assert_eq!(stamp_of("notes.md"), None);
        assert_eq!(stamp_of("2026-13-45T99-99-99Z.md"), None, "not a real time");
    }
}
