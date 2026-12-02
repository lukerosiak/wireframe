// Where raw Markdown is revealed: the selection, in the focused editor only.
// Shared by every live-preview extension (links, references, images, tables,
// footnotes) so they agree, and frozen while a mouse button is held.
//
// Why frozen: CodeMirror re-reads the position under the pointer on every
// mouse move during a click, and again on mouseup. Revealing raw text the
// moment the mouse goes down (a link growing its URL, `**` appearing, a table
// on another line collapsing back to a grid) reflows the paragraph under the
// pointer, so a one-pixel jitter put the cursor on a different character
// than the one clicked, or selected a run of text. The reveal now waits
// until the button is released.

import { StateEffect, StateField, type EditorState, type SelectionRange } from "@codemirror/state";
import { EditorView } from "@codemirror/view";

const setFocused = StateEffect.define<boolean>();
const setHeld = StateEffect.define<boolean>();

interface Reveal {
  focused: boolean;
  held: boolean;
  ranges: readonly SelectionRange[];
}

const NONE: readonly SelectionRange[] = [];

const field = StateField.define<Reveal>({
  create: () => ({ focused: false, held: false, ranges: NONE }),
  update(v, tr) {
    let { focused, held } = v;
    for (const e of tr.effects) {
      if (e.is(setFocused)) focused = e.value;
      if (e.is(setHeld)) held = e.value;
    }
    let ranges: readonly SelectionRange[];
    if (held) ranges = tr.docChanged ? v.ranges.map((r) => r.map(tr.changes)) : v.ranges;
    else ranges = focused ? tr.state.selection.ranges : NONE;
    if (focused === v.focused && held === v.held && ranges === v.ranges) return v;
    return { focused, held, ranges };
  },
});

/** The ranges whose raw Markdown should show. */
export function revealed(state: EditorState): readonly SelectionRange[] {
  return state.field(field, false)?.ranges ?? NONE;
}

/** Whether `from..to` touches a revealed range. */
export function isRevealed(state: EditorState, from: number, to: number): boolean {
  return revealed(state).some((r) => r.from <= to && r.to >= from);
}

/** Did this update change what's revealed? (Decorations rebuild on it.) */
export function revealChanged(start: EditorState, end: EditorState): boolean {
  return start.field(field, false) !== end.field(field, false);
}

const trackFocus = EditorView.focusChangeEffect.of((_s, f) => setFocused.of(f));

const trackMouse = EditorView.domEventHandlers({
  mousedown(e, view) {
    if (e.button !== 0) return false;
    view.dispatch({ effects: setHeld.of(true) });
    const release = () => {
      window.removeEventListener("mouseup", release);
      window.removeEventListener("blur", release);
      // After CodeMirror's own mouseup has placed the selection.
      setTimeout(() => {
        if (view.dom.isConnected) view.dispatch({ effects: setHeld.of(false) });
      }, 0);
    };
    window.addEventListener("mouseup", release);
    window.addEventListener("blur", release);
    return false; // CodeMirror still handles the click
  },
});

export const reveal = [field, trackFocus, trackMouse];
