// Pure helpers for the search overlay. The backend marks matches inside an
// excerpt with two private-use characters rather than markup, so nothing from
// a topic is ever rendered as HTML.

/** Must match `HL_OPEN` / `HL_CLOSE` in `src-tauri/src/index.rs`. */
export const HL_OPEN = "\u{e000}";
export const HL_CLOSE = "\u{e001}";

export interface Part {
  text: string;
  hit: boolean;
}

/** Split a marked-up excerpt into plain and matched runs, in order. */
export function excerptParts(excerpt: string): Part[] {
  const parts: Part[] = [];
  let rest = excerpt;
  while (rest) {
    const start = rest.indexOf(HL_OPEN);
    if (start === -1) break;
    const end = rest.indexOf(HL_CLOSE, start);
    if (end === -1) break;
    if (start > 0) parts.push({ text: rest.slice(0, start), hit: false });
    parts.push({ text: rest.slice(start + HL_OPEN.length, end), hit: true });
    rest = rest.slice(end + HL_CLOSE.length);
  }
  if (rest) parts.push({ text: rest, hit: false });
  // Stray markers (an excerpt cut mid-match) would otherwise show as boxes.
  return parts.map((p) => ({ ...p, text: p.text.replaceAll(HL_OPEN, "").replaceAll(HL_CLOSE, "") }));
}

/** The words of a query, with quotes and empty runs dropped. */
export function queryWords(query: string): string[] {
  return query
    .split(/\s+/)
    .map((w) => w.replaceAll('"', "").trim())
    .filter(Boolean);
}

/**
 * Where a result's body first matches, so the view can jump there. Matches a
 * whole word prefix, the same way the index does, and falls back to the first
 * word that appears at all — an excerpt can come from a stem (`filing` →
 * `filed`) that isn't in the body verbatim.
 */
export function matchOffset(body: string, query: string): number | null {
  const words = queryWords(query);
  if (!words.length) return null;
  const hay = body.toLowerCase();
  for (const w of words) {
    const at = hay.indexOf(w.toLowerCase());
    if (at !== -1) return at;
  }
  return null;
}
