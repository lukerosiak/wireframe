// Dragging a card line (a reference, document or image) by its grip to
// another place: elsewhere in the same topic, or into another topic's body,
// in either pane. Pointer events, like the outline (see CLAUDE.md).
//
// Moving between topics inserts first and removes second, so a failure
// in between leaves the line in both places rather than in neither.

import { EditorView } from "@codemirror/view";
import type { Line } from "@codemirror/state";
import { autoScroller } from "$lib/autoscroll";

interface LineTarget {
  view: EditorView;
  line: Line;
  /** Drop above `line` (pointer in its top half) rather than below it. */
  before: boolean;
  marker: { left: number; top: number; width: number };
}

/** The editable editor under (x, y), or the editor of the block there. */
function editorAt(x: number, y: number): EditorView | null {
  const el = document.elementFromPoint(x, y) as HTMLElement | null;
  if (!el) return null;
  const cm =
    el.closest<HTMLElement>(".cm-editor") ??
    el.closest<HTMLElement>("section.block")?.querySelector<HTMLElement>(".cm-editor");
  const view = cm ? EditorView.findFromDOM(cm) : null;
  return view && !view.state.readOnly ? view : null;
}

function targetAt(x: number, y: number): LineTarget | null {
  const view = editorAt(x, y);
  if (!view) return null;
  const line = view.state.doc.lineAt(view.posAtCoords({ x, y }, false));
  const block = view.lineBlockAt(line.from);
  const top = view.documentTop + block.top;
  const bottom = view.documentTop + block.bottom;
  const before = y < (top + bottom) / 2;
  const box = view.contentDOM.getBoundingClientRect();
  return { view, line, before, marker: { left: box.left, width: box.width, top: before ? top : bottom } };
}

/** The change that removes `line` along with one of its line breaks. */
function removal(view: EditorView, line: Line) {
  const len = view.state.doc.length;
  if (line.to < len) return { from: line.from, to: line.to + 1 };
  return { from: Math.max(0, line.from - 1), to: line.to };
}

function insertion(t: LineTarget, text: string) {
  return t.before ? { from: t.line.from, insert: `${text}\n` } : { from: t.line.to, insert: `\n${text}` };
}

/** The line a card widget's DOM stands for, if it's still on screen. */
function lineOf(view: EditorView, el: HTMLElement): Line | null {
  if (!el.isConnected) return null;
  return view.state.doc.lineAt(view.posAtDOM(el));
}

async function move(src: EditorView, el: HTMLElement, t: LineTarget) {
  const line = lineOf(src, el);
  if (!line) return;
  const text = line.text.trim();
  if (t.view === src) {
    const n = t.line.number;
    // Dropped onto itself, or right next to where it already is.
    if (n === line.number || (t.before && n === line.number + 1) || (!t.before && n === line.number - 1)) return;
    // One transaction: both changes are in the coordinates of the current
    // text, and one ⌘Z puts it back.
    src.dispatch({ changes: [removal(src, line), insertion(t, text)], userEvent: "move.drop" });
    return;
  }
  t.view.dispatch({ changes: insertion(t, text), userEvent: "move.drop" });
  // If both editors show the same topic (one in each pane), let the source
  // pick up the insertion first, or its next edit would overwrite it.
  await new Promise((r) => setTimeout(r, 0));
  const again = lineOf(src, el);
  if (again && again.text.trim() === text) src.dispatch({ changes: removal(src, again), userEvent: "move.drop" });
}

/** Start dragging the card `el` (a block widget in `view`) from its grip. */
export function startLineDrag(view: EditorView, el: HTMLElement, e: PointerEvent) {
  if (e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation();
  const start = { x: e.clientX, y: e.clientY };
  let dragging = false;
  let target: LineTarget | null = null;
  let last = start;
  let marker: HTMLDivElement | null = null;

  const aim = () => {
    target = targetAt(last.x, last.y);
    if (!target) {
      marker?.remove();
      marker = null;
      return;
    }
    if (!marker) {
      marker = document.createElement("div");
      marker.className = "drop-marker";
      document.body.appendChild(marker);
    }
    const m = target.marker;
    Object.assign(marker.style, { left: `${m.left}px`, top: `${m.top}px`, width: `${m.width}px` });
  };
  const scroller = autoScroller(aim);

  const onmove = (ev: PointerEvent) => {
    last = { x: ev.clientX, y: ev.clientY };
    if (!dragging) {
      if (Math.hypot(last.x - start.x, last.y - start.y) < 4) return;
      dragging = true;
      document.body.classList.add("dragging-line");
      el.classList.add("is-dragged");
    }
    scroller.update(last.x, last.y);
    aim();
  };
  const finish = (commit: boolean) => {
    window.removeEventListener("pointermove", onmove);
    window.removeEventListener("pointerup", onup);
    window.removeEventListener("keydown", onkey, true);
    window.removeEventListener("blur", oncancel);
    scroller.stop();
    marker?.remove();
    document.body.classList.remove("dragging-line");
    el.classList.remove("is-dragged");
    if (commit && dragging && target) move(view, el, target).catch((err) => console.error("wireframe: move line", err));
  };
  const onup = () => finish(true);
  const oncancel = () => finish(false);
  const onkey = (ev: KeyboardEvent) => {
    if (ev.key !== "Escape") return;
    ev.preventDefault();
    ev.stopPropagation();
    finish(false);
  };
  window.addEventListener("pointermove", onmove);
  window.addEventListener("pointerup", onup);
  window.addEventListener("keydown", onkey, true);
  window.addEventListener("blur", oncancel);
}

/**
 * The wrapper for a card widget: a drag grip (unless the editor is
 * read-only) beside a body to mount the card into. The grip sits inside the
 * line rather than in the margin, since CodeMirror's scroller clips anything
 * drawn outside it.
 */
export function cardShell(view: EditorView, className: string) {
  const el = document.createElement("div");
  el.className = `${className} cm-card`;
  if (!view.state.readOnly) {
    const grip = document.createElement("span");
    grip.className = "cm-card-grip";
    grip.textContent = "⠿";
    grip.title = "Drag to move";
    grip.setAttribute("aria-hidden", "true");
    grip.addEventListener("pointerdown", (e) => startLineDrag(view, el, e));
    el.appendChild(grip);
  }
  const body = document.createElement("div");
  body.className = "cm-card-body";
  el.appendChild(body);
  // A click on the card's empty space (not a button, link or image) puts
  // the cursor just after it, where typing starts a new line (cardLines.ts).
  el.addEventListener("mousedown", (e) => {
    if (e.button !== 0 || view.state.readOnly) return;
    const t = e.target as HTMLElement;
    if (t.closest("button, a, input, textarea, select, img, pre, .cm-card-grip")) return;
    e.preventDefault();
    const line = view.state.doc.lineAt(view.posAtDOM(el));
    view.focus();
    view.dispatch({ selection: { anchor: line.to }, userEvent: "select" });
  });
  return { el, body };
}
