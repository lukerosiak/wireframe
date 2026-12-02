// Footnotes: `[^id]` markers plus `[^id]: text` definitions, usually at the
// end of the body. Numbered within each topic, renumbered automatically when
// one is inserted or removed. See ARCHITECTURE.md → "Topic file format".

const MARKER = /\[\^([^\]\s]+)\]/g;
const DEF_LINE = /^\[\^[^\]\s]+\]: .*$/;

export interface FootnoteMatch {
  id: string;
  from: number;
  to: number;
  isDefinition: boolean;
}

/** Every `[^id]` marker and `[^id]:` definition in `body`, in document order. */
export function findFootnotes(body: string): FootnoteMatch[] {
  const out: FootnoteMatch[] = [];
  for (const m of body.matchAll(MARKER)) {
    const from = m.index;
    const to = from + m[0].length;
    const lineStart = body.lastIndexOf("\n", from - 1) + 1;
    const isDefinition = body[to] === ":" && body.slice(lineStart, from).trim() === "";
    out.push({ id: m[1], from, to, isDefinition });
  }
  return out;
}

/**
 * Renumber footnotes so referenced ids run 1, 2, 3 … in order of their first
 * usage. Ids with no usage marker (an orphaned definition) are left alone.
 * Idempotent: renumbering an already-sequential body is a no-op.
 */
export function renumberWithMap(body: string): { body: string; map: Map<string, string> } {
  const all = findFootnotes(body);
  const order: string[] = [];
  for (const f of all) if (!f.isDefinition && !order.includes(f.id)) order.push(f.id);
  const map = new Map(order.map((id, i) => [id, String(i + 1)]));

  const edits = all
    .filter((f) => map.has(f.id))
    .map((f) => ({ from: f.from, to: f.to, text: `[^${map.get(f.id)}]` }))
    .sort((a, b) => b.from - a.from); // apply back-to-front so earlier offsets stay valid

  let out = body;
  for (const e of edits) out = out.slice(0, e.from) + e.text + out.slice(e.to);
  return { body: out, map };
}

export function renumber(body: string): string {
  return renumberWithMap(body).body;
}

/**
 * Insert a usage marker for a new footnote at `pos`, then renumber so it (and
 * everything else) ends up sequential by reading order. Returns the new body
 * and the number assigned to the inserted marker.
 */
export function insertFootnoteMarker(body: string, pos: number): { body: string; number: string } {
  const taken = new Set(findFootnotes(body).map((f) => f.id));
  let sentinel = "new";
  while (taken.has(sentinel)) sentinel += "_";
  const withMarker = body.slice(0, pos) + `[^${sentinel}]` + body.slice(pos);
  const { body: renumbered, map } = renumberWithMap(withMarker);
  return { body: renumbered, number: map.get(sentinel)! };
}

/**
 * Append `[^number]: text` to the body: right after any existing trailing
 * run of definition lines, or after a blank line if there isn't one yet.
 */
export function appendFootnoteDefinition(body: string, number: string, text: string): string {
  const trimmed = body.replace(/\s+$/, "");
  const lines = trimmed.length ? trimmed.split("\n") : [];
  let start = lines.length;
  while (start > 0 && DEF_LINE.test(lines[start - 1])) start--;
  const before = lines.slice(0, start).join("\n").replace(/\s+$/, "");
  const defs = lines.slice(start);
  const sep = before ? "\n\n" : "";
  return `${before}${sep}${[...defs, `[^${number}]: ${text}`].join("\n")}\n`;
}

/** The text of the definition for `number`, if it has one. */
export function definitionText(body: string, number: string): string {
  for (const line of body.split("\n")) {
    const m = new RegExp(`^\\[\\^${escapeId(number)}\\]: (.*)$`).exec(line);
    if (m) return m[1];
  }
  return "";
}

/** Replace (or add) the definition text for `number`. */
export function setDefinition(body: string, number: string, text: string): string {
  const lines = body.split("\n");
  const re = new RegExp(`^\\[\\^${escapeId(number)}\\]: `);
  const i = lines.findIndex((l) => re.test(l));
  if (i < 0) return appendFootnoteDefinition(body, number, text);
  lines[i] = `[^${number}]: ${text}`;
  return lines.join("\n");
}

/** Remove a footnote's marker and definition, then renumber the rest. */
export function removeFootnote(body: string, number: string): string {
  const stripped = body
    .split("\n")
    .filter((l) => !new RegExp(`^\\[\\^${escapeId(number)}\\]: `).test(l))
    .join("\n")
    .replace(new RegExp(`\\[\\^${escapeId(number)}\\]`, "g"), "");
  return renumber(stripped);
}

function escapeId(id: string) {
  return id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** All footnotes in `body` as number → definition text, in reading order. */
export function footnoteList(body: string): { number: string; text: string }[] {
  const seen = new Set<string>();
  const out: { number: string; text: string }[] = [];
  for (const f of findFootnotes(body)) {
    if (f.isDefinition || seen.has(f.id)) continue;
    seen.add(f.id);
    out.push({ number: f.id, text: definitionText(body, f.id) });
  }
  return out;
}
