// Markdown tables render as real tables, the way Typora does: the grid is
// shown until the cursor moves into it, and then the raw pipes come back for
// editing (the same reveal-while-editing rule as links and images).

import { RangeSetBuilder, StateField, type EditorState } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";
import { isRow, parseTable, type ParsedTable } from "$lib/table";
import { reveal, revealChanged, revealed } from "./reveal";

/** Minimal inline Markdown, rendered into `parent` as DOM (never innerHTML). */
function inline(parent: HTMLElement, text: string) {
  const re = /(\*\*|__)(.+?)\1|(\*|_)(.+?)\3|`([^`]+)`|~~(.+?)~~|\[([^\]]*)\]\(([^)\s]+)[^)]*\)/g;
  let last = 0;
  for (const m of text.matchAll(re)) {
    if (m.index > last) parent.appendChild(document.createTextNode(text.slice(last, m.index)));
    let el: HTMLElement;
    if (m[2] !== undefined) (el = document.createElement("strong")).textContent = m[2];
    else if (m[4] !== undefined) (el = document.createElement("em")).textContent = m[4];
    else if (m[5] !== undefined) (el = document.createElement("code")).textContent = m[5];
    else if (m[6] !== undefined) (el = document.createElement("del")).textContent = m[6];
    else {
      const a = document.createElement("span");
      a.className = "cm-md-link";
      a.textContent = m[7] || m[8];
      a.title = m[8];
      el = a;
    }
    parent.appendChild(el);
    last = m.index + m[0].length;
  }
  if (last < text.length) parent.appendChild(document.createTextNode(text.slice(last)));
  // Backslash escapes (`\[`, `\*`) show as the character they escape.
  for (const node of parent.childNodes) if (node.nodeType === Node.TEXT_NODE) node.textContent = unescapeMd(node.textContent ?? "");
}

function unescapeMd(s: string): string {
  return s.replace(/\\([!-/:-@[-`{-~])/g, "$1");
}

class TableWidget extends WidgetType {
  constructor(readonly text: string, readonly table: ParsedTable) {
    super();
  }
  eq(other: TableWidget) {
    return other.text === this.text;
  }
  toDOM() {
    const wrap = document.createElement("div");
    wrap.className = "cm-table-wrap";
    const t = document.createElement("table");
    t.className = "cm-table";

    const head = document.createElement("thead");
    const hr = document.createElement("tr");
    this.table.header.forEach((c, i) => {
      const th = document.createElement("th");
      th.style.textAlign = this.table.align[i] ?? "left";
      inline(th, c);
      hr.appendChild(th);
    });
    head.appendChild(hr);
    t.appendChild(head);

    const body = document.createElement("tbody");
    for (const row of this.table.rows) {
      const tr = document.createElement("tr");
      // Pad or ignore extras so a ragged row still renders.
      for (let i = 0; i < this.table.header.length; i++) {
        const td = document.createElement("td");
        td.style.textAlign = this.table.align[i] ?? "left";
        inline(td, row[i] ?? "");
        tr.appendChild(td);
      }
      body.appendChild(tr);
    }
    t.appendChild(body);
    wrap.appendChild(t);
    return wrap;
  }
  ignoreEvent() {
    return false; // let a click through, so clicking a table puts the cursor in it
  }
}


function build(state: EditorState): DecorationSet {
  const b = new RangeSetBuilder<Decoration>();
  const sel = revealed(state);

  for (let i = 1; i <= state.doc.lines; i++) {
    const start = state.doc.line(i);
    if (!isRow(start.text)) continue;

    // Collect the rows below. A blank line is only crossed when a row follows
    // it, so a table can't swallow the prose after it — but a converter that
    // separated every row with one still renders.
    const lines = [start.text];
    let last = i;
    for (let j = i + 1; j <= state.doc.lines; j++) {
      const text = state.doc.line(j).text;
      if (isRow(text)) {
        lines.push(text);
        last = j;
      } else if (text.trim()) {
        break; // prose: the table ended
      } else if (j + 1 > state.doc.lines || !isRow(state.doc.line(j + 1).text)) {
        break; // trailing blank line
      } else {
        lines.push(text);
      }
    }

    const table = parseTable(lines);
    if (!table) continue;
    const end = state.doc.line(last);
    if (!sel.some((r) => r.from <= end.to && r.to >= start.from))
      b.add(
        start.from,
        end.to,
        Decoration.replace({ widget: new TableWidget(lines.join("\n"), table), block: true }),
      );
    i = last; // skip the rows we just consumed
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
  ".cm-table-wrap": { overflowX: "auto", margin: "0.4rem 0" },
  ".cm-table": {
    borderCollapse: "collapse",
    fontSize: "0.95em",
    minWidth: "min(100%, 20rem)",
  },
  ".cm-table th, .cm-table td": {
    border: "1px solid var(--border)",
    padding: "0.25rem 0.6rem",
    verticalAlign: "top",
  },
  ".cm-table th": { background: "var(--bg-alt)", fontWeight: "600" },
  ".cm-table code": { background: "var(--bg-alt)", padding: "0 0.2em" },
});

export const tables = [reveal, field, theme];
