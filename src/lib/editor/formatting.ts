// ⌘/Ctrl-B bold, ⌘/Ctrl-I italic, ⌘/Ctrl-K link. On a Mac the Ctrl versions
// work too, as asked for (they replace CodeMirror's Emacs-style cursor
// keys). The text logic lives in $lib/format, which is tested.

import { EditorSelection, Prec } from "@codemirror/state";
import { keymap, type EditorView } from "@codemirror/view";
import { linkAround, linkMarkdown, toggleEmphasis } from "$lib/format";
import { promptFields, type PromptField } from "$lib/prompt";

function emphasis(kind: "bold" | "italic") {
  return (view: EditorView) => {
    if (view.state.readOnly) return false;
    const s = view.state.selection.main;
    const e = toggleEmphasis(view.state.doc.toString(), s.from, s.to, kind);
    if (!e.changes.length) return true;
    view.dispatch({
      changes: e.changes,
      selection: EditorSelection.single(e.anchor, e.head),
      userEvent: "input.format",
      scrollIntoView: true,
    });
    return true;
  };
}

/**
 * Turn the selection into a link, asking for the URL. Inside an existing
 * link it edits that link instead (an empty URL removes it, keeping the
 * text). With nothing selected it asks for the text too.
 */
async function editLink(view: EditorView) {
  const doc = view.state.doc.toString();
  const s = view.state.selection.main;
  const around = linkAround(doc, s.head);
  const existing = around && s.from >= around.from && s.to <= around.to ? around : null;
  const selected = doc.slice(s.from, s.to);
  if (!existing && selected.includes("\n")) return; // a link can't span lines

  const url: PromptField = {
    key: "url",
    label: "URL",
    value: existing?.url ?? "",
    placeholder: "https://…",
    validate: (v) => (v || existing ? null : "Enter a URL."),
  };
  const fields: PromptField[] = existing
    ? [url, { key: "text", label: "Text", value: existing.text }]
    : selected
      ? [url]
      : [url, { key: "text", label: "Text", placeholder: "Leave empty to show the URL" }];
  const v = await promptFields({
    title: existing ? "Edit link" : "Add link",
    fields,
    submitLabel: existing ? "Save" : "Add link",
  });
  view.focus();
  if (!v || !view.dom.isConnected) return;

  // The text may have changed while the dialog was open (the other pane,
  // a sync): only go ahead if what we were going to replace is still there.
  const from = existing ? existing.from : s.from;
  const to = existing ? existing.to : s.to;
  if (view.state.doc.toString() !== doc) {
    const before = doc.slice(from, to);
    if (view.state.sliceDoc(from, to) !== before) return;
  }
  const text = existing ? v.text || existing.text : selected || v.text || v.url;
  const insert = v.url ? linkMarkdown(text, v.url) : text; // empty URL: unlink
  view.dispatch({
    changes: { from, to, insert },
    selection: EditorSelection.cursor(from + insert.length),
    userEvent: "input.format",
    scrollIntoView: true,
  });
}

function link(view: EditorView) {
  if (view.state.readOnly) return false;
  editLink(view).catch((e) => console.error("wireframe: link", e));
  return true;
}

export const formatting = Prec.high(
  keymap.of([
    { key: "Mod-b", mac: "Ctrl-b", run: emphasis("bold") },
    { mac: "Mod-b", run: emphasis("bold") },
    { key: "Mod-i", mac: "Ctrl-i", run: emphasis("italic") },
    { mac: "Mod-i", run: emphasis("italic") },
    { key: "Mod-k", mac: "Ctrl-k", run: link },
    { mac: "Mod-k", run: link },
  ]),
);
