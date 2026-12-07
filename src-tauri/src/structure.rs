//! Structural edits made from the block editor: splitting a topic when the
//! user types a heading, and merging a topic into the block above.
//!
//! Each operation is ordered so that a crash part-way through can duplicate
//! text but never lose it.

use crate::fracindex::key_between;
use crate::topic::{self, Topic};
use crate::vault::{place, read, with_open, write_topic, AppState, Open};
use std::fs;
use tauri::State;

/// Move `ids` (in order) under `parent`, right after sibling `after`
/// (None = first). Each moved file is rewritten; nothing else is.
fn move_many(o: &Open, ids: &[String], parent: Option<&str>, after: Option<&str>) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut siblings = o.index.lock().map_err(|e| e.to_string())?.children(parent)?;
    siblings.retain(|(id, _)| !ids.contains(id));
    let i = match after {
        Some(a) => siblings.iter().position(|(id, _)| id == a).map_or(siblings.len(), |i| i + 1),
        None => 0,
    };
    let mut prev = i.checked_sub(1).map(|j| siblings[j].1.clone());
    let next = siblings.get(i).map(|(_, p)| p.clone());
    for id in ids {
        let mut t = read(o, id)?;
        t.parent = parent.map(Into::into);
        t.pos = key_between(prev.as_deref(), next.as_deref());
        t.modified = Some(topic::now());
        write_topic(o, &t)?;
        prev = Some(t.pos);
    }
    Ok(())
}

fn split_in(
    o: &Open,
    id: &str,
    title: &str,
    body: &str,
    new_title: &str,
    new_body: &str,
    parent: Option<String>,
    after: Option<String>,
) -> Result<Topic, String> {
    let mut t = read(o, id)?;
    let now = topic::now();
    let n = Topic {
        id: topic::new_id(),
        pos: place(o, parent.as_deref(), after.as_deref(), None)?,
        parent,
        title: topic::clean_title(new_title),
        kind: "topic".into(),
        created: Some(now.clone()),
        modified: Some(now.clone()),
        body: new_body.to_string(),
        ..Default::default()
    };
    // New topic first: if we crash before trimming the original, text is
    // duplicated rather than lost.
    write_topic(o, &n)?;
    t.title = topic::clean_title(title);
    t.body = body.to_string();
    t.modified = Some(now);
    write_topic(o, &t)?;
    Ok(n)
}

/// Split topic `id`: it keeps `title`/`body`; a new topic gets
/// `new_title`/`new_body` and is placed under `parent` after `after`.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn split_topic(
    state: State<AppState>,
    id: String,
    title: String,
    body: String,
    new_title: String,
    new_body: String,
    parent: Option<String>,
    after: Option<String>,
) -> Result<Topic, String> {
    with_open(&state, |o| split_in(o, &id, &title, &body, &new_title, &new_body, parent, after))
}

/// One topic in a pasted Markdown outline. `level` is 1-based and relative:
/// 1 = a direct sub-topic of the topic being pasted into.
#[derive(serde::Deserialize)]
pub struct NewSubtopic {
    pub level: usize,
    pub title: String,
    pub body: String,
}

/// Create a run of sub-topics under `parent`, nesting them by `level` so a
/// pasted Markdown outline keeps its shape. Level-1 items follow `after`
/// (None = first child); a deeper item goes under the nearest preceding item
/// one level up. A level that skips a step is clamped, so `#` → `###` can't
/// leave a hole in the tree.
///
/// Files are created one at a time, in order: a crash part-way leaves the
/// topics made so far and loses nothing already written.
fn create_subtopics_in(
    o: &Open,
    parent: Option<String>,
    after: Option<String>,
    items: &[NewSubtopic],
) -> Result<Vec<Topic>, String> {
    // ancestors[k] = id of the most recent item at level k+1.
    let mut ancestors: Vec<String> = Vec::new();
    // last_sibling[k] = id of the previous item at level k+1, if any.
    let mut last_sibling: Vec<Option<String>> = Vec::new();
    let mut created = Vec::new();

    for item in items {
        let level = item.level.max(1).min(ancestors.len() + 1);
        ancestors.truncate(level - 1);
        last_sibling.truncate(level);
        while last_sibling.len() < level {
            last_sibling.push(None);
        }

        let item_parent = if level == 1 { parent.clone() } else { Some(ancestors[level - 2].clone()) };
        let item_after = match &last_sibling[level - 1] {
            Some(prev) => Some(prev.clone()),
            None if level == 1 => after.clone(),
            None => None,
        };

        let now = topic::now();
        let t = Topic {
            id: topic::new_id(),
            pos: place(o, item_parent.as_deref(), item_after.as_deref(), None)?,
            parent: item_parent,
            title: topic::clean_title(&item.title),
            kind: "topic".into(),
            created: Some(now.clone()),
            modified: Some(now),
            body: item.body.clone(),
            ..Default::default()
        };
        write_topic(o, &t)?;
        ancestors.push(t.id.clone());
        last_sibling[level - 1] = Some(t.id.clone());
        created.push(t);
    }
    Ok(created)
}

#[tauri::command]
pub fn create_subtopics(
    state: State<AppState>,
    parent: Option<String>,
    after: Option<String>,
    items: Vec<NewSubtopic>,
) -> Result<Vec<Topic>, String> {
    with_open(&state, |o| create_subtopics_in(o, parent.clone(), after.clone(), &items))
}

fn merge_in(
    o: &Open,
    id: &str,
    into: &str,
    into_title: &str,
    into_body: &str,
    children_parent: Option<String>,
    children_after: Option<String>,
) -> Result<(), String> {
    if id == into {
        return Err("Can't merge a topic into itself".into());
    }
    let gone = read(o, id)?;
    if gone.kind == "system" {
        return Err("This topic can't be merged".into());
    }
    // 1. Combined text (duplicates the merged text until step 3).
    let mut target = read(o, into)?;
    target.title = topic::clean_title(into_title);
    target.body = into_body.to_string();
    target.modified = Some(topic::now());
    write_topic(o, &target)?;
    // 2. Re-home the merged topic's sub-topics.
    let kids: Vec<String> =
        o.index.lock().map_err(|e| e.to_string())?.children(Some(id))?.into_iter().map(|(k, _)| k).collect();
    let cp = children_parent.filter(|p| p != id);
    move_many(o, &kids, cp.as_deref(), children_after.as_deref())?;
    // 3. Keep a copy, then remove the merged topic.
    crate::history::snapshot(o, &gone)?;
    let path = o.index.lock().map_err(|e| e.to_string())?.file_of(id)?.ok_or("Topic not found")?;
    fs::remove_file(&path).map_err(|e| e.to_string())?;
    o.index.lock().map_err(|e| e.to_string())?.reconcile_file(&path)?;
    Ok(())
}

/// Merge topic `id` into `into` (whose new title/body the editor supplies).
/// `id`'s sub-topics move under `children_parent`, after `children_after`.
#[tauri::command]
pub fn merge_topic(
    state: State<AppState>,
    id: String,
    into: String,
    into_title: String,
    into_body: String,
    children_parent: Option<String>,
    children_after: Option<String>,
) -> Result<(), String> {
    with_open(&state, |o| merge_in(o, &id, &into, &into_title, &into_body, children_parent, children_after))
}

fn delete_in(o: &Open, id: &str) -> Result<Vec<String>, String> {
    let kind = read(o, id)?.kind;
    if kind == "system" {
        return Err("This topic can't be deleted".into());
    }
    // Documents mirror `docs/`: the next scan would bring them straight back.
    if kind == "document" || kind == "folder" {
        return Err("Delete the file from docs/ instead".into());
    }
    let ids = o.index.lock().map_err(|e| e.to_string())?.subtree(id)?;
    // Deepest first, so a crash part-way never leaves orphaned sub-topics.
    for t_id in ids.iter().rev() {
        let t = read(o, t_id)?;
        crate::history::snapshot(o, &t)?;
        let path = o.index.lock().map_err(|e| e.to_string())?.file_of(t_id)?.ok_or("Topic not found")?;
        fs::remove_file(&path).map_err(|e| e.to_string())?;
        o.index.lock().map_err(|e| e.to_string())?.reconcile_file(&path)?;
    }
    Ok(ids)
}

/// Delete a topic and all its sub-topics (each kept in `history/`).
/// References to them elsewhere are left in place and show as deleted.
#[tauri::command]
pub fn delete_topic(state: State<AppState>, id: String) -> Result<Vec<String>, String> {
    with_open(&state, |o| delete_in(o, &id))
}

/// All references between topics, for the outline and backlink warnings.
#[tauri::command]
pub fn references(state: State<AppState>) -> Result<Vec<crate::index::RefRow>, String> {
    with_open(&state, |o| o.index.lock().map_err(|e| e.to_string())?.all_refs())
}

/// Full-text search over topics and document text.
///
/// `scope` is one of `all`, `topics`, `documents`, or `under`, which needs
/// `under` to be the id to search beneath.
#[tauri::command]
pub fn search(
    state: State<AppState>,
    query: String,
    scope: String,
    under: Option<String>,
) -> Result<Vec<crate::index::Hit>, String> {
    let scope = match (scope.as_str(), &under) {
        ("topics", _) => crate::index::Scope::Topics,
        ("documents", _) => crate::index::Scope::Documents,
        ("under", Some(id)) => crate::index::Scope::Under(id),
        // "Under current topic" with nothing open is just everything.
        _ => crate::index::Scope::All,
    };
    with_open(&state, |o| o.index.lock().map_err(|e| e.to_string())?.search(&query, scope, 50))
}

#[tauri::command]
pub fn read_topics(state: State<AppState>, ids: Vec<String>) -> Result<Vec<Topic>, String> {
    // Topics that vanished (deleted elsewhere) are skipped rather than failing the batch.
    with_open(&state, |o| Ok(ids.iter().filter_map(|id| read(o, id).ok()).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kids(o: &Open, p: Option<&str>) -> Vec<String> {
        let mut v: Vec<String> =
            o.index.lock().unwrap().children(p).unwrap().into_iter().map(|(i, _)| i).collect();
        v.retain(|i| i != "documents");
        v
    }

    fn mk(o: &Open, id: &str, parent: Option<&str>, after: Option<&str>, body: &str) {
        let t = Topic {
            id: id.into(),
            parent: parent.map(Into::into),
            pos: place(o, parent, after, None).unwrap(),
            title: id.to_uppercase(),
            kind: "topic".into(),
            body: body.into(),
            ..Default::default()
        };
        write_topic(o, &t).unwrap();
    }

    #[test]
    fn pasted_outline_keeps_its_shape() {
        let o = Open::for_test(&std::env::temp_dir().join(format!("wireframe-paste-{}", std::process::id())));
        mk(&o, "root", None, None, "");
        mk(&o, "old", Some("root"), None, ""); // an existing child: the paste goes after it
        let item = |level: usize, title: &str| NewSubtopic {
            level,
            title: title.into(),
            body: format!("body of {title}\n"),
        };
        // A → (A1 → A1x, A2), B. The 1 → 3 jump is clamped to a single step.
        let items = [
            item(1, "A"),
            item(2, "A1"),
            item(4, "A1x"),
            item(2, "A2"),
            item(1, "B"),
        ];
        let made = create_subtopics_in(&o, Some("root".into()), Some("old".into()), &items).unwrap();
        assert_eq!(made.len(), 5);
        let by = |t: &str| made.iter().find(|m| m.title == t).unwrap().id.clone();

        // Top-level items are appended after the existing child, in order.
        assert_eq!(kids(&o, Some("root")), ["old", &by("A"), &by("B")]);
        // A2 follows A1 under A; A1x nests under A1 (clamped from level 4).
        assert_eq!(kids(&o, Some(&by("A"))), [by("A1"), by("A2")]);
        assert_eq!(kids(&o, Some(&by("A1"))), [by("A1x")]);
        assert!(kids(&o, Some(&by("A2"))).is_empty(), "A2 starts empty");
        assert_eq!(read(&o, &by("A1x")).unwrap().body, "body of A1x\n");
        let _ = fs::remove_dir_all(o.dir.parent().unwrap()); // best effort: Windows keeps open files
    }

    #[test]
    fn delete_removes_subtree_keeps_history() {
        let o = Open::for_test(&std::env::temp_dir().join(format!("wireframe-del-{}", std::process::id())));
        mk(&o, "a", None, None, "");
        mk(&o, "a1", Some("a"), None, "");
        mk(&o, "a1x", Some("a1"), None, "");
        mk(&o, "b", None, Some("a"), "@ref(a1)\n");
        let mut gone = delete_in(&o, "a").unwrap();
        gone.sort();
        assert_eq!(gone, ["a", "a1", "a1x"]);
        assert_eq!(kids(&o, None), ["b"]);
        for id in ["a", "a1", "a1x"] {
            assert!(o.dir.join("history").join(id).is_dir(), "{id} snapshot");
        }
        // The reference in b is left alone (it will render as deleted).
        assert_eq!(read(&o, "b").unwrap().body, "@ref(a1)\n");
        assert!(delete_in(&o, "documents").is_err());
        let _ = fs::remove_dir_all(o.dir.parent().unwrap()); // best effort: Windows keeps open files
    }

    #[test]
    fn split_creates_and_trims() {
        let o = Open::for_test(&std::env::temp_dir().join(format!("wireframe-split-{}", std::process::id())));
        mk(&o, "a", None, None, "one\ntwo\n");
        mk(&o, "a1", Some("a"), None, "");
        // Typed "## New" between the two lines → first child of a.
        let n = split_in(&o, "a", "A", "one", "New", "two\n", Some("a".into()), None).unwrap();
        assert_eq!(read(&o, "a").unwrap().body, "one");
        assert_eq!(read(&o, &n.id).unwrap().body, "two\n");
        assert_eq!(kids(&o, Some("a")), [n.id.as_str(), "a1"]);
        let _ = fs::remove_dir_all(o.dir.parent().unwrap()); // best effort: Windows keeps open files
    }

    #[test]
    fn merge_rehomes_children_and_snapshots() {
        let o = Open::for_test(&std::env::temp_dir().join(format!("wireframe-merge-{}", std::process::id())));
        mk(&o, "s", None, None, "S body");
        mk(&o, "s1", Some("s"), None, "");
        mk(&o, "n", None, Some("s"), "N body");
        mk(&o, "n1", Some("n"), None, "");
        mk(&o, "n2", Some("n"), Some("n1"), "");
        // Backspace on n's title: previous block is s1; n's children go to s after s1.
        merge_in(&o, "n", "s1", "S1", "N\n\nN body", Some("s".into()), Some("s1".into())).unwrap();
        assert_eq!(kids(&o, None), ["s"]);
        assert_eq!(kids(&o, Some("s")), ["s1", "n1", "n2"]);
        assert_eq!(read(&o, "s1").unwrap().body, "N\n\nN body");
        assert!(read(&o, "n").is_err());
        let hist = fs::read_dir(o.dir.join("history/n")).unwrap().count();
        assert_eq!(hist, 1, "merged topic kept in history");
        assert!(merge_in(&o, "documents", "s", "", "", None, None).is_err());
        let _ = fs::remove_dir_all(o.dir.parent().unwrap()); // best effort: Windows keeps open files
    }
}
