// Inline formatting shortcuts (⌘/Ctrl-B, -I, -K) as pure functions over the
// text and the selection, so they can be tested without an editor. Each
// returns changes in the coordinates of the original text (as CodeMirror
// takes them) and the selection to set afterwards.

export interface Change {
  from: number;
  to: number;
  insert: string;
}

export interface Edit {
  changes: Change[];
  anchor: number;
  head: number;
}

const WORD = /[\p{L}\p{N}]/u;
const SPACE = /\s/;

/** Where `pos` lands after `changes` (sorted, non-overlapping, original coordinates). */
export function mapPos(changes: Change[], pos: number): number {
  let delta = 0;
  for (const c of changes) {
    if (pos >= c.to) delta += c.insert.length - (c.to - c.from);
    else if (pos > c.from) return c.from + delta + c.insert.length;
  }
  return pos + delta;
}

/** The word around `pos`, as [from, to] (equal if there's none). */
function wordAt(doc: string, pos: number): [number, number] {
  let a = pos;
  let b = pos;
  while (a > 0 && WORD.test(doc[a - 1])) a--;
  while (b < doc.length && WORD.test(doc[b])) b++;
  return [a, b];
}

/** How many `ch` end at `pos` (looking left, not past `min`), up to 3. */
function runBefore(doc: string, pos: number, ch: string, min: number) {
  let n = 0;
  while (n < 3 && pos - n - 1 >= min && doc[pos - n - 1] === ch) n++;
  return n;
}

/** How many `ch` start at `pos` (looking right, not past `max`), up to 3. */
function runAfter(doc: string, pos: number, ch: string, max: number) {
  let n = 0;
  while (n < 3 && pos + n < max && doc[pos + n] === ch) n++;
  return n;
}

/**
 * Add or remove bold (`**`) or italic (`*`). Works on the selection, or the
 * word under an empty cursor. Already formatted — marks just outside the
 * text, or included at the ends of the selection, `*` or `_` — means remove;
 * otherwise add. `***both***` counts as bold and italic.
 */
export function toggleEmphasis(doc: string, from: number, to: number, kind: "bold" | "italic"): Edit {
  const size = kind === "bold" ? 2 : 1;
  const has = (k: number) => (kind === "bold" ? k >= 2 : k % 2 === 1);
  const mark = "*".repeat(size);
  const result = (changes: Change[], select?: [number, number]): Edit => {
    const [a, h] = select ?? [mapPos(changes, from), mapPos(changes, to)];
    return { changes, anchor: a, head: h };
  };

  let a = from;
  let b = to;
  if (a === b) {
    [a, b] = wordAt(doc, a);
    // Nowhere to apply it: leave a pair of marks to type between.
    if (a === b) return result([{ from: a, to: a, insert: mark + mark }], [a + size, a + size]);
  }
  // Marks can't sit against whitespace, so leave any at the ends outside.
  while (a < b && SPACE.test(doc[a])) a++;
  while (b > a && SPACE.test(doc[b - 1])) b--;
  if (a === b) return result([]);

  for (const ch of ["*", "_"]) {
    // Marks just outside the text: remove the ones nearest it.
    const out = Math.min(runBefore(doc, a, ch, 0), runAfter(doc, b, ch, doc.length));
    if (has(out))
      return result([
        { from: a - size, to: a, insert: "" },
        { from: b, to: b + size, insert: "" },
      ]);
    // Marks included in the selection.
    const inn = Math.min(runAfter(doc, a, ch, b), runBefore(doc, b, ch, a));
    if (b - a > 2 * inn && has(inn))
      return result([
        { from: a + inn - size, to: a + inn, insert: "" },
        { from: b - inn, to: b - inn + size, insert: "" },
      ]);
  }

  const changes = [
    { from: a, to: a, insert: mark },
    { from: b, to: b, insert: mark },
  ];
  // A selection stays on the same text, now inside the marks.
  return from === to ? result(changes) : result(changes, [a + size, b + size]);
}

/** A Markdown link `[text](url)` around `pos` on a line, with offsets in `doc`. */
export function linkAround(doc: string, pos: number): { from: number; to: number; text: string; url: string } | null {
  const start = doc.lastIndexOf("\n", pos - 1) + 1;
  const endNl = doc.indexOf("\n", pos);
  const line = doc.slice(start, endNl < 0 ? doc.length : endNl);
  for (const m of line.matchAll(/(?<!!)\[((?:\\.|[^\]\\])*)\]\(([^)\s]*)(?:\s+"[^"]*")?\)/g)) {
    const from = start + m.index;
    const to = from + m[0].length;
    if (pos >= from && pos <= to) return { from, to, text: m[1].replace(/\\([[\]])/g, "$1"), url: m[2] };
  }
  return null;
}

/** A URL made safe inside `(…)`: spaces and parentheses would end it early. */
export function cleanUrl(url: string): string {
  return url.trim().replace(/ /g, "%20").replace(/\(/g, "%28").replace(/\)/g, "%29");
}

/** `[text](url)`, with brackets in the text escaped. */
export function linkMarkdown(text: string, url: string): string {
  return `[${text.replace(/([[\]])/g, "\\$1")}](${cleanUrl(url)})`;
}
