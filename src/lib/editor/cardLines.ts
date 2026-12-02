// Card lines: a reference, document or image line, drawn as a card (a block
// widget replacing the whole line). Text right after a card was hard to
// reach: a click or an arrow key landed on the card (revealing its raw
// Markdown) or on the line below it. So, as in Typora, a card has a place
// for the cursor just *after* it — the end of its line — where:
//
//   - the card stays drawn, with a caret under it (`cm-card-after`);
//   - typing or pasting starts a new line below the card;
//   - Enter opens an empty line below it;
//   - Backspace selects the card (a second one deletes it);
//   - ← steps into the card, revealing its Markdown for editing.
//
// ↑/↓ stop there when moving onto a card, and clicking a card's empty space
// puts the cursor there too (lineDrag.ts → cardShell).

import { EditorSelection, EditorState, Prec, type Line } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { revealed } from "./reveal";

export const REF_LINE = /^\s*@ref\(([A-Za-z0-9_-]+)\)\s*$/;
/** A document reference: a file under `wireframe/docs/`. */
export const DOC_LINE = /^\s*@doc\(([A-Za-z0-9_-]+)\)\s*$/;
export const IMAGE_LINE = /^\s*!\[([^\]]*)\]\((images\/[^\s)]+)(?:\s+"([^"]*)")?\)\s*$/;

export function isCardLine(text: string): boolean {
  return REF_LINE.test(text) || DOC_LINE.test(text) || IMAGE_LINE.test(text);
}

/**
 * How a card line shows: as raw text (the cursor or a selection is in it),
 * as the card with the cursor just after it, or as the card alone.
 */
export function cardMode(state: EditorState, line: Line): "raw" | "after" | "card" {
  let after = false;
  for (const r of revealed(state)) {
    if (r.to < line.from || r.from > line.to) continue;
    if (r.empty && r.head === line.to) after = true;
    else return "raw";
  }
  return after ? "after" : "card";
}

/** The card line the cursor is just after, if any. */
export function afterCard(state: EditorState): Line | null {
  const s = state.selection.main;
  if (!s.empty) return null;
  const line = state.doc.lineAt(s.head);
  if (s.head !== line.to || !isCardLine(line.text)) return null;
  return cardMode(state, line) === "after" ? line : null;
}

/** Where ↑/↓ put the cursor on `line`: just after it if it's a card. */
function landOn(line: Line, end: boolean) {
  return isCardLine(line.text) || end ? line.to : line.from;
}

function onLastVisualLine(view: EditorView, pos: number, line: Line) {
  const c = view.coordsAtPos(pos);
  const e = view.coordsAtPos(line.to);
  return !!c && !!e && e.bottom - c.bottom <= 2;
}

function onFirstVisualLine(view: EditorView, pos: number, line: Line) {
  const c = view.coordsAtPos(pos);
  const s = view.coordsAtPos(line.from);
  return !!c && !!s && c.top - s.top <= 2;
}

function go(view: EditorView, pos: number) {
  view.dispatch({ selection: EditorSelection.cursor(pos), scrollIntoView: true, userEvent: "select" });
  return true;
}

const keys = Prec.high(
  keymap.of([
    {
      key: "ArrowDown",
      run(view) {
        const { state } = view;
        const s = state.selection.main;
        if (!s.empty) return false;
        const line = state.doc.lineAt(s.head);
        const after = afterCard(state) !== null;
        if (!after && !onLastVisualLine(view, s.head, line)) return false;
        if (line.number === state.doc.lines) return false; // the next block's business
        const next = state.doc.line(line.number + 1);
        if (isCardLine(next.text)) return go(view, next.to);
        // Leaving a card: CodeMirror can't measure a column from it.
        if (after) return go(view, next.from);
        return false;
      },
    },
    {
      key: "ArrowUp",
      run(view) {
        const { state } = view;
        const s = state.selection.main;
        if (!s.empty) return false;
        const line = state.doc.lineAt(s.head);
        const after = afterCard(state) !== null;
        if (!after && !onFirstVisualLine(view, s.head, line)) return false;
        if (line.number === 1) return false; // the block above's business
        const prev = state.doc.line(line.number - 1);
        if (isCardLine(prev.text) || after) return go(view, landOn(prev, true));
        return false;
      },
    },
    {
      key: "Backspace",
      run(view) {
        const line = afterCard(view.state);
        if (!line) return false;
        // Select the card rather than eat the `)` of its Markdown.
        view.dispatch({ selection: EditorSelection.range(line.from, line.to), userEvent: "select" });
        return true;
      },
    },
  ]),
);

/**
 * Typing or pasting just after a card goes on a new line below it, instead
 * of onto the end of the card's Markdown (which would break it).
 */
const newLineAfterCard = EditorState.transactionFilter.of((tr) => {
  if (!tr.docChanged || !(tr.isUserEvent("input.type") || tr.isUserEvent("input.paste"))) return tr;
  const line = afterCard(tr.startState);
  if (!line) return tr;
  let pureInsert = true;
  let text = "";
  tr.changes.iterChanges((fromA, toA, _fromB, _toB, inserted) => {
    if (fromA !== line.to || toA !== line.to) pureInsert = false;
    text += inserted.toString();
  });
  if (!pureInsert || text.startsWith("\n")) return tr;
  return [tr, { changes: { from: line.to, insert: "\n" }, sequential: true }];
});

/**
 * Typed characters need catching earlier than the filter above. A card isn't
 * editable, so the browser parks its own caret in the next line's text and
 * types there; CodeMirror then reads that as an edit to the next line, which
 * the filter can't tell from one made on purpose. Take the keystroke before
 * the browser does.
 */
const typeAfterCard = EditorView.domEventHandlers({
  beforeinput(e, view) {
    if (e.inputType !== "insertText" || !e.data || e.isComposing) return false;
    const line = afterCard(view.state);
    if (!line) return false;
    e.preventDefault();
    view.dispatch({
      changes: { from: line.to, insert: `\n${e.data}` },
      selection: EditorSelection.cursor(line.to + 1 + e.data.length),
      userEvent: "input.type",
      scrollIntoView: true,
    });
    return true;
  },
});

/** Hide CodeMirror's own caret while ours (under the card) stands in for it. */
const editorClass = EditorView.editorAttributes.of((view) =>
  afterCard(view.state) ? { class: "cm-after-card" } : null,
);

const theme = EditorView.baseTheme({
  "&.cm-after-card .cm-cursorLayer": { display: "none" },
  ".cm-card-after": { position: "relative" },
  ".cm-card-after::after": {
    content: '""',
    position: "absolute",
    left: "0",
    bottom: "-3px",
    width: "2.4ch",
    height: "2px",
    background: "var(--accent)",
    animation: "cm-card-caret 1.2s steps(1) infinite",
  },
  "@keyframes cm-card-caret": { "0%": { opacity: "1" }, "50%": { opacity: "0" } },
});

export const cardLines = [keys, newLineAfterCard, typeAfterCard, editorClass, theme];
