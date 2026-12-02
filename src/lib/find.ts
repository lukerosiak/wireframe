// Find in a pane (⌘/Ctrl-F): plain, case-insensitive text matches. The
// matching is here, apart from the DOM and CodeMirror, so it can be tested.

export interface Match {
  from: number;
  to: number;
}

/**
 * Every non-overlapping occurrence of `query` in `text`, ignoring case. The
 * query is literal text, never a pattern. Offsets are in `text` itself (a
 * regex rather than lower-casing both, which can change a string's length).
 */
export function findAll(text: string, query: string): Match[] {
  if (!query) return [];
  const re = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
  const out: Match[] = [];
  for (const m of text.matchAll(re)) out.push({ from: m.index, to: m.index + m[0].length });
  return out;
}

/** The next index in a list of `count` matches, wrapping at either end. */
export function step(current: number, count: number, dir: 1 | -1): number {
  if (!count) return -1;
  if (current < 0) return dir === 1 ? 0 : count - 1;
  return (current + dir + count) % count;
}
