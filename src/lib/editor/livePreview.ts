// Live preview: hide Markdown syntax (link brackets/URLs, **, _, ~~, `) and
// show the formatted result, except where the cursor or selection touches the
// element — there the raw Markdown is revealed for editing (as in Omawrite).
// Cmd/Ctrl-click opens a link.

import { syntaxTree } from "@codemirror/language";
import { type EditorState } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import type { SyntaxNode } from "@lezer/common";
import { openUrl } from "@tauri-apps/plugin-opener";
import { isMac } from "$lib/api";
import { isRevealed, reveal, revealChanged } from "./reveal";

const hide = Decoration.replace({});
const linkText = (url: string) =>
  Decoration.mark({
    class: "cm-md-link",
    attributes: { title: `${url}\n${isMac ? "⌘" : "Ctrl"}-click to open` },
  });
const bareUrl = Decoration.mark({
  class: "cm-md-link",
  attributes: { title: `${isMac ? "⌘" : "Ctrl"}-click to open` },
});

/** Inline elements whose marks get hidden when the cursor isn't on them. */
const MARKS: Record<string, string> = {
  Emphasis: "EmphasisMark",
  StrongEmphasis: "EmphasisMark",
  Strikethrough: "StrikethroughMark",
  InlineCode: "CodeMark",
};

const touchesSelection = isRevealed;

function urlOf(node: SyntaxNode, state: EditorState): string | null {
  const u = node.getChild("URL");
  return u ? state.sliceDoc(u.from, u.to) : null;
}

function build(view: EditorView): DecorationSet {
  const { state } = view;
  // Collect then sort: RangeSetBuilder needs ranges in document order.
  const ranges: { from: number; to: number; deco: Decoration }[] = [];
  const add = (from: number, to: number, deco: Decoration) => {
    if (to > from) ranges.push({ from, to, deco });
  };

  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter: (ref) => {
        const node = ref.node;
        const name = node.name;

        if (name === "Link") {
          const url = urlOf(node, state);
          const marks = node.getChildren("LinkMark");
          // A reference-style or incomplete link ([abc] alone) — leave as is.
          if (!url || marks.length < 2) return false;
          if (touchesSelection(state, node.from, node.to)) return false;
          const textFrom = marks[0].to;
          const textTo = marks[1].from;
          add(node.from, textFrom, hide); // "["
          add(textFrom, textTo, linkText(url));
          add(textTo, node.to, hide); // "](url "title")"
          // `[\[Facebook\]](…)`: show the brackets, not their backslashes.
          for (const esc of node.getChildren("Escape")) add(esc.from, esc.from + 1, hide);
          return false;
        }

        if (name === "Autolink") {
          // <https://…>
          if (touchesSelection(state, node.from, node.to)) return false;
          const url = node.getChild("URL");
          if (!url) return false;
          add(node.from, url.from, hide);
          add(url.from, url.to, bareUrl);
          add(url.to, node.to, hide);
          return false;
        }

        if (name === "URL" && node.parent?.name !== "Link" && node.parent?.name !== "Autolink") {
          // Bare URL (GFM autolink): style it, nothing to hide.
          add(node.from, node.to, bareUrl);
          return false;
        }

        if (name === "Escape") {
          // `\*` and the like: hide the backslash (as Typora does) except
          // where the cursor is, so it can still be edited.
          if (!touchesSelection(state, node.from, node.to)) add(node.from, node.from + 1, hide);
          return false;
        }

        const markName = MARKS[name];
        if (markName && !touchesSelection(state, node.from, node.to)) {
          for (const m of node.getChildren(markName)) add(m.from, m.to, hide);
        }
      },
    });
  }

  ranges.sort((a, b) => a.from - b.from || a.to - b.to);
  // Replaces can't overlap each other (nested ones are skipped); marks may
  // overlap anything, such as the backslashes hidden inside a link's text.
  const out = [];
  let last = -1;
  for (const r of ranges) {
    if (r.deco === hide) {
      if (r.from < last) continue;
      last = r.to;
    }
    out.push(r.deco.range(r.from, r.to));
  }
  return Decoration.set(out, true);
}

const plugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = build(view);
    }
    update(u: ViewUpdate) {
      if (
        u.docChanged ||
        u.viewportChanged ||
        revealChanged(u.startState, u.state) ||
        syntaxTree(u.state) !== syntaxTree(u.startState)
      )
        this.decorations = build(u.view);
    }
  },
  { decorations: (v) => v.decorations },
);

function normalizeUrl(url: string): string {
  if (/^[a-z][a-z0-9+.-]*:/i.test(url)) return url; // has a scheme
  if (url.includes("@") && !url.includes("/")) return `mailto:${url}`;
  return `https://${url}`;
}

/** URL of the link (or bare URL) at `pos`, if any. */
function linkAt(state: EditorState, pos: number): string | null {
  for (let n: SyntaxNode | null = syntaxTree(state).resolveInner(pos, 1); n; n = n.parent) {
    if (n.name === "Link" || n.name === "Autolink") return urlOf(n, state);
    if (n.name === "URL") return state.sliceDoc(n.from, n.to);
  }
  return null;
}

const clickToOpen = EditorView.domEventHandlers({
  mousedown(e, view) {
    if (e.button !== 0 || !(isMac ? e.metaKey : e.ctrlKey)) return false;
    const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
    if (pos == null) return false;
    const url = linkAt(view.state, pos);
    if (!url) return false;
    e.preventDefault();
    openUrl(normalizeUrl(url)).catch((err) => console.error("wireframe: open link", err));
    return true;
  },
});

const theme = EditorView.baseTheme({
  ".cm-md-link": {
    color: "var(--accent)",
    textDecoration: "underline",
    textDecorationColor: "color-mix(in srgb, var(--accent) 45%, transparent)",
    textUnderlineOffset: "3px",
  },
});

export const livePreview = [reveal, plugin, clickToOpen, theme];
