//! Vault = the user-chosen folder. All Wireframe data lives in `<folder>/wireframe/`.

use crate::fracindex::key_between;
use crate::index::{self, Index, OutlineNode};
use crate::topic::{self, Topic};
use notify::{RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// Sub-folders of `wireframe/` that are synced via Syncthing.
const SUBDIRS: &[&str] = &["topics", "docs", "docs-text", "images", "history", "export"];

/// The fixed system topic that holds all documents. Content is deterministic
/// (no timestamps) so two machines creating it before syncing produce
/// byte-identical files and Syncthing sees no conflict.
const DOCUMENTS_TOPIC: &str = "---\nid: documents\npos: zz\ntitle: Documents\nkind: system\n---\n";

#[derive(Serialize, Clone)]
pub struct VaultInfo {
    /// The folder the user picked.
    pub root: String,
    /// `<root>/wireframe`
    pub dir: String,
    /// Display name (the picked folder's name).
    pub name: String,
}

/// The open vault: its index plus the watcher keeping that index current.
pub(crate) struct Open {
    pub(crate) dir: PathBuf,
    pub(crate) topics_dir: PathBuf,
    pub(crate) index: Arc<Mutex<Index>>,
    /// Watchers for `topics/` and `docs/`; dropping them stops the threads.
    _watchers: Vec<notify::RecommendedWatcher>,
}

impl Open {
    /// An `Open` over a fresh vault in `tmp`, without a live watcher. For tests.
    #[cfg(test)]
    pub(crate) fn for_test(tmp: &Path) -> Open {
        let _ = fs::remove_dir_all(tmp);
        fs::create_dir_all(tmp).unwrap();
        let dir = ensure_layout(tmp).unwrap();
        let topics_dir = dir.join("topics");
        let mut idx = Index::open(&tmp.join("index.db"), &topics_dir).unwrap();
        idx.reconcile_all().unwrap();
        Open {
            dir,
            topics_dir,
            index: Arc::new(Mutex::new(idx)),
            _watchers: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct AppState(Mutex<Option<Open>>);

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    last_vault: Option<String>,
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("settings.json"))
}

fn load_settings(app: &AppHandle) -> Settings {
    let read = |p: PathBuf| fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok());
    let Ok(path) = settings_path(app) else { return Settings::default() };
    if let Some(s) = read(path.clone()) {
        return s;
    }
    // First run after the rename: the settings (which folder was open) are
    // still under the old app id. Read them from there.
    path.parent()
        .and_then(Path::parent)
        .map(|base| base.join("com.treemap.app").join("settings.json"))
        .and_then(read)
        .unwrap_or_default()
}

fn save_settings(app: &AppHandle, s: &Settings) -> Result<(), String> {
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    write_atomic(&settings_path(app)?, json.as_bytes())
}

/// Write to a temp file in the same directory, fsync, then rename into place,
/// so Syncthing (or a crash) never observes a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().ok_or("path has no parent")?;
    let name = path.file_name().ok_or("path has no file name")?.to_string_lossy();
    let tmp = dir.join(format!(".{name}.tmp~"));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    rename_replacing(&tmp, path)
}

/// `fs::rename` over an existing file, retried for a moment on Windows.
/// There, replacing a file fails while another program has it open, and
/// antivirus scanners, the search indexer and Syncthing all open files
/// briefly right after they change. Elsewhere one try is the answer.
fn rename_replacing(from: &Path, to: &Path) -> Result<(), String> {
    // Access denied, sharing violation, lock violation.
    const BUSY: [i32; 3] = [5, 32, 33];
    let mut wait = std::time::Duration::from_millis(10);
    let mut waited = std::time::Duration::ZERO;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e)
                if cfg!(windows)
                    && e.raw_os_error().is_some_and(|c| BUSY.contains(&c))
                    && waited < std::time::Duration::from_secs(2) =>
            {
                std::thread::sleep(wait);
                waited += wait;
                wait = (wait * 2).min(std::time::Duration::from_millis(200));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// The data folder inside a chosen folder.
const DATA_DIR: &str = "wireframe";
/// What the data folder was called before the app was renamed Wireframe.
/// A vault that has one keeps using it: renaming a folder that Syncthing
/// shares between two machines, possibly while the other one has the app
/// open, isn't something to do behind the user's back.
const LEGACY_DATA_DIR: &str = "treemap";

/// `<root>/wireframe`, or an existing `<root>/treemap` from before the rename.
pub(crate) fn data_dir(root: &Path) -> PathBuf {
    let dir = root.join(DATA_DIR);
    let legacy = root.join(LEGACY_DATA_DIR);
    if !dir.exists() && legacy.join("topics").is_dir() {
        return legacy;
    }
    dir
}

/// Create (if needed) the data folder's layout inside `root`. Idempotent.
fn ensure_layout(root: &Path) -> Result<PathBuf, String> {
    if !root.is_dir() {
        return Err(format!("Folder not found: {}", root.display()));
    }
    let dir = data_dir(root);
    for sub in SUBDIRS {
        fs::create_dir_all(dir.join(sub)).map_err(|e| format!("Couldn't create {sub}/: {e}"))?;
    }
    let docs_topic = dir.join("topics").join("documents.md");
    if !docs_topic.exists() {
        write_atomic(&docs_topic, DOCUMENTS_TOPIC.as_bytes())?;
    }
    Ok(dir)
}

fn info(root: &Path, dir: &Path) -> VaultInfo {
    VaultInfo {
        root: root.to_string_lossy().into_owned(),
        dir: dir.to_string_lossy().into_owned(),
        name: root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.to_string_lossy().into_owned()),
    }
}

/// Payload of the `topics-changed` event.
#[derive(Serialize, Clone)]
struct TopicsChanged {
    ids: Vec<String>,
}

/// Watch `topics/`; batch events for 150 ms, re-index the touched files, and
/// tell the frontend which topics changed. Our own writes re-index to the same
/// hash and so produce no event.
fn start_watcher(
    dir: PathBuf,
    index: Arc<Mutex<Index>>,
    on_change: impl Fn(Vec<String>) + Send + 'static,
) -> Result<notify::RecommendedWatcher, String> {
    let (tx, rx) = mpsc::channel::<PathBuf>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            for p in ev.paths {
                let _ = tx.send(p);
            }
        }
    })
    .map_err(|e| e.to_string())?;
    watcher.watch(&dir, RecursiveMode::NonRecursive).map_err(|e| e.to_string())?;

    std::thread::spawn(move || {
        // Ends when the watcher (and so `tx`) is dropped.
        while let Ok(first) = rx.recv() {
            let mut paths = BTreeSet::from([first]);
            while let Ok(p) = rx.recv_timeout(Duration::from_millis(150)) {
                paths.insert(p);
            }
            let mut ids = Vec::new();
            if let Ok(mut idx) = index.lock() {
                for p in paths.iter().filter(|p| index::is_topic_file(p)) {
                    match idx.reconcile_file(p) {
                        Ok(changed) => ids.extend(changed),
                        Err(e) => eprintln!("wireframe: reindex {}: {e}", p.display()),
                    }
                }
            }
            if !ids.is_empty() {
                ids.sort();
                ids.dedup();
                on_change(ids);
            }
        }
    });
    Ok(watcher)
}

/// Watch `docs/` for files the user adds, moves or deletes. Each burst of
/// events (a folder copy arrives as many) settles first, then triggers one
/// rescan, and the text of anything new is extracted afterwards.
///
/// The scan runs through `AppState` rather than a captured `Open`, so it
/// never holds the vault lock while an external tool is running.
fn start_docs_watcher(dir: PathBuf, app: AppHandle) -> Result<notify::RecommendedWatcher, String> {
    let (tx, rx) = mpsc::channel::<()>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if res.is_ok() {
            let _ = tx.send(());
        }
    })
    .map_err(|e| e.to_string())?;
    watcher.watch(&dir, RecursiveMode::Recursive).map_err(|e| e.to_string())?;

    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            while rx.recv_timeout(Duration::from_millis(400)).is_ok() {}
            let needs = {
                let state = app.state::<AppState>();
                match with_open(&state, crate::docs::scan) {
                    Ok(n) => n,
                    Err(e) => {
                        eprintln!("wireframe: scan docs: {e}");
                        continue;
                    }
                }
            };
            let _ = app.emit("docs-changed", ());
            for id in needs {
                let job = {
                    let state = app.state::<AppState>();
                    with_open(&state, |o| crate::docs::plan(o, &id, false))
                };
                match job {
                    Ok(Some(job)) => match crate::docs::run_job(&job, false) {
                        Ok(true) => {
                            crate::docs::index_text(&app.state::<AppState>(), &id);
                            let _ = app.emit("docs-changed", ());
                        }
                        Ok(false) => {}
                        Err(e) => eprintln!("wireframe: extract {id}: {e}"),
                    },
                    Ok(None) => {}
                    Err(e) => eprintln!("wireframe: extract {id}: {e}"),
                }
            }
        }
    });
    Ok(watcher)
}

fn index_path(app: &AppHandle, dir: &Path) -> Result<PathBuf, String> {
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let key = &index::hash(dir.to_string_lossy().as_bytes())[..16];
    Ok(base.join("index").join(format!("{key}.db")))
}

fn open_at(app: &AppHandle, state: &AppState, root: &Path) -> Result<VaultInfo, String> {
    let dir = ensure_layout(root)?;
    let topics_dir = dir.join("topics");
    let mut idx = Index::open(&index_path(app, &dir)?, &topics_dir)?;
    idx.reconcile_all()?;
    let index = Arc::new(Mutex::new(idx));
    let app2 = app.clone();
    let topics_watcher = start_watcher(topics_dir.clone(), index.clone(), move |ids| {
        let _ = app2.emit("topics-changed", TopicsChanged { ids });
    })?;
    let docs_watcher = start_docs_watcher(dir.join("docs"), app.clone())?;
    *state.0.lock().map_err(|e| e.to_string())? = Some(Open {
        dir: dir.clone(),
        topics_dir,
        index,
        _watchers: vec![topics_watcher, docs_watcher],
    });

    // Conflict copies of files we generate are never worth keeping.
    if let Some(o) = state.0.lock().map_err(|e| e.to_string())?.as_ref() {
        crate::conflicts::sweep_derived(o);
    }

    // Pick up anything added to docs/ while the app wasn't running. The scan
    // is quick; extracting the text of what it finds is left to the frontend,
    // which asks for it once the outline is up.
    if let Some(o) = state.0.lock().map_err(|e| e.to_string())?.as_ref() {
        if let Err(e) = crate::docs::scan(o) {
            eprintln!("wireframe: scan docs: {e}");
        }
    }
    Ok(info(root, &dir))
}

/// Open (creating if needed) the vault at `path` and remember it.
#[tauri::command]
pub fn open_vault(app: AppHandle, state: State<AppState>, path: String) -> Result<VaultInfo, String> {
    let v = open_at(&app, &state, Path::new(&path))?;
    save_settings(&app, &Settings { last_vault: Some(path) })?;
    Ok(v)
}

/// Re-open the last vault, if it still exists.
#[tauri::command]
pub fn last_vault(app: AppHandle, state: State<AppState>) -> Option<VaultInfo> {
    let path = load_settings(&app).last_vault?;
    open_at(&app, &state, Path::new(&path)).map_err(|e| eprintln!("wireframe: {e}")).ok()
}

pub(crate) fn with_open<T>(state: &State<AppState>, f: impl FnOnce(&Open) -> Result<T, String>) -> Result<T, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    f(guard.as_ref().ok_or("No folder open")?)
}

/// Write a topic file atomically and update the index immediately (so the
/// watcher sees an unchanged hash and stays quiet).
pub(crate) fn write_topic(o: &Open, t: &Topic) -> Result<(), String> {
    let path = o.index.lock().map_err(|e| e.to_string())?.file_of(&t.id)?;
    let path = path.unwrap_or_else(|| o.topics_dir.join(format!("{}.md", t.id)));
    write_atomic(&path, t.serialize().as_bytes())?;
    o.index.lock().map_err(|e| e.to_string())?.reconcile_written(&path)?;
    Ok(())
}

pub(crate) fn read(o: &Open, id: &str) -> Result<Topic, String> {
    let path = o.index.lock().map_err(|e| e.to_string())?.file_of(id)?.ok_or("Topic not found")?;
    Topic::parse(&fs::read_to_string(&path).map_err(|e| e.to_string())?)
}

#[tauri::command]
pub fn outline(state: State<AppState>) -> Result<Vec<OutlineNode>, String> {
    with_open(&state, |o| o.index.lock().map_err(|e| e.to_string())?.outline())
}

#[tauri::command]
pub fn read_topic(state: State<AppState>, id: String) -> Result<Topic, String> {
    with_open(&state, |o| read(o, &id))
}

/// Order key for a topic placed under `parent` right after sibling `after`
/// (None = first). `moving` is excluded from the siblings considered.
pub(crate) fn place(o: &Open, parent: Option<&str>, after: Option<&str>, moving: Option<&str>) -> Result<String, String> {
    let mut siblings = o.index.lock().map_err(|e| e.to_string())?.children(parent)?;
    siblings.retain(|(id, _)| Some(id.as_str()) != moving);
    let i = match after {
        Some(a) => siblings.iter().position(|(id, _)| id == a).map_or(siblings.len(), |i| i + 1),
        None => 0,
    };
    let prev = i.checked_sub(1).map(|j| siblings[j].1.as_str());
    let next = siblings.get(i).map(|(_, p)| p.as_str());
    Ok(key_between(prev, next))
}

/// Move `id` under `parent` (None = top level), right after sibling `after`
/// (None = first). Only that topic's file changes.
fn move_in(o: &Open, id: &str, parent: Option<String>, after: Option<String>) -> Result<Topic, String> {
    let mut t = read(o, id)?;
    if t.kind == "system" {
        return Err("This topic can't be moved".into());
    }
    // Documents mirror `docs/`: the next scan would put them back anyway.
    if t.kind == "document" || t.kind == "folder" {
        return Err("Move the file in docs/ instead".into());
    }
    // Refuse to move a topic inside itself or its own descendants.
    {
        let idx = o.index.lock().map_err(|e| e.to_string())?;
        let mut cur = parent.clone();
        let mut steps = 0;
        while let Some(p) = cur {
            if p == id {
                return Err("Can't move a topic inside itself".into());
            }
            steps += 1;
            if steps > 10_000 {
                break;
            }
            cur = idx.parent_of(&p)?;
        }
    }
    t.pos = place(o, parent.as_deref(), after.as_deref(), Some(id))?;
    t.parent = parent;
    t.modified = Some(topic::now());
    write_topic(o, &t)?;
    Ok(t)
}

#[tauri::command]
pub fn move_topic(
    state: State<AppState>,
    id: String,
    parent: Option<String>,
    after: Option<String>,
) -> Result<Topic, String> {
    with_open(&state, |o| move_in(o, &id, parent, after))
}

/// Create a topic under `parent` (None = top level), placed right after
/// sibling `after` (None = first).
#[tauri::command]
pub fn create_topic(
    state: State<AppState>,
    parent: Option<String>,
    after: Option<String>,
    title: String,
) -> Result<Topic, String> {
    with_open(&state, |o| {
        let pos = place(o, parent.as_deref(), after.as_deref(), None)?;
        let now = topic::now();
        let t = Topic {
            id: topic::new_id(),
            parent,
            pos,
            title: topic::clean_title(&title),
            kind: "topic".into(),
            created: Some(now.clone()),
            modified: Some(now),
            ..Default::default()
        };
        write_topic(o, &t)?;
        Ok(t)
    })
}

/// Save a topic's title and body. Header fields not owned by the editor
/// (parent, pos, extras) are re-read from disk so they're never clobbered.
#[tauri::command]
pub fn save_topic(state: State<AppState>, id: String, title: String, body: String) -> Result<Topic, String> {
    with_open(&state, |o| {
        let mut t = read(o, &id)?;
        let title = topic::clean_title(&title);
        if t.title == title && t.body == body {
            return Ok(t);
        }
        t.title = title;
        t.body = body;
        t.modified = Some(topic::now());
        write_topic(o, &t)?;
        // A snapshot of what was just saved, at most one per 10 minutes.
        if let Err(e) = crate::history::snapshot_if_due(o, &t) {
            eprintln!("wireframe: snapshot {}: {e}", t.id);
        }
        Ok(t)
    })
}

/// Re-read every topic file, for when watcher events were missed — the
/// window was out of focus, the machine was asleep, or the vault lives on a
/// filesystem that doesn't report changes reliably. Returns what changed.
#[tauri::command]
pub fn rescan(app: AppHandle, state: State<AppState>) -> Result<Vec<String>, String> {
    let ids = with_open(&state, |o| o.index.lock().map_err(|e| e.to_string())?.reconcile_all())?;
    if !ids.is_empty() {
        let _ = app.emit("topics-changed", TopicsChanged { ids: ids.clone() });
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_vaults_use_wireframe_and_old_ones_keep_treemap() {
        let tmp = std::env::temp_dir().join(format!("wireframe-datadir-{}", std::process::id()));
        let fresh = tmp.join("fresh");
        let old = tmp.join("old");
        fs::create_dir_all(&fresh).unwrap();
        fs::create_dir_all(old.join("treemap/topics")).unwrap();

        assert_eq!(ensure_layout(&fresh).unwrap(), fresh.join("wireframe"));
        assert!(!fresh.join("treemap").exists());

        // An existing vault from before the rename is opened where it is.
        assert_eq!(ensure_layout(&old).unwrap(), old.join("treemap"));
        assert!(!old.join("wireframe").exists(), "nothing new created beside it");
        assert!(old.join("treemap/docs").is_dir());

        // A stray empty `treemap/` (no topics) doesn't count.
        let stray = tmp.join("stray");
        fs::create_dir_all(stray.join("treemap")).unwrap();
        assert_eq!(data_dir(&stray), stray.join("wireframe"));
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn creates_layout_idempotently() {
        let tmp = std::env::temp_dir().join(format!("wireframe-test-{}", std::process::id()));
        fs::create_dir_all(&tmp).unwrap();
        let dir = ensure_layout(&tmp).unwrap();
        for sub in SUBDIRS {
            assert!(dir.join(sub).is_dir(), "{sub} missing");
        }
        let docs = dir.join("topics/documents.md");
        assert_eq!(fs::read_to_string(&docs).unwrap(), DOCUMENTS_TOPIC);
        // The fixed topic parses and serializes back to the same bytes.
        assert_eq!(Topic::parse(DOCUMENTS_TOPIC).unwrap().serialize(), DOCUMENTS_TOPIC);
        // Second run doesn't fail or rewrite.
        fs::write(&docs, "edited").unwrap();
        ensure_layout(&tmp).unwrap();
        assert_eq!(fs::read_to_string(&docs).unwrap(), "edited");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn watcher_reports_external_changes_only() {
        let tmp = std::env::temp_dir().join(format!("wireframe-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let dir = ensure_layout(&tmp).unwrap().join("topics");
        let mut idx = Index::open(&tmp.join("index.db"), &dir).unwrap();
        idx.reconcile_all().unwrap();
        let index = Arc::new(Mutex::new(idx));
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let _w = start_watcher(dir.clone(), index.clone(), move |ids| {
            tx.lock().unwrap().send(ids).unwrap();
        })
        .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let wait = || rx.recv_timeout(Duration::from_secs(3));

        // External create (e.g. arriving via Syncthing) → reported.
        let t = Topic { id: "t_ext".into(), pos: "V".into(), title: "From laptop".into(), kind: "topic".into(), ..Default::default() };
        write_atomic(&dir.join("t_ext.md"), t.serialize().as_bytes()).unwrap();
        assert_eq!(wait().unwrap(), ["t_ext"]);

        // Our own write: index updated first, so the watcher stays quiet.
        let open = Open { dir: tmp.join("wireframe"), topics_dir: dir.clone(), index: index.clone(), _watchers: Vec::new() };
        let mine = Topic { title: "Edited here".into(), ..t.clone() };
        write_topic(&open, &mine).unwrap();
        assert!(wait().is_err(), "own write should not be reported");

        // External delete → reported.
        fs::remove_file(dir.join("t_ext.md")).unwrap();
        assert_eq!(wait().unwrap(), ["t_ext"]);
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn move_reorders_and_reparents() {
        let tmp = std::env::temp_dir().join(format!("wireframe-move-{}", std::process::id()));
        let o = Open::for_test(&tmp);
        let mk = |id: &str, parent: Option<&str>, after: Option<&str>| {
            let pos = place(&o, parent, after, None).unwrap();
            let t = Topic { id: id.into(), parent: parent.map(Into::into), pos, kind: "topic".into(), ..Default::default() };
            write_topic(&o, &t).unwrap();
        };
        mk("a", None, None);
        mk("b", None, Some("a"));
        mk("c", None, Some("b"));
        mk("a1", Some("a"), None);
        let kids = |p: Option<&str>| -> Vec<String> {
            o.index.lock().unwrap().children(p).unwrap().into_iter().map(|(i, _)| i).filter(|i| i != "documents").collect()
        };
        assert_eq!(kids(None), ["a", "b", "c"]);

        move_in(&o, "c", None, None).unwrap(); // to the front
        assert_eq!(kids(None), ["c", "a", "b"]);
        move_in(&o, "c", None, Some("a".into())).unwrap(); // between a and b
        assert_eq!(kids(None), ["a", "c", "b"]);
        move_in(&o, "b", Some("a".into()), Some("a1".into())).unwrap(); // into a, after a1
        assert_eq!(kids(None), ["a", "c"]);
        assert_eq!(kids(Some("a")), ["a1", "b"]);

        assert!(move_in(&o, "a", Some("b".into()), None).is_err(), "into own descendant");
        assert!(move_in(&o, "a", Some("a".into()), None).is_err(), "into itself");
        assert!(move_in(&o, "documents", Some("a".into()), None).is_err(), "system topic");
        let _ = fs::remove_dir_all(&tmp); // best effort: Windows keeps open files
    }

    #[test]
    fn missing_folder_errors() {
        assert!(ensure_layout(Path::new("/definitely/not/here")).is_err());
    }
}
