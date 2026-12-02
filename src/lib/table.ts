// Parsing for Markdown (GFM) tables. Pure so it can be tested on its own;
// the rendering half lives in `editor/tables.ts`.

export type Align = "left" | "center" | "right";

export interface ParsedTable {
  header: string[];
  align: Align[];
  rows: string[][];
}

const DELIMITER_CELL = /^:?-{1,}:?$/;

/** Drop Markdown backslash escapes, e.g. the `\-` that converters emit. */
function unescape(s: string): string {
  return s.replace(/\\(.)/g, "$1");
}

/**
 * Is this the `|---|:--:|` row that turns the line above it into a table?
 * Checked cell by cell, so escaped hyphens and odd spacing still count.
 */
export function isDelimiterRow(line: string): boolean {
  if (!line.includes("-")) return false;
  const c = cells(line);
  return c.length > 0 && c.every((x) => DELIMITER_CELL.test(unescape(x).trim()));
}

/** Does this line look like a row of a table (rather than prose with a pipe)? */
export function isRow(line: string): boolean {
  return line.includes("|");
}

/** Split a table row on unescaped pipes, dropping the outer ones. */
function cells(line: string): string[] {
  const out: string[] = [];
  let cur = "";
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === "\\" && i + 1 < line.length) {
      cur += line[i + 1] === "|" ? "|" : c + line[i + 1];
      i++;
    } else if (c === "|") {
      out.push(cur);
      cur = "";
    } else cur += c;
  }
  out.push(cur);
  if (out.length && !out[0].trim()) out.shift();
  if (out.length && !out[out.length - 1].trim()) out.pop();
  return out.map((s) => s.trim());
}

function alignOf(spec: string): Align {
  const s = unescape(spec).trim();
  if (s.startsWith(":") && s.endsWith(":")) return "center";
  if (s.endsWith(":")) return "right";
  return "left";
}

/**
 * Parse a GFM table from `lines`. Returns null unless a delimiter row follows
 * the header, which is what makes it a table.
 *
 * Blank lines are ignored: converters that turn an HTML table into Markdown
 * often leave one between every row, and those still read as a table (Typora
 * renders them, so we do too).
 */
export function parseTable(lines: string[]): ParsedTable | null {
  const rows = lines.filter((l) => l.trim());
  if (rows.length < 2 || !isRow(rows[0]) || !isDelimiterRow(rows[1])) return null;
  const header = cells(rows[0]).map(unescape);
  if (!header.length) return null;
  const align = cells(rows[1]).map(alignOf);
  return { header, align, rows: rows.slice(2).map((r) => cells(r).map(unescape)) };
}
