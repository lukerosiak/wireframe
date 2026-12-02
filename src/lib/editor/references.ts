// `@ref(id)` lines render as reference cards (a Svelte component mounted in
// a CodeMirror block widget). Putting the cursor on the line reveals the raw
// text, like links. Also: helpers for dropping a reference into an editor.

import { RangeSetBuilder, StateField, type EditorState, type Line } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { mount, unmount } from "svelte";
import RefCard from "$lib/components/RefCard.svelte";
import DocCard from "$lib/components/DocCard.svelte";
import { reveal, revealChanged } from "./reveal";
import { cardShell } from "./lineDrag";

import { DOC_LINE, REF_LINE, cardMode } from "./cardLines";
export { DOC_LINE, REF_LINE };

const mounted = new WeakMap<HTMLElement, ReturnType<typeof mount>>();

class RefWidget extends WidgetType {
  constructor(
    readonly id: string,
    readonly kind: "ref" | "doc",
    /** The cursor is just after this card (cardLines.ts). */
    readonly after: boolean,
  ) {
    super();
  }
  eq(other: RefWidget) {
    return other.id === this.id && other.kind === this.kind && other.after === this.after;
  }
  /** Only `after` changed: keep the mounted card, flip its caret. */
  updateDOM(dom: HTMLElement) {
    if (dom.dataset.key !== `${this.kind}:${this.id}`) return false;
    dom.classList.toggle("cm-card-after", this.after);
    return true;
  }
  toDOM(view: EditorView) {
    const { el, body } = cardShell(view, "cm-ref-card");
    el.dataset.key = `${this.kind}:${this.id}`;
    el.classList.toggle("cm-card-after", this.after);
    const onremove = () => {
      // Find our line now (positions shift as the text is edited).
      const pos = view.posAtDOM(el);
      const line = view.state.doc.lineAt(pos);
      const to = Math.min(line.to + 1, view.state.doc.length);
      const from = to === line.to && line.from > 0 ? line.from - 1 : line.from;
      view.dispatch({ changes: { from, to }, userEvent: "delete" });
    };
    const card = this.kind === "doc" ? DocCard : RefCard;
    mounted.set(el, mount(card, { target: body, props: { id: this.id, onremove } }));
    return el;
  }
  destroy(dom: HTMLElement) {
    const c = mounted.get(dom);
    if (c) unmount(c);
  }
  ignoreEvent() {
    return true; // clicks inside the card are the card's
  }
}


function build(state: EditorState): DecorationSet {
  const b = new RangeSetBuilder<Decoration>();
  for (let i = 1; i <= state.doc.lines; i++) {
    const line = state.doc.line(i);
    const ref = REF_LINE.exec(line.text);
    const doc = ref ? null : DOC_LINE.exec(line.text);
    const m = ref ?? doc;
    if (!m) continue;
    const mode = cardMode(state, line);
    if (mode === "raw") continue;
    const widget = new RefWidget(m[1], ref ? "ref" : "doc", mode === "after");
    b.add(line.from, line.to, Decoration.replace({ widget, block: true }));
  }
  return b.finish();
}

const field = StateField.define<DecorationSet>({
  create: build,
  update(deco, tr) {
    return tr.docChanged || revealChanged(tr.startState, tr.state) ? build(tr.state) : deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const theme = EditorView.baseTheme({
  ".cm-ref-card": { padding: "0.05rem 0" },
});

export const referenceCards = [reveal, field, theme];

// ---- Dropping a reference ------------------------------------------------

/** The line a drop at (x, y) would go after, with where to draw the marker. */
export function dropTarget(view: EditorView, x: number, y: number) {
  const pos = view.posAtCoords({ x, y }, false);
  const line = view.state.doc.lineAt(pos);
  const coords = view.coordsAtPos(line.to) ?? view.coordsAtPos(line.from);
  const box = view.contentDOM.getBoundingClientRect();
  const block = view.lineBlockAt(line.from);
  const bottom = coords ? Math.max(coords.bottom, view.documentTop + block.bottom) : box.bottom;
  return { line, marker: { left: box.left, width: box.width, top: bottom } };
}

/** Insert `@ref(id)` on its own line after `line` (or on it, if it's blank). */
export function insertRefAfter(view: EditorView, line: Line, id: string) {
  const text = `@ref(${id})`;
  const blank = line.text.trim() === "";
  const change = blank
    ? { from: line.from, to: line.to, insert: text }
    : { from: line.to, insert: `\n${text}` };
  // No selection change: a cursor on the new line would show it as raw text.
  view.dispatch({ changes: change, userEvent: "input.drop" });
}

/** Body with `@ref(id)` appended on its own line. */
export function appendRef(body: string, id: string) {
  const head = body.replace(/\s+$/, "");
  return `${head}${head ? "\n" : ""}@ref(${id})\n`;
}
