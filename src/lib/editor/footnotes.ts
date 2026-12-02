// Typing `[]` inserts the next footnote marker and opens the footnote editor
// for that topic (ARCHITECTURE.md → "Editing gestures"). Definition lines at
// the end of the body are hidden: they are edited in the footnote panel, not
// inline. Markers render as a superscript number.

import { RangeSetBuilder, StateEffect, StateField, type EditorState } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { insertFootnoteMarker } from "$lib/footnotes";
import { isRevealed, reveal, revealChanged } from "./reveal";

const MARKER = /\[\^([^\]\s]+)\]/g;
const DEF_LINE = /^\[\^([^\]\s]+)\]: (.*)$/;

/** Asks the Block to open its footnote panel on `number`. */
export const openFootnote = StateEffect.define<string>();

class MarkerWidget extends WidgetType {
  constructor(readonly number: string) {
    super();
  }
  eq(other: MarkerWidget) {
    return other.number === this.number;
  }
  toDOM(view: EditorView) {
    const el = document.createElement("sup");
    el.className = "cm-footnote-marker";
    el.textContent = this.number;
    el.title = "Footnote — click to edit";
    el.onmousedown = (e) => {
      e.preventDefault();
      view.dispatch({ effects: openFootnote.of(this.number) });
    };
    return el;
  }
}

function build(state: EditorState): DecorationSet {
  const ranges: { from: number; to: number; deco: Decoration }[] = [];
  const touched = (from: number, to: number) => isRevealed(state, from, to);

  for (let i = 1; i <= state.doc.lines; i++) {
    const line = state.doc.line(i);
    if (DEF_LINE.test(line.text)) {
      // Definitions live in the footnote panel; hide the line (and the blank
      // line before the first one) unless the cursor is in it.
      if (!touched(line.from, line.to)) {
        // Take the blank line that separates the definitions from the text
        // with it, or it leaves a gap at the end of the topic.
        const prev = i > 1 ? state.doc.line(i - 1) : null;
        const from = prev && !prev.text.trim() && !touched(prev.from, prev.to) ? prev.from : line.from;
        ranges.push({ from, to: line.to, deco: Decoration.replace({ block: true }) });
      }
      continue;
    }
    for (const m of line.text.matchAll(MARKER)) {
      const from = line.from + m.index;
      const to = from + m[0].length;
      if (touched(from, to)) continue;
      ranges.push({ from, to, deco: Decoration.replace({ widget: new MarkerWidget(m[1]) }) });
    }
  }

  const b = new RangeSetBuilder<Decoration>();
  for (const r of ranges.sort((a, b2) => a.from - b2.from)) b.add(r.from, r.to, r.deco);
  return b.finish();
}

const field = StateField.define<DecorationSet>({
  create: build,
  update: (deco, tr) => (tr.docChanged || revealChanged(tr.startState, tr.state) ? build(tr.state) : deco),
  provide: (f) => EditorView.decorations.from(f),
});

/**
 * Typing `]` right after `[` (so the user just completed an empty `[]`):
 * replace it with the next footnote marker and open its editor.
 */
const bracketGesture = EditorView.updateListener.of((u) => {
  if (!u.docChanged) return;
  if (!u.transactions.some((tr) => tr.isUserEvent("input.type"))) return;
  const sel = u.state.selection.main;
  if (!sel.empty) return;
  if (u.state.sliceDoc(sel.head - 2, sel.head) !== "[]") return;

  const body = u.state.doc.toString();
  const at = sel.head - 2;
  const { body: next, number } = insertFootnoteMarker(body.slice(0, at) + body.slice(sel.head), at);
  queueMicrotask(() =>
    u.view.dispatch({
      changes: { from: 0, to: u.view.state.doc.length, insert: next },
      effects: openFootnote.of(number),
      userEvent: "input.type",
    }),
  );
});

const theme = EditorView.baseTheme({
  ".cm-footnote-marker": {
    color: "var(--accent)",
    cursor: "pointer",
    fontSize: "0.75em",
    padding: "0 0.1em",
  },
});

export const footnotes = [reveal, field, bracketGesture, theme];
