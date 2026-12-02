<script lang="ts">
  // Find in pane (⌘/Ctrl-F): searches every block on the page, titles and
  // bodies, in the order they're shown. Enter / Shift-Enter step through the
  // matches; Escape closes and leaves the cursor on the current one.
  //
  // Collapsed blocks hide their body and sub-topics, so what's inside them
  // isn't searched. Text that the live preview hides (a link's URL, a
  // reference line drawn as a card) can match without being visible.
  import { onMount, tick } from "svelte";
  import { EditorSelection, type StateEffect } from "@codemirror/state";
  import { EditorView } from "@codemirror/view";
  import { findAll, step, type Match } from "$lib/find";
  import { setFindMarks } from "$lib/editor/findMarks";

  let {
    scope,
    rootId,
    initial = "",
    onclose,
  }: {
    /** The pane's scrolling page, holding its blocks. */
    scope: HTMLElement | undefined;
    /** Re-run the search when the pane shows a different topic. */
    rootId: string;
    initial?: string;
    onclose: () => void;
  } = $props();

  type Hit =
    | { kind: "title"; input: HTMLInputElement; from: number; to: number }
    | { kind: "body"; view: EditorView; from: number; to: number; i: number };

  let input: HTMLInputElement;
  let query = $state("");
  let hits = $state.raw<Hit[]>([]);
  let current = $state(-1);
  /** Editors given marks, so closing can clear exactly those. */
  let marked = new Set<EditorView>();

  export function refocus(text?: string) {
    if (text) query = text;
    input?.focus();
    input?.select();
  }

  onMount(() => {
    query = initial;
    refocus();
    return () => clear();
  });

  function blocks(): HTMLElement[] {
    return scope ? [...scope.querySelectorAll<HTMLElement>("section.block[data-id]")] : [];
  }

  function collect(): Hit[] {
    const out: Hit[] = [];
    for (const block of blocks()) {
      const title = block.querySelector<HTMLInputElement>(".heading input");
      if (title) for (const m of findAll(title.value, query)) out.push({ kind: "title", input: title, ...m });
      const cm = block.querySelector<HTMLElement>(".cm-editor");
      const view = cm ? EditorView.findFromDOM(cm) : null;
      if (view)
        findAll(view.state.doc.toString(), query).forEach((m, i) => out.push({ kind: "body", view, ...m, i }));
    }
    return out;
  }

  /** Paint every editor's matches and the current one; scroll to it. */
  function paint(scroll: boolean) {
    const per = new Map<EditorView, Match[]>();
    for (const h of hits) if (h.kind === "body") per.set(h.view, [...(per.get(h.view) ?? []), h]);
    const cur = hits[current];
    for (const v of marked) if (!per.has(v) && v.dom.isConnected) v.dispatch({ effects: setFindMarks.of({ matches: [], current: -1 }) });
    marked = new Set(per.keys());
    for (const [view, matches] of per) {
      const index = cur?.kind === "body" && cur.view === view ? cur.i : -1;
      const effects: StateEffect<unknown>[] = [setFindMarks.of({ matches, current: index })];
      if (scroll && index >= 0) effects.push(EditorView.scrollIntoView(cur.from, { y: "center" }));
      view.dispatch({ effects });
    }
    for (const block of blocks()) block.querySelector(".heading input")?.classList.remove("find-current");
    if (cur?.kind === "title") {
      cur.input.classList.add("find-current");
      if (scroll) cur.input.scrollIntoView({ block: "center" });
    }
  }

  function clear() {
    for (const v of marked) if (v.dom.isConnected) v.dispatch({ effects: setFindMarks.of({ matches: [], current: -1 }) });
    marked = new Set();
    for (const block of blocks()) block.querySelector(".heading input")?.classList.remove("find-current");
  }

  function run() {
    hits = collect();
    current = hits.length ? 0 : -1;
    paint(true);
  }

  function go(dir: 1 | -1) {
    // The page may have changed (edits, blocks expanded) since the last
    // search: look again, and keep our place by offset.
    const prev = hits[current];
    hits = collect();
    const at = prev
      ? hits.findIndex((h) =>
          prev.kind === "title"
            ? h.kind === "title" && h.input === prev.input && h.from === prev.from
            : h.kind === "body" && h.view === prev.view && h.from === prev.from,
        )
      : -1;
    current = at < 0 ? (hits.length ? 0 : -1) : step(at, hits.length, dir);
    paint(true);
  }

  // Search as you type, and again when the pane opens another topic.
  $effect(() => {
    void query;
    void rootId;
    tick().then(run);
  });

  function close(land: boolean) {
    const cur = hits[current];
    clear();
    onclose();
    if (!land || !cur) return;
    if (cur.kind === "body" && cur.view.dom.isConnected) {
      cur.view.dispatch({ selection: EditorSelection.range(cur.from, cur.to), scrollIntoView: true });
      cur.view.focus();
    } else if (cur.kind === "title" && cur.input.isConnected) {
      cur.input.focus();
      cur.input.setSelectionRange(cur.from, cur.to);
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      go(e.shiftKey ? -1 : 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(true);
    }
  }
</script>

<div class="find" role="search">
  <input
    bind:this={input}
    bind:value={query}
    {onkeydown}
    placeholder="Find in page"
    spellcheck="false"
    aria-label="Find in page"
  />
  <span class="count" aria-live="polite">
    {#if query}{hits.length ? `${current + 1} of ${hits.length}` : "No matches"}{/if}
  </span>
  <button title="Previous (Shift-Enter)" aria-label="Previous match" disabled={!hits.length} onclick={() => go(-1)}
    >↑</button
  >
  <button title="Next (Enter)" aria-label="Next match" disabled={!hits.length} onclick={() => go(1)}>↓</button>
  <button title="Close (Escape)" aria-label="Close find" onclick={() => close(false)}>×</button>
</div>

<style>
  .find {
    display: flex;
    align-items: center;
    gap: 0.5ch;
    padding: 0.25rem 0.75rem;
    border-bottom: 1px solid var(--border);
    background: var(--bg-alt);
    font-size: 0.85em;
    flex-shrink: 0;
  }
  input {
    flex: 1;
    min-width: 0;
    max-width: 24rem;
    font: inherit;
    color: var(--fg);
    background: var(--bg);
    border: 1px solid var(--border);
    padding: 0.15rem 0.4rem;
    outline: none;
    user-select: text;
  }
  input:focus { border-color: var(--accent); }
  .count {
    color: var(--fg-muted);
    min-width: 9ch;
    white-space: nowrap;
  }
  button {
    border: none;
    padding: 0 0.4em;
    color: var(--fg-muted);
  }
  button:hover:not(:disabled) { color: var(--fg); }
  button:disabled { opacity: 0.4; cursor: default; }
  /* The title of the current match (titles are inputs, so no inline mark). */
  :global(input.find-current) {
    outline: 1px solid var(--accent);
    outline-offset: 2px;
    background: color-mix(in srgb, var(--accent) 15%, transparent);
  }
</style>
