// Highlights for find-in-pane (FindBar.svelte): every match in this editor,
// with the current one marked more strongly. Set from outside with an
// effect; the marks follow the text through edits until the next search.

import { StateEffect, StateField } from "@codemirror/state";
import { Decoration, EditorView, type DecorationSet } from "@codemirror/view";
import type { Match } from "$lib/find";

/** Replace the marks: `current` is the index (in `matches`) of the current one, or -1. */
export const setFindMarks = StateEffect.define<{ matches: Match[]; current: number }>();

const match = Decoration.mark({ class: "cm-find-match" });
const current = Decoration.mark({ class: "cm-find-match cm-find-current" });

const field = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    deco = deco.map(tr.changes);
    for (const e of tr.effects)
      if (e.is(setFindMarks)) {
        const len = tr.state.doc.length;
        deco = Decoration.set(
          e.value.matches
            .filter((m) => m.to <= len && m.to > m.from)
            .map((m, i) => (i === e.value.current ? current : match).range(m.from, m.to)),
        );
      }
    return deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const theme = EditorView.baseTheme({
  ".cm-find-match": {
    backgroundColor: "color-mix(in srgb, var(--accent) 22%, transparent)",
    borderRadius: "2px",
  },
  ".cm-find-current": {
    backgroundColor: "color-mix(in srgb, var(--accent) 55%, transparent)",
    outline: "1px solid var(--accent)",
  },
});

export const findMarks = [field, theme];
