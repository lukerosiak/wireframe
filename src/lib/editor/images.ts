// Pasted/dropped images render as thumbnail cards in place of their Markdown
// image line: `![title](images/path "Source: …")`. Alt text is the title and
// the link title is the source, per ARCHITECTURE.md → "Topic file format".

import { RangeSetBuilder, StateField, type EditorState } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { mount, unmount } from "svelte";
import ImageCard from "$lib/components/ImageCard.svelte";
import { reveal, revealChanged } from "./reveal";
import { cardShell } from "./lineDrag";

import { IMAGE_LINE, cardMode } from "./cardLines";
export { IMAGE_LINE };

export interface ParsedImage {
  title: string;
  path: string;
  source: string;
}

export function parseImageLine(text: string): ParsedImage | null {
  const m = IMAGE_LINE.exec(text);
  if (!m) return null;
  const sourced = /^Source: (.*)$/s.exec(m[3] ?? "");
  return { title: m[1], path: m[2], source: sourced ? sourced[1] : (m[3] ?? "") };
}

/** Markdown for an inserted image, on its own line. */
export function imageMarkdown(path: string, title: string, source: string) {
  const alt = title.replace(/[[\]]/g, "");
  return source ? `![${alt}](${path} "Source: ${source}")` : `![${alt}](${path})`;
}

const mounted = new WeakMap<HTMLElement, ReturnType<typeof mount>>();

class ImageWidget extends WidgetType {
  constructor(
    readonly img: ParsedImage,
    /** The cursor is just after this card (cardLines.ts). */
    readonly after: boolean,
  ) {
    super();
  }
  get key() {
    return JSON.stringify(this.img);
  }
  eq(other: ImageWidget) {
    return other.key === this.key && other.after === this.after;
  }
  /** Only `after` changed: keep the mounted card, flip its caret. */
  updateDOM(dom: HTMLElement) {
    if (dom.dataset.key !== this.key) return false;
    dom.classList.toggle("cm-card-after", this.after);
    return true;
  }
  toDOM(view: EditorView) {
    const { el, body } = cardShell(view, "cm-image-card");
    el.dataset.key = this.key;
    el.classList.toggle("cm-card-after", this.after);
    const onremove = () => {
      const pos = view.posAtDOM(el);
      const line = view.state.doc.lineAt(pos);
      const to = Math.min(line.to + 1, view.state.doc.length);
      const from = to === line.to && line.from > 0 ? line.from - 1 : line.from;
      view.dispatch({ changes: { from, to }, userEvent: "delete" });
    };
    mounted.set(el, mount(ImageCard, { target: body, props: { ...this.img, onremove } }));
    return el;
  }
  destroy(dom: HTMLElement) {
    const c = mounted.get(dom);
    if (c) unmount(c);
  }
  ignoreEvent() {
    return true;
  }
}


function build(state: EditorState): DecorationSet {
  const b = new RangeSetBuilder<Decoration>();
  for (let i = 1; i <= state.doc.lines; i++) {
    const line = state.doc.line(i);
    const img = parseImageLine(line.text);
    if (!img) continue;
    const mode = cardMode(state, line);
    if (mode === "raw") continue;
    b.add(line.from, line.to, Decoration.replace({ widget: new ImageWidget(img, mode === "after"), block: true }));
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
  ".cm-image-card": { padding: "0.15rem 0" },
});

export const imageCards = [reveal, field, theme];

/** Insert an image line after `line` (or on it, if it's blank). */
export function insertImageAfter(view: EditorView, line: { from: number; to: number; text: string }, md: string) {
  const blank = line.text.trim() === "";
  const change = blank ? { from: line.from, to: line.to, insert: md } : { from: line.to, insert: `\n${md}` };
  view.dispatch({ changes: change, userEvent: "input.drop" });
}
