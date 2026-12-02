// Pasting HTML (e.g. from a web page or Word) converts to Markdown with
// turndown. Headings in pasted text become sub-topics, so pasting a document
// reproduces its structure. Pasting or dropping an image prompts for a title
// and source, then saves it under `images/`. See ARCHITECTURE.md →
// "In-memory model and editing".

import TurndownService from "turndown";
import { StateEffect } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { saveImage, saveImageFromPath } from "$lib/api";
import { promptForImage } from "$lib/imagePrompt";
import { splitPastedOutline, type PastedSection } from "$lib/outlinePaste";
import { preferPlainText } from "$lib/pasteText";
import { imageMarkdown, insertImageAfter } from "./images";

const turndown = new TurndownService({
  headingStyle: "atx",
  bulletListMarker: "-",
  codeBlockStyle: "fenced",
});

/**
 * Turndown has no rule for tables, so an HTML table would otherwise come
 * through as a run of loose text. Emit a real Markdown table instead.
 */
turndown.addRule("table", {
  filter: "table",
  replacement: (_content, node) => {
    const rows = Array.from((node as HTMLTableElement).rows).map((r) =>
      Array.from(r.cells).map((c) => (c.textContent ?? "").replace(/\s+/g, " ").trim().replace(/\|/g, "\\|")),
    );
    if (!rows.length) return "";
    const width = Math.max(...rows.map((r) => r.length));
    const line = (r: string[]) => `| ${Array.from({ length: width }, (_, i) => r[i] ?? "").join(" | ")} |`;
    const rule = `| ${Array.from({ length: width }, () => "---").join(" | ")} |`;
    return `\n\n${[line(rows[0]), rule, ...rows.slice(1).map(line)].join("\n")}\n\n`;
  },
});

/** Pasted headings: asks the pane to create these as sub-topics. */
export const pasteOutline = StateEffect.define<PastedSection[]>();

/** Convert pasted HTML to Markdown, or null if there's nothing usable in it. */
export function htmlToMarkdown(html: string): string | null {
  const md = turndown.turndown(html).trim();
  return md || null;
}

/** The text an HTML clipboard flavour actually renders as. */
function textOf(html: string): string {
  return new DOMParser().parseFromString(html, "text/html").body.textContent ?? "";
}

const IMAGE_EXT: Record<string, string> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
  "image/bmp": "bmp",
  "image/svg+xml": "svg",
};

function imageItemIn(data: DataTransfer | null): DataTransferItem | null {
  if (!data) return null;
  for (const item of data.items) if (item.kind === "file" && item.type.startsWith("image/")) return item;
  return null;
}

/** Prompt, save, and insert at `pos`'s line — shared by paste and drop. */
async function placeImage(view: EditorView, pos: number, save: (title: string) => Promise<string>) {
  const picked = await promptForImage();
  if (!picked) return;
  const path = await save(picked.title);
  const line = view.state.doc.lineAt(Math.min(pos, view.state.doc.length));
  insertImageAfter(view, line, imageMarkdown(path, picked.title, picked.source));
}

async function insertPastedImage(view: EditorView, pos: number, file: File, ext: string) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  await placeImage(view, pos, (title) => saveImage(Array.from(bytes), ext, title));
}

/** A file dropped from outside (Tauri's window-level drag-drop; see registry.ts). */
export async function insertDroppedImage(view: EditorView, pos: number, path: string) {
  await placeImage(view, pos, (title) => saveImageFromPath(path, title));
}

/**
 * Paste `md`. If it has headings, the text before the first one is inserted
 * here and the rest is handed to the pane to become sub-topics.
 */
function pasteMarkdown(view: EditorView, md: string) {
  const outline = splitPastedOutline(md);
  if (!outline) {
    view.dispatch({ ...view.state.replaceSelection(md), userEvent: "input.paste" });
    return;
  }
  view.dispatch({
    ...view.state.replaceSelection(outline.lead),
    effects: pasteOutline.of(outline.sections),
    userEvent: "input.paste",
  });
}

export const pasteHandling = EditorView.domEventHandlers({
  paste(event, view) {
    if (view.state.readOnly) return false;
    const item = imageItemIn(event.clipboardData);
    const pos = view.state.selection.main.head;
    if (item) {
      event.preventDefault();
      const file = item.getAsFile();
      if (file) insertPastedImage(view, pos, file, IMAGE_EXT[item.type] ?? "png");
      return true;
    }
    const html = event.clipboardData?.getData("text/html");
    const text = event.clipboardData?.getData("text/plain");
    // Content that is already Markdown goes in untouched. Running it through
    // turndown would escape its own syntax, so `**bold**` arrives as
    // `\*\*bold\*\*`. Only skip the conversion when the HTML flavour is a
    // styled copy of that same text and so has nothing more to give.
    const alreadyMarkdown = !!html && !!text && preferPlainText(textOf(html), text);
    const md = html && !alreadyMarkdown ? htmlToMarkdown(html) : null;
    if (md) {
      event.preventDefault();
      pasteMarkdown(view, md);
      return true;
    }
    // Plain text: intercept when it's Markdown of our own, or carries
    // headings to turn into sub-topics.
    if (text && (alreadyMarkdown || splitPastedOutline(text))) {
      event.preventDefault();
      pasteMarkdown(view, text);
      return true;
    }
    return false;
  },
});
