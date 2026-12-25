<script lang="ts" module>
  /** Typed `#…# ` at the start of a line: split the topic there. */
  export interface SplitRequest {
    level: number;
    /** Text before the heading line (stays in this topic). */
    before: string;
    /** Rest of the heading line (the new topic's title). */
    title: string;
    /** Text after the heading line (moves to the new topic). */
    after: string;
  }
  /** Moving past this editor: arrows at its first/last line, Backspace at the
   * start, and ⌘/Ctrl-↑/↓ (Home/End) for the top or bottom of the whole pane. */
  export type Edge = "up" | "down" | "backspace" | "top" | "bottom";
</script>

<script lang="ts">
  // CodeMirror Markdown editor for one topic body, kept in sync with `value`
  // (which may change from elsewhere: the other pane, or a reload from disk).
  import { onMount } from "svelte";
  import { Annotation, EditorSelection, EditorState, Prec, Transaction } from "@codemirror/state";
  import { EditorView, keymap, drawSelection, placeholder as cmPlaceholder } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
  import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
  import { syntaxHighlighting, syntaxTree, HighlightStyle } from "@codemirror/language";
  import { tags as t } from "@lezer/highlight";
  import { livePreview } from "$lib/editor/livePreview";
  import { referenceCards } from "$lib/editor/references";
  import { imageCards } from "$lib/editor/images";
  import { footnotes, openFootnote } from "$lib/editor/footnotes";
  import { tables } from "$lib/editor/tables";
  import { pasteHandling, pasteOutline } from "$lib/editor/paste";
  import { findMarks } from "$lib/editor/findMarks";
  import { formatting } from "$lib/editor/formatting";
  import { cardLines, isCardLine } from "$lib/editor/cardLines";
  import type { PastedSection } from "$lib/outlinePaste";

  let {
    value = "",
    onchange,
    onsplit,
    onedge,
    onfootnote,
    onoutline,
    readonly = false,
    placeholder = "",
  }: {
    value?: string;
    onchange?: (text: string) => void;
    onsplit?: (r: SplitRequest) => void;
    onedge?: (e: Edge) => void;
    /** A footnote marker was typed or clicked: open its editor. */
    onfootnote?: (number: string) => void;
    /** Pasted Markdown headings, to become sub-topics of this one. */
    onoutline?: (sections: PastedSection[]) => void;
    readonly?: boolean;
    placeholder?: string;
  } = $props();

  /** Marks transactions that sync in `value` (not user edits). */
  const fromOutside = Annotation.define<boolean>();

  let host: HTMLDivElement;
  let view: EditorView | undefined;

  /** Focus at the start, end, or a given offset. */
  export function focus(where: "start" | "end" | number = "end") {
    if (!view) return;
    const len = view.state.doc.length;
    const pos = where === "start" ? 0 : where === "end" ? len : Math.max(0, Math.min(where, len));
    view.dispatch({ selection: EditorSelection.cursor(pos), scrollIntoView: true });
    view.focus();
  }

  /** Return focus without moving the cursor or scrolling (closing a dialog). */
  export function refocus() {
    view?.focus();
  }

  const highlight = HighlightStyle.define([
    { tag: t.heading, fontWeight: "600", color: "var(--fg)" },
    { tag: t.strong, fontWeight: "700" },
    { tag: t.emphasis, fontStyle: "italic" },
    { tag: t.strikethrough, textDecoration: "line-through" },
    { tag: [t.link, t.url], color: "var(--accent)" },
    { tag: [t.processingInstruction, t.meta], color: "var(--fg-muted)" },
    { tag: t.quote, color: "var(--fg-muted)" },
    { tag: t.monospace, backgroundColor: "var(--bg-alt)" },
  ]);

  const theme = EditorView.theme({
    "&": { color: "var(--fg)", backgroundColor: "transparent" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "1.65" },
    // min-width: the content is a flex item of .cm-scroller, and its automatic
    // minimum size kept the editor at its widest, so text didn't re-wrap when
    // the window (or the pane divider) narrowed.
    ".cm-content": { padding: "0", caretColor: "var(--accent)", minWidth: "0" },
    ".cm-line": { padding: "0" },
    ".cm-cursor": { borderLeftColor: "var(--accent)", borderLeftWidth: "2px" },
    ".cm-selectionBackground, &.cm-focused .cm-selectionBackground": {
      backgroundColor: "var(--selection) !important",
    },
    ".cm-placeholder": { color: "var(--fg-muted)", fontStyle: "italic" },
  });

  function inCode(state: EditorState, pos: number) {
    for (let n: any = syntaxTree(state).resolveInner(pos, 1); n; n = n.parent)
      if (n.name === "FencedCode" || n.name === "CodeBlock" || n.name === "HTMLBlock") return true;
    return false;
  }

  /** After the user types a space, check for `#… ` at the start of the line. */
  const splitDetector = EditorView.updateListener.of((u) => {
    if (!u.docChanged || !onsplit) return;
    if (!u.transactions.some((tr) => tr.isUserEvent("input.type"))) return;
    const state = u.state;
    const sel = state.selection.main;
    if (!sel.empty) return;
    const line = state.doc.lineAt(sel.head);
    const m = /^(#{1,6}) /.exec(line.text);
    if (!m || sel.head !== line.from + m[0].length) return;
    // The space must be what was just typed.
    if (state.doc.sliceString(sel.head - 1, sel.head) !== " ") return;
    if (inCode(state, line.from)) return;
    const doc = state.doc.toString();
    const req: SplitRequest = {
      level: m[1].length,
      before: doc.slice(0, line.from).replace(/\n$/, ""),
      title: line.text.slice(m[0].length),
      after: doc.slice(Math.min(line.to + 1, doc.length)),
    };
    queueMicrotask(() => onsplit?.(req));
  });

  /** Arrow keys at the first/last visual line, Backspace at the very start. */
  const edges = Prec.high(
    keymap.of([
      {
        key: "ArrowUp",
        run: (v) => {
          const s = v.state.selection.main;
          const c = v.coordsAtPos(s.head), first = v.coordsAtPos(0);
          // A card can't be measured like text: on the first line, it's the top.
          const line = v.state.doc.lineAt(s.head);
          const cardOnTop = line.number === 1 && isCardLine(line.text);
          if (!s.empty || (!cardOnTop && (!c || !first || c.top - first.top > 2))) return false;
          onedge?.("up");
          return true;
        },
      },
      {
        key: "ArrowDown",
        run: (v) => {
          const s = v.state.selection.main;
          const c = v.coordsAtPos(s.head), last = v.coordsAtPos(v.state.doc.length);
          if (!s.empty || !c || !last || last.bottom - c.bottom > 2) return false;
          onedge?.("down");
          return true;
        },
      },
      // The whole page, not just this block (CodeMirror's default would stop
      // at the end of this topic's body).
      { key: "Mod-ArrowDown", run: () => (onedge?.("bottom"), !!onedge) },
      { key: "Mod-End", run: () => (onedge?.("bottom"), !!onedge) },
      { key: "Mod-ArrowUp", run: () => (onedge?.("top"), !!onedge) },
      { key: "Mod-Home", run: () => (onedge?.("top"), !!onedge) },
      // Ctrl-F opens find in the pane (Shell.svelte) on a Mac as well, so
      // CodeMirror's Emacs-style "cursor right" mustn't also run.
      { mac: "Ctrl-f", run: () => true },
      {
        key: "Backspace",
        run: (v) => {
          const s = v.state.selection.main;
          if (!s.empty || s.head !== 0) return false;
          onedge?.("backspace");
          return true;
        },
      },
    ]),
  );

  onMount(() => {
    view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: value,
        extensions: [
          cardLines, // before `edges`: ↑/↓ onto a card stop just after it
          edges,
          formatting,
          history(),
          drawSelection(),
          EditorView.lineWrapping,
          EditorState.readOnly.of(readonly),
          keymap.of([...defaultKeymap, ...historyKeymap]),
          markdown({ base: markdownLanguage }), // GFM: strikethrough, bare URLs, tables
          livePreview,
          referenceCards,
          imageCards,
          footnotes,
          tables,
          pasteHandling,
          findMarks,
          syntaxHighlighting(highlight),
          theme,
          placeholder ? cmPlaceholder(placeholder) : [],
          splitDetector,
          EditorView.updateListener.of((u) => {
            // Report edits, but not syncs from `value`.
            if (u.docChanged && !u.transactions.some((tr) => tr.annotation(fromOutside)))
              onchange?.(u.state.doc.toString());
            for (const tr of u.transactions)
              for (const e of tr.effects) {
                if (e.is(openFootnote)) onfootnote?.(e.value);
                if (e.is(pasteOutline)) onoutline?.(e.value);
              }
          }),
        ],
      }),
    });
    return () => view?.destroy();
  });

  // Pull in changes made elsewhere (other pane, reload from disk).
  $effect(() => {
    const v = value;
    if (!view) return;
    const cur = view.state.doc.toString();
    if (v === cur) return;
    // Replace only the differing middle so this view's cursor and scroll
    // position map through the change (e.g. the same topic being typed into
    // in the other pane).
    let start = 0;
    const max = Math.min(cur.length, v.length);
    while (start < max && cur.charCodeAt(start) === v.charCodeAt(start)) start++;
    let endCur = cur.length, endV = v.length;
    while (endCur > start && endV > start && cur.charCodeAt(endCur - 1) === v.charCodeAt(endV - 1)) {
      endCur--;
      endV--;
    }
    view.dispatch({
      changes: { from: start, to: endCur, insert: v.slice(start, endV) },
      // Not undoable here: it's someone else's edit.
      annotations: [fromOutside.of(true), Transaction.addToHistory.of(false)],
    });
  });
</script>

<div class="editor" bind:this={host}></div>

<style>
  .editor {
    user-select: text;
    cursor: text;
  }
</style>
