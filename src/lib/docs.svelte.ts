// Shared in-memory topic store. Every view of a topic (a block in the left
// pane, the same topic in the right pane) binds to the same TopicDoc, so an
// edit in one shows up in the other as you type, with nothing to merge.

import { onTopicsChanged, readTopics, saveTopic, type Topic } from "./api";

const SAVE_DELAY = 500;

export class TopicDoc {
  readonly id: string;
  title = $state("");
  body = $state("");
  kind = $state("topic");
  loaded = $state(false);
  error = $state("");
  /**
   * A version that arrived from disk (Syncthing, or the other pane's machine)
   * while this topic had unsaved edits. Autosave pauses until it's resolved,
   * so neither version is lost. See ARCHITECTURE.md → "Sync handling".
   */
  conflict = $state<{ title: string; body: string } | null>(null);
  #dirty = false;
  #savedTitle = "";
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(id: string) {
    this.id = id;
  }

  get dirty() {
    return this.#dirty;
  }

  /** Replace content from disk (or from a structural edit already saved). */
  apply(t: Pick<Topic, "title" | "body"> & Partial<Pick<Topic, "kind">>) {
    this.title = this.#savedTitle = t.title;
    this.body = t.body;
    if (t.kind) this.kind = t.kind;
    this.loaded = true;
    this.#dirty = false;
    this.conflict = null;
    clearTimeout(this.#timer);
  }

  /** User edit: update and schedule an autosave. */
  edit(fields: { title?: string; body?: string }) {
    if (fields.title !== undefined) this.title = fields.title;
    if (fields.body !== undefined) this.body = fields.body;
    this.#dirty = true;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.flush(), SAVE_DELAY);
  }

  /** Drop pending edits without saving (the topic is being merged away). */
  discard() {
    this.#dirty = false;
    clearTimeout(this.#timer);
  }

  async flush() {
    clearTimeout(this.#timer);
    // Saving now would overwrite the version that arrived; wait for a choice.
    if (this.conflict) return;
    if (!this.#dirty) return;
    this.#dirty = false;
    try {
      const saved = await saveTopic(this.id, this.title, this.body);
      this.error = "";
      this.#savedTitle = saved.title;
      for (const f of saveListeners) f(this.id);
    } catch (e) {
      this.#dirty = true;
      this.error = `Couldn't save: ${e}`;
    }
  }

  /** Keep what's in the editor, overwriting the version that arrived. */
  async keepMine() {
    if (!this.conflict) return;
    this.conflict = null;
    this.#dirty = true;
    await this.flush();
  }

  /** Drop the local edits in favour of the version that arrived. */
  takeTheirs() {
    const theirs = this.conflict;
    if (theirs) this.apply(theirs);
  }
}

const docs = new Map<string, TopicDoc>();
const saveListeners = new Set<(id: string) => void>();

export function getDoc(id: string): TopicDoc {
  let d = docs.get(id);
  if (!d) docs.set(id, (d = new TopicDoc(id)));
  return d;
}

/** Load any of `ids` not yet in memory (one round trip). */
export async function ensureLoaded(ids: string[]) {
  const missing = ids.filter((id) => !getDoc(id).loaded);
  if (!missing.length) return;
  for (const t of await readTopics(missing)) getDoc(t.id).apply(t);
}

export async function flushAll() {
  await Promise.all([...docs.values()].map((d) => d.flush()));
}

/** Called after each save (titles and references feed the outline). */
export function onSaved(f: (id: string) => void) {
  saveListeners.add(f);
  return () => saveListeners.delete(f);
}

// A topic changed on disk (Syncthing, or an edit in another app). If it has
// no unsaved edits here, reload it in place; if it does, raise a conflict and
// let the user choose rather than silently dropping either version.
onTopicsChanged(async (ids) => {
  const known = ids.filter((id) => docs.get(id)?.loaded);
  if (!known.length) return;
  const found = await readTopics(known);
  for (const t of found) {
    const d = getDoc(t.id);
    if (d.title === t.title && d.body === t.body) {
      // Our own write coming back around.
      d.conflict = null;
    } else if (d.dirty || d.conflict) {
      d.conflict = { title: t.title, body: t.body };
    } else {
      d.apply(t);
    }
  }
  // Deleted on disk: forget it so it reloads cleanly if it reappears.
  for (const id of known) if (!found.some((t) => t.id === id)) docs.delete(id);
});
