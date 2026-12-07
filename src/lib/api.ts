import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface VaultInfo {
  /** Folder the user picked. */
  root: string;
  /** `<root>/wireframe` */
  dir: string;
  /** Display name. */
  name: string;
}

export interface OutlineNode {
  id: string;
  parent: string | null;
  pos: string;
  title: string;
  kind: "topic" | "system" | "document" | "folder" | string;
}

export interface Topic extends OutlineNode {
  created: string | null;
  modified: string | null;
  extra: [string, string][];
  body: string;
}

export const lastVault = () => invoke<VaultInfo | null>("last_vault");
export const openVault = (path: string) => invoke<VaultInfo>("open_vault", { path });

export const outline = () => invoke<OutlineNode[]>("outline");
export const readTopic = (id: string) => invoke<Topic>("read_topic", { id });
export const createTopic = (parent: string | null, after: string | null, title = "") =>
  invoke<Topic>("create_topic", { parent, after, title });

export const readTopics = (ids: string[]) => invoke<Topic[]>("read_topics", { ids });

export const splitTopic = (a: {
  id: string;
  title: string;
  body: string;
  newTitle: string;
  newBody: string;
  parent: string | null;
  after: string | null;
}) => invoke<Topic>("split_topic", a);

export const mergeTopic = (a: {
  id: string;
  into: string;
  intoTitle: string;
  intoBody: string;
  childrenParent: string | null;
  childrenAfter: string | null;
}) => invoke<void>("merge_topic", a);

export interface RefRow {
  from: string;
  kind: "ref" | "doc";
  to: string;
}
export interface NewSubtopic {
  /** 1 = a direct sub-topic of the topic pasted into. */
  level: number;
  title: string;
  body: string;
}
/** Create a run of nested sub-topics in one pass (pasting a Markdown outline). */
export const createSubtopics = (parent: string | null, after: string | null, items: NewSubtopic[]) =>
  invoke<Topic[]>("create_subtopics", { parent, after, items });

export const references = () => invoke<RefRow[]>("references");

// ---- Export ----
export type RefMode = "inline" | "list" | "omit";
export interface ExportFormat {
  key: string;
  label: string;
  extension: string;
  /** False when the tool it needs isn't installed. */
  available: boolean;
  /** What to install, when it isn't. */
  needs: string;
}
export const exportFormats = () => invoke<ExportFormat[]>("export_formats");
export const exportTopic = (id: string, format: string, refs: RefMode, dest: string) =>
  invoke<string>("export_topic", { id, format, refs, dest });
export const revealExport = (path: string) => invoke<void>("reveal_export", { path });

/** Ask where to write an export. Null if the user cancelled. */
export async function pickSaveFile(name: string, extension: string): Promise<string | null> {
  const picked = await save({
    defaultPath: name,
    filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
  });
  return typeof picked === "string" ? picked : null;
}

// ---- Sync conflicts ----
export interface Conflict {
  /** File name in `topics/`; also how it's resolved. */
  file: string;
  id: string;
  title: string;
  /** When Syncthing made the copy: `20261126-054500`. */
  stamp: string;
  /** Whether the topic it copies is still in the vault. */
  live: boolean;
}
export const listConflicts = () => invoke<Conflict[]>("list_conflicts");
export const readConflict = (file: string) => invoke<Topic>("read_conflict", { file });
export const resolveConflict = (file: string, takeTheirs: boolean) =>
  invoke<void>("resolve_conflict", { file, takeTheirs });
/** Re-read every topic file, for changes the watcher may have missed. */
export const rescan = () => invoke<string[]>("rescan");

// ---- Revision history ----
export interface Revision {
  /** RFC 3339, as in a topic header. */
  stamp: string;
  title: string;
  /** Body length in bytes. */
  size: number;
}
export const historyList = (id: string) => invoke<Revision[]>("history_list", { id });
export const historyRead = (id: string, stamp: string) => invoke<Topic>("history_read", { id, stamp });
/** Put a revision back, snapshotting the current version first. */
export const historyRestore = (id: string, stamp: string) => invoke<Topic>("history_restore", { id, stamp });

// ---- Search ----
export type SearchScope = "all" | "topics" | "documents" | "under";
export interface Hit {
  id: string;
  title: string;
  kind: string;
  /** Matches wrapped in the markers below; see `excerptParts` in search.ts. */
  excerpt: string;
}
/** `under` is only read for the "under" scope: the topic to search beneath. */
export const search = (query: string, scope: SearchScope, under: string | null = null) =>
  invoke<Hit[]>("search", { query, scope, under });
export const deleteTopic = (id: string) => invoke<string[]>("delete_topic", { id });

export const moveTopic = (id: string, parent: string | null, after: string | null) =>
  invoke<Topic>("move_topic", { id, parent, after });

// Saves run one at a time, in order, so an older save can never land after a newer one.
let saveQueue: Promise<unknown> = Promise.resolve();
export function saveTopic(id: string, title: string, body: string): Promise<Topic> {
  const p = saveQueue.then(() => invoke<Topic>("save_topic", { id, title, body }));
  saveQueue = p.catch(() => {});
  return p;
}

/** Topics changed on disk by something other than this app (e.g. Syncthing). */
export const onTopicsChanged = (cb: (ids: string[]) => void) =>
  listen<{ ids: string[] }>("topics-changed", (e) => cb(e.payload.ids));

/** Show a folder picker; resolves to null if cancelled. */
export async function pickFolder(): Promise<string | null> {
  const picked = await open({ directory: true, multiple: false, title: "Choose a folder for Wireframe" });
  return typeof picked === "string" ? picked : null;
}

// ---- Documents (files dropped into wireframe/docs/) ----
/** Rescan `docs/`; resolves to the ids of documents still needing text. */
export const scanDocs = () => invoke<string[]>("scan_docs");
export const extractDocs = (ids: string[]) => invoke<string[]>("extract_docs", { ids });
export const ocrDocument = (id: string) => invoke<boolean>("ocr_document", { id });
export const documentText = (id: string) => invoke<string | null>("document_text", { id });
export const openDocument = (id: string) => invoke<void>("open_document", { id });
export const revealDocument = (id: string) => invoke<void>("reveal_document", { id });
/** Rename a document's file (same folder; its extension is kept). Its id and references survive. */
export const renameDocument = (id: string, name: string) => invoke<void>("rename_document", { id, name });

/** Documents or folders changed on disk (added, renamed, extracted). */
export const onDocsChanged = (cb: () => void) => listen("docs-changed", () => cb());

export const saveImage = (bytes: number[], ext: string, title: string) =>
  invoke<string>("save_image", { bytes, ext, title });
export const saveImageFromPath = (path: string, title: string) =>
  invoke<string>("save_image_from_path", { path, title });
export const readImage = (relPath: string) => invoke<string>("read_image", { relPath });
export const openImage = (relPath: string) => invoke<void>("open_image", { relPath });
export const revealImage = (relPath: string) => invoke<void>("reveal_image", { relPath });

export const isMac = navigator.userAgent.includes("Mac");
export const isWindows = navigator.userAgent.includes("Windows");
/** What the system's file manager is called, for "Reveal in …". */
export const fileManager = isMac ? "Finder" : isWindows ? "Explorer" : "Files";

/** Small per-vault localStorage helper; never throws. */
export function local<T>(vault: VaultInfo, key: string, fallback: T) {
  const k = `wireframe:${vault.dir}:${key}`;
  return {
    get(): T {
      try {
        const v = localStorage.getItem(k);
        return v === null ? fallback : (JSON.parse(v) as T);
      } catch {
        return fallback;
      }
    },
    set(v: T) {
      try {
        localStorage.setItem(k, JSON.stringify(v));
      } catch {
        /* storage unavailable — not critical */
      }
    },
  };
}
